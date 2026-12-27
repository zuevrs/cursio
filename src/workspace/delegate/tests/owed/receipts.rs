//! Exercise the reporting worker and reload its receipt from the task store.
use super::*;
use crate::assistant_tasks::evidence::saved::Proof;
use crate::chat::Detail;

#[gpui_kit::test]
fn deferred_checks_survive_reopen_and_repeated_delivery(cx: &mut TestAppContext) {
    let world = world(cx, "receipt-closed");
    let gate = gate(cx, &world);
    let session = world.session();
    let op = begin_by_press(cx, &world, "Check the parser");
    gate.hold(&session, false);
    close(cx, &world, MINE);

    let details = vec![Detail::Exit(1)];
    let began = Event::ToolBegan { id: "parser".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None };
    let ended = Event::ToolEnded { id: "parser".into(), title: "cargo test".into(), ok: false, details, stopped: false };
    // The receipt belongs to the final user turn. finishes() would start
    // another turn after the check and correctly exclude it.
    hears(cx, &world, CHILD, &[
        Event::User { text: "Check the parser".into(), queued: false, files: Vec::new() },
        Event::Started,
        began,
        ended,
        Event::Said { text: "Reviewed".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ]);
    later(cx, &world);
    let stored = task_of(&world, &op);
    assert_eq!(stored.delivery, Delivery::Owed);
    let original = Proof::read(&stored).expect("the reporting worker saved the observation");
    assert_eq!(original.checks.passed, 0);
    assert_eq!(original.checks.failed + original.checks.stale, 1);

    forget(cx, &world);
    open_again(cx, &world, STRANGER, "Claude Code", &format!("{}-other-thread", world.tag));
    assert!(world.wires.told().is_empty());
    gate.hold(&session, true);
    open_again(cx, &world, REOPENED, "Claude Code", &session);
    let reopened = task_of(&world, &op);
    assert!(matches!(reopened.delivery, Delivery::Delivered { .. }));
    assert_eq!(Proof::read(&reopened).unwrap().checks, original.checks);
    assert_eq!(world.wires.told().len(), 1);
    let repeat = |cx: &mut TestAppContext| {
        with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx)).unwrap()
    };
    assert_eq!(repeat(cx), repeat(cx));
    assert_eq!(reports_in(cx, &world, REOPENED), 1);
    assert_eq!(reports_in(cx, &world, STRANGER), 0);
    let mut changed = reopened.clone();
    changed.round += 1;
    assert!(Proof::read(&changed).is_none());
    changed = reopened;
    changed.caller.thread.push_str("-other");
    assert!(Proof::read(&changed).is_none());
}

#[gpui_kit::test]
fn a_reconnect_of_the_same_terminal_retries_a_refused_result_once(cx: &mut TestAppContext) {
    let world = world(cx, "receipt-reconnect");
    let gate = gate(cx, &world);
    let session = world.session();
    let op = begin_by_press(cx, &world, "Review the index");
    gate.hold(&session, false);
    finishes(cx, &world, CHILD, "A path is missing.");
    assert_eq!(task_of(&world, &op).delivery, Delivery::Owed);
    gate.hold(&session, true);
    for _ in 0..2 {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) };
        hears(cx, &world, MINE, &[Event::Reset, hello]);
        later(cx, &world);
        assert!(matches!(task_of(&world, &op).delivery, Delivery::Delivered { .. }));
        assert_eq!(world.wires.told().len(), 1);
        let job = gate.taken().unwrap().job();
        let (back, receipt) = std::sync::mpsc::sync_channel(1);
        with(cx, world.handle, &world.ws, move |ws, window, cx| ws.delegate_serve(Job::Tell(job, back), window, cx));
        assert!(receipt.try_recv().unwrap().is_ok());
        assert_eq!(reports_in(cx, &world, MINE), 1);
        assert_eq!(reports_in(cx, &world, OTHER), 0);
    }
}
