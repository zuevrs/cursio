use super::*;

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

fn handoff(id: &str, text: &str) -> Value {
    json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
        "type":"handoff_request","handoff_id":id,"item_id":id,"input_transcript":text,"active_transcript":[]}}})
}

fn done(role: &str, text: &str) -> Value {
    json!({"method":"thread/realtime/transcript/done","params":{"threadId":"t","role":role,"text":text}})
}

#[test]
fn frameless_handoffs_use_only_the_id_and_the_bound_recipient() {
    let (send, inbox) = mpsc::sync_channel(2);
    let window = Some(WindowPress { task: Some(send), parse: |_| None, used: vec![], apply: Box::new(|_, _| unreachable!()) });
    let mut dispatch = assignment::Dispatch::default();
    let mut d = dialogue::Dialogue::default();
    let mut step = |v: Value, dispatch: &mut assignment::Dispatch| {
        if let Some((line, authorized)) = d.observe(&v,"t","s",dispatch,&mut None,&window) {
            assert!(dispatch.route(&line, window.as_ref(), authorized));
        }
    };
    for frame in [done("user","Ты меня слышишь?"),done("assistant","Yes"),done("user","Он сказал «Создай файл»"),
        done("assistant","Create a file"), done("user","Sort the table")] {
        step(frame, &mut dispatch);
    }
    assert!(inbox.try_recv().is_err());
    let long = "Проверь, пожалуйста, всё в проекте. ".repeat(120);
    for (n, line) in ["Создай файл \"notes.txt\"", "Создай файл \"notes.txt\"", "Could you check what's changed?", &long].into_iter().enumerate() {
        let v = handoff(&n.to_string(),line);
        let mut stale = v.clone();
        stale["params"]["realtimeSessionId"] = json!("old");
        step(stale, &mut dispatch);
        let final_only = done("user", "Другая пунктуация!");
        if n % 2 == 0 { step(final_only.clone(), &mut dispatch); }
        step(v.clone(), &mut dispatch);
        if n % 2 != 0 { step(final_only, &mut dispatch); }
        let request = inbox.try_recv().unwrap();
        assert_eq!(request.words,line);
        request.answer.send(assignment::Status::Window(Some(1))).unwrap();
        assert!(dispatch.result().is_some() && dispatch.result().is_none());
        step(v, &mut dispatch);
        assert!(inbox.try_recv().is_err());
    }
    step(done("user","Пауза"), &mut dispatch);
    step(handoff("hold","Open settings"), &mut dispatch);
    step(done("user","Resume"), &mut dispatch);
    step(handoff("hold","Open settings"), &mut dispatch);
    assert!(inbox.try_recv().is_err());
    step(handoff("fresh","Open settings"), &mut dispatch);
    let old = inbox.try_recv().unwrap();
    let mut queued = Interrupt::default();
    queued.pending.push_back(("Later".into(), true));
    let onset = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
        "type":"input_audio_buffer.speech_started","item_id":"onset"}}});
    assert!(d.interrupts(&onset,"t","s",&mut Default::default()));
    d.silence(&mut queued, &mut dispatch, &mut None, &mut true);
    assert!(!old.current(Instant::now()) && queued.pending.is_empty());
    assert!(old.answer.try_send(assignment::Status::Window(Some(1))).is_err());
    assert!(dispatch.result().is_none());
}

#[test]
fn controls_are_ordered_and_cannot_replay_work_on_redial() {
    let input = Capture::default();
    let mut host = Vec::new();
    input.controls(|_| panic!("no playback mute")).unwrap();
    for state in [true, true, false, true] { input.request(state); }
    input.controls(|state| { host.push(state); Ok(()) }).unwrap();
    assert_eq!(host, [true,false,true]);
    assert!(input.applied.load(Ordering::Acquire));
    input.request(false);
    input.controls(|state| { assert!(!state); Ok(()) }).unwrap();
    assert!(!input.applied.load(Ordering::Acquire));
    for n in 0..8 { assert!(input.request(n % 2 == 0)); }
    assert!(!input.request(true));
    for command in ["завершай","заканчивай","конец связи","отбой","положи трубку","hang up","finish call","end call"] {
        let d = dialogue::Dialogue::default();
        assert!(d.ends_call(&done("user",command),"t","s"));
        assert!(!d.ends_call(&done("assistant",command),"t","s"));
        assert!(d.ends_call(&handoff("h",command),"t","s"));
        assert!(!intent::eligible(command));
        let mut old = done("user",command);
        old["params"]["realtimeSessionId"] = json!("s");
        assert!(!dialogue::Dialogue::default().ends_call(&old,"t","next"));
    }
}

