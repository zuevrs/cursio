use super::*;

fn target() -> (WindowPress, Receiver<Request>) {
    let (send, receive) = mpsc::sync_channel(1);
    let window = WindowPress {
        task: Some(send), used: vec![], parse: |_| None, apply: Box::new(|_, _| panic!()),
    };
    (window, receive)
}

#[test]
fn a_title_question_waits_for_quiet_and_does_not_repeat_the_work() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    for verified in [0, 1, 7] {
        dispatch.new_turn();
        assert!(dispatch.route("Choose an option in the window", Some(&window), true));
        let request = inbox.try_recv().unwrap();
        request.answer.send(Status::WindowTitle(verified)).unwrap();
        assert!(dispatch.ready_result(false).is_none());
        assert_eq!(dispatch.ready_result(true), Some(Status::WindowTitle(verified).speech(false)));
        assert!(dispatch.ready_result(true).is_none());
        assert!(inbox.try_recv().is_err());
    }
}

#[test]
fn only_a_verified_window_receipt_can_supply_a_count_once() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    for (line, ru) in [("Choose the visible controls", false), ("Выбери доступные элементы", true)] {
        for count in [1, 3, 7, 11, 24, u8::MAX] {
            dispatch.new_turn();
            assert!(dispatch.route(line, Some(&window), true));
            let request = inbox.try_recv().unwrap();
            assert!(dispatch.ready_result(true).is_none());
            request.answer.send(Status::Window(Some(count))).unwrap();
            request.answer.send(Status::Window(Some(count))).unwrap();
            assert!(dispatch.ready_result(false).is_none() && dispatch.busy());
            let speech = dispatch.ready_result(true).unwrap();
            assert_eq!(speech, Status::Window(Some(count)).speech(ru));
            // The English singular speaks the count in words. Require exactly one verified count in either language.
            let counts: Vec<u16> = speech.split(|c: char| !c.is_alphanumeric()).filter_map(|word| {
                if !ru && word == "one" { Some(1) } else { word.parse().ok() }
            }).collect();
            assert_eq!(counts, [u16::from(count)]);
            assert!(dispatch.ready_result(true).is_none() && !dispatch.busy());
            assert!(dispatch.route(line, Some(&window), true));
            assert!(inbox.try_recv().is_err());
        }
    }
}

#[test]
fn loss_refusal_and_unrelated_replies_never_attest_to_a_press() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    let task = "Choose the highlighted option";
    for status in [None, Some(Status::Window(None)), Some(Status::Window(Some(0))),
        Some(Status::Replied), Some(Status::Spoken), Some(Status::Refused)] {
        dispatch.new_turn();
        assert!(dispatch.route(task, Some(&window), true));
        let request = inbox.try_recv().unwrap();
        if let Some(value) = status { request.answer.send(value).unwrap(); }
        drop(request);
        let expected = if status == Some(Status::Refused) { Status::Refused } else { Status::Window(None) };
        let outcome = dispatch.ready_result(true).unwrap();
        assert_eq!(outcome, expected.speech(false));
        assert_ne!(outcome, Status::Window(Some(1)).speech(false));
        assert!(!dispatch.busy() && dispatch.result().is_none());
    }
    dispatch.new_turn();
    let (send, other) = mpsc::sync_channel(1);
    dispatch.thread = Some(send);
    assert!(dispatch.route(task, None, true));
    other.try_recv().unwrap().answer.send(Status::Window(Some(6))).unwrap();
    assert_eq!(dispatch.result(), Some(Status::Check.speech(false)));
}

