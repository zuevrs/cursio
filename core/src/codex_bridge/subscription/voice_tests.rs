use super::*;
use intent::{Intent, classify};

#[test]
fn free_form_requests_stay_with_the_granted_executor() {
    let (thread, other) = mpsc::sync_channel(1);
    let (task, shared) = mpsc::sync_channel(1);
    let window = Some(WindowPress { task: Some(task), parse: |_| None, used: vec![], apply: Box::new(|_, _| unreachable!()) });
    let mut dispatch = assignment::Dispatch::default();
    dispatch.thread = Some(thread);
    for line in ["Покажи мне только счета за март и прочти итог", "Sort these rows by due date, oldest first"] {
        assert_eq!(classify(line, &window, true, false), Intent::Window);
        assert_eq!(classify(line, &None, true, false), Intent::Thread);
        assert_eq!(classify(line, &window, false, false), Intent::Conversation);
        assert_eq!(classify(line, &None, false, false), Intent::Conversation);
        dispatch.new_turn();
        assert!(dispatch.route(line, window.as_ref(), true));
        assert_eq!(shared.try_recv().unwrap().words, line);
        assert!(other.try_recv().is_err());
        dispatch.new_turn();
        assert!(dispatch.route(line, None, true));
        assert_eq!(other.try_recv().unwrap().words, line);
    }
}

#[test]
fn controls_do_not_submit_or_replay_paused_work() {
    let mut d = dialogue::Dialogue::default();
    let mut dispatch = assignment::Dispatch::default();
    for (n, line) in ["Пауза!", "Sort rows", "Stop", "Cancel", "Resume", "Sort rows"].into_iter().enumerate() {
        let delta = json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"user","delta":line}});
        let done = json!({"method":"thread/realtime/transcript/done","params":{"threadId":"t","role":"user","text":line}});
        let delegate = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
            "type":"handoff_request","handoff_id":n.to_string(),"input_transcript":line}}});
        let answers: Vec<_> = [delta, done, delegate].iter().filter_map(|v| d.observe(v,"t","s",&mut dispatch,&mut None,&None)).collect();
        assert_eq!(answers.len(), usize::from(n == 5));
    }
}

#[test]
fn delayed_audio_and_inspection_gaps_cannot_complete_a_reply() {
    let mut tail = drain::Drain::default();
    let start = Instant::now();
    tail.appended(start);
    tail.sample(start + SECOND * 3, 0);
    assert!(tail.pending(start + SECOND * 3));
    tail.sample(start + SECOND * 4, 400);
    tail.sample(start + SECOND * 5, 0);
    tail.sample(start + SECOND * 9, 0);
    assert!(tail.pending(start + SECOND * 9));
    for n in 1..=20 { tail.sample(start + SECOND * 9 + Duration::from_millis(n * 100), 0); }
    assert!(!tail.pending(start + SECOND * 11));
}

#[test]
fn changed_devices_revoke_the_reader_and_a_fresh_call_can_rebind() {
    let mut route = route::Route::default();
    route.devices("a", "b").unwrap();
    let dispatch = assignment::Dispatch::default();
    dispatch.muted.store(true, Ordering::Release);
    let grant = dispatch.muted.clone();
    assert_eq!(route.devices("a", "c"), Err(DEVICE_CHANGED));
    drop(dispatch);
    assert!(!grant.load(Ordering::Acquire));
    route::Route::default().devices("a", "c").unwrap();
}

#[test]
fn connected_calls_accept_tool_activity_without_muting_the_microphone() {
    let v = voice_thread(Path::new("/private/test"), true);
    // Only the destination Thread may run tools. The voice session stays isolated.
    assert_eq!(v["environments"], json!([]));
    assert_eq!(v["sandbox"], "read-only");
    assert_eq!(v.pointer("/config/mcp_servers"), Some(&json!({})));
    assert!(event(&json!({"method":"turn/started","params":{"threadId":"t"}}), "t").is_err());
    for (method, kind) in [("thread/realtime/itemAdded","function_call"), ("thread/realtime/itemAdded","tool_call"),
        ("item/started","commandExecution"), ("item/started","fileChange"), ("item/started","mcpToolCall")] {
        let frame = json!({"method":method,"params":{"threadId":"t","item":{"type":kind}}});
        assert!(task_activity(&frame));
        assert!(event(&frame, "t").is_ok());
        assert!(event(&frame, "other").is_err());
    }
    let input = Capture::default();
    let mut muted = false;
    input.apply(false, false, &mut muted, |_| Err(())).unwrap();
    input.apply(false, true, &mut muted, |gate| { assert!(gate); Ok::<_, ()>(()) }).unwrap();
    assert!(muted && !input.applied.load(std::sync::atomic::Ordering::Acquire));
    input.apply(false, false, &mut muted, |gate| { assert!(!gate); Ok::<_, ()>(()) }).unwrap();
    assert!(!muted);
    input.apply(true, false, &mut muted, |gate| { assert!(gate); Ok::<_, ()>(()) }).unwrap();
    assert!(muted);
}
