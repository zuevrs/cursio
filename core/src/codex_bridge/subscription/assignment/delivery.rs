use super::*;

fn target() -> (WindowPress, Receiver<Request>) {
    let (send, receive) = mpsc::sync_channel(1);
    let window = WindowPress {
        task: Some(send), used: vec![], parse: |_| None, apply: Box::new(|_, _| panic!()),
    };
    (window, receive)
}

#[test]
fn a_title_question_does_not_repeat_the_work() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    for verified in [0, 1, 7] {
        dispatch.interrupt();
        assert!(dispatch.route("Choose an option in the window", Some(&window), true));
        let request = inbox.try_recv().unwrap();
        request.answer.send(Status::WindowTitle(verified)).unwrap();
        assert_eq!(dispatch.result(), Some(Status::WindowTitle(verified).speech(false)));
        assert!(dispatch.result().is_none());
        assert!(inbox.try_recv().is_err());
    }
}

#[test]
fn only_a_verified_window_receipt_can_supply_a_count_once() {
    let (window, inbox) = target();
    let mut dispatch = Dispatch::default();
    for (line, ru) in [("Choose the visible controls", false), ("Выбери доступные элементы", true)] {
        for count in [1, 3, 7, 11, 24, u8::MAX] {
            dispatch.interrupt();
            assert!(dispatch.route(line, Some(&window), true));
            let request = inbox.try_recv().unwrap();
            assert!(dispatch.result().is_none());
            request.answer.send(Status::Window(Some(count))).unwrap();
            request.answer.send(Status::Window(Some(count))).unwrap();
            let speech = dispatch.result().unwrap();
            assert_eq!(speech, Status::Window(Some(count)).speech(ru));
            // The English singular speaks the count in words. Require exactly one verified count in either language.
            let counts: Vec<u16> = speech.split(|c: char| !c.is_alphanumeric()).filter_map(|word| {
                if !ru && word == "one" { Some(1) } else { word.parse().ok() }
            }).collect();
            assert_eq!(counts, [u16::from(count)]);
            assert!(dispatch.result().is_none() && !dispatch.busy());
            assert!(inbox.try_recv().is_err());
        }
    }
}