#[test]
fn overlap_and_failed_append_release_only_the_matching_request() {
    let (first, original) = target();
    let (second, other) = target();
    let mut dispatch = Dispatch::default();
    let task = "Select the enabled controls";
    assert!(dispatch.route(task, Some(&first), true));
    let stale = original.try_recv().unwrap();
    stale.answer.send(Status::Window(Some(5))).unwrap();
    assert!(dispatch.ready_result(false).is_none());
    dispatch.new_turn();
    assert!(!stale.current(Instant::now()));
    assert!(stale.answer.try_send(Status::Window(Some(4))).is_err());
    let mut waiting = false;
    for id in [102, 106] {
        assert!(dispatch.route(task, Some(&second), true));
        assert!(original.try_recv().is_err() && dispatch.ready_result(true).is_none());
        other.try_recv().unwrap().answer.send(Status::Window(Some(2))).unwrap();
        assert_eq!(dispatch.ready_result(true), Some(Status::Window(Some(2)).speech(false)));
        dispatch.sent(id);
        waiting = true;
        assert!(!dispatch.rejected(id - 2, &mut waiting) && waiting);
        assert!(dispatch.rejected(id, &mut waiting) && !waiting);
        assert!(!dispatch.rejected(id, &mut waiting));
        assert!(dispatch.ready_result(true).is_none() && other.try_recv().is_err());
        dispatch.new_turn();
    }
    assert!(!waiting);
}

#[test]
fn lost_approval_ack_releases_the_reader_once_and_late_audio_still_preempts_it() {
    use super::super::super::live::media::Playback;
    let (send, inbox) = mpsc::sync_channel(1);
    let mut dispatch = Dispatch::default();
    dispatch.thread = Some(send);
    assert!(dispatch.route("Check the outstanding revisions", None, true));
    let request = inbox.try_recv().unwrap();
    request.answer.send(Status::Approval).unwrap();
    assert_eq!(dispatch.ready_result(true), Some(Status::Approval.speech(false)));
    let mut waiting = true;
    dispatch.sent(102);
    let now = Instant::now();
    request.answer.send(Status::Local).unwrap();
    dispatch.expire_speech(&mut waiting, now);
    assert!(waiting && !dispatch.reading);
    let end = now + connection::TRANSPORT;
    dispatch.expire_speech(&mut waiting, end);
    assert!(!waiting);
    assert!(!dispatch.rejected(102, &mut waiting));
    let mut playback = Playback::default();
    assert!(!playback.sample(end, 500, 0, false));
    assert!(!playback.grant(true));
    for n in 1..=4 {
        assert!(!playback.sample(end + Duration::from_millis(150 * n), 0, 0, false));
    }
    assert!(playback.grant(true));
    assert!(dispatch.ready_result(true).is_none() && dispatch.reading);
    assert!(playback.sample(end + Duration::from_millis(650), 500, 0, dispatch.reading));
    dispatch.interrupt();
    assert!(request.cancelled.load(Ordering::Acquire) && !dispatch.busy());
    assert!(request.answer.try_send(Status::Spoken).is_err());
    assert!(inbox.try_recv().is_err());
}

#[test]
fn window_playback_owns_the_speaker_until_it_finishes_or_is_interrupted() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    for interrupt in [false, true] {
        dispatch.new_turn();
        assert!(dispatch.route("Select a view", Some(&window), true));
        let request = inbox.try_recv().unwrap();
        request.answer.try_send(Status::WindowReading).unwrap();
        assert_eq!(dispatch.ready_result(false), None);
        assert!(!dispatch.reading);
        assert_eq!(dispatch.ready_result(true), None);
        assert!(dispatch.reading && dispatch.holding_window());
        if interrupt {
            dispatch.interrupt();
            assert!(request.cancelled.load(Ordering::Acquire));
            assert!(request.answer.try_send(Status::WindowFinished).is_err());
        } else {
            request.answer.try_send(Status::WindowFinished).unwrap();
        }
        assert_eq!(dispatch.ready_result(true), None);
        assert!(!dispatch.reading && !dispatch.busy());
        assert!(inbox.try_recv().is_err());
    }
    dispatch.new_turn();
    assert!(dispatch.route("Select a view", Some(&window), true));
    inbox.try_recv().unwrap().answer.send(Status::WindowFinished).unwrap();
    assert_eq!(dispatch.ready_result(true), Some(Status::Window(None).speech(false)));
}