// Exercise the same framed helper writes, server loop, handoff queue and
// shutdown path as the desktop, without starting either vendor process.
#[test]
fn duplex_host_and_server_keep_capture_open_through_a_window_result_and_redial() {
    struct Wire(bool, mpsc::Sender<Value>);
    impl std::io::Write for Wire {
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            let frame = read_message(&mut &data[..], self.0).unwrap();
            self.1.send(frame).unwrap();
            Ok(data.len())
        }
    }
    fn pair(media: bool) -> (Pipe, Receiver<Value>, mpsc::Sender<Value>) {
        let (tx, rx) = mpsc::channel();
        let (reply, output) = mpsc::channel();
        (Pipe { child:None, owner:None, audio:None, input:connection::Writer::new(Wire(media,tx)).unwrap(),
            output, media, start_queued:false, failed:Arc::default(), until:Instant::now() + SECOND * 5 }, rx, reply)
    }
    let _guard = connection::HOST_TEST.lock().unwrap();
    for (session, goodbye) in [("s1","положи трубку"),("s2","hang up")] {
        let (mut host, controls, media) = pair(true);
        let (mut server, commands, remote) = pair(false);
        let (task, tasks) = mpsc::sync_channel(1);
        let press = WindowPress { task:Some(task), parse: |_| None, used:vec![], apply:Box::new(|_,_| unreachable!()) };
        let (tx, stages) = mpsc::channel();
        let (_grants, grants) = mpsc::channel();
        let stop = AtomicBool::new(false);
        let input = Capture::default();
        let time = crate::testkit::slack_for(SECOND * 4);
        std::thread::scope(|scope| {
            let choice = Choice::default();
            choice.order.set(vec![]).unwrap();
            let input_ref = &input;
            let flag = &stop;
            let call = scope.spawn(move || {
                let ui = Some((&tx, &grants, input_ref));
                let timing = Timing::new(false);
                let result = connect(&timing, vec![], &choice, &mut server, &mut host, "t", session, "m=audio",
                    vec![], flag, ui, Some(press));
                finish(&timing, host, server, "t", session, result, Some(&tx))
            });
            let helper = scope.spawn(move || {
                let mut muted = vec![];
                loop {
                    let msg = controls.recv_timeout(time).unwrap();
                    let answer = match msg["type"].as_str().unwrap() {
                        "applyAnswer" => json!({"type":"transportReady"}),
                        "listDevices" => json!({"type":"deviceList","devices":[{"name":"test","isDefault":true}]}),
                        "openDevices" => json!({"type":"devicesOpened"}),
                        "inspectAudio" => json!({"type":"audioState","state":{"microphonePeak":300,"speakerPeak":900}}),
                        "setAudioControls" => {
                            muted.push(msg["controls"]["microphoneMuted"].as_bool().unwrap());
                            json!({"type":"audioControlsApplied"})
                        }
                        "close" => return muted,
                        _ => panic!("unexpected media command"),
                    };
                    let _ = media.send(answer);
                }
            });
            let start = commands.recv_timeout(time).unwrap();
            assert_eq!(start["params"]["realtimeSessionId"],session);
            let mut messages = [json!({"method":"thread/realtime/started","params":{"threadId":"t","version":"v3","realtimeSessionId":session}}),
                json!({"method":"thread/realtime/sdp","params":{"threadId":"t","sdp":"v=0"}})];
            if session == "s2" { messages.reverse(); }
            for frame in messages { remote.send(frame).unwrap(); }
            remote.send(json!({"id":8,"result":{}})).unwrap();
            assert_eq!(stages.recv_timeout(time).unwrap(),Stage::Listening);
            let words = "Создай файл “notes.txt”";
            for frame in [done("user","Ты меня слышишь?"), done("assistant","Yes"), handoff("h",words),
                done("user","Создай файл notes.txt."), handoff("h",words)] {
                remote.send(frame).unwrap();
            }
            let request = tasks.recv_timeout(time).unwrap();
            assert_eq!(request.words, words);
            request.answer.send(assignment::Status::Window(Some(1))).unwrap();
            let speech = commands.recv_timeout(time).unwrap();
            assert_eq!(speech["method"],"thread/realtime/appendSpeech");
            remote.send(json!({"id":speech["id"],"result":{}})).unwrap();
            assert!(tasks.try_recv().is_err());
            input.request(true);
            input.request(false);
            let end = Instant::now() + time;
            while input.interrupted.load(Ordering::Acquire) && Instant::now() < end { std::thread::sleep(Duration::from_millis(5)); }
            remote.send(done("user",goodbye)).unwrap();
            assert_eq!(commands.recv_timeout(time).unwrap()["method"],"thread/realtime/stop");
            assert_eq!(stages.recv_timeout(time).unwrap(),Stage::Ended);
            assert_eq!(helper.join().unwrap(),[false,true,false,true]);
            remote.send(json!({"method":"thread/realtime/closed","params":{"threadId":"t","reason":"requested"}})).unwrap();
            remote.send(json!({"id":9,"result":{}})).unwrap();
            assert_eq!(call.join().unwrap(),Ok(()));
            assert!(stop.load(Ordering::Acquire));
        });
    }
}
