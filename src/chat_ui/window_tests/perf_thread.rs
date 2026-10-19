use super::*;

#[gpui_kit::test]
fn loading_a_10k_item_thread_across_batches_only_builds_and_hashes_the_tail(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, Vec::new());

    // Begin a fresh session load (`ready: false`) before conversation items stream in across batches.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[
                    Event::Reset,
                    Event::Hello {
                        who: "Claude Code".into(),
                        cwd: "/w".into(),
                        ready: false,
                        session: None,
                    },
                ],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();

    crate::chat_ui::rows::reset_signature_calls();

    // First batch of 150 items (30 turns of 5 items) arrives while `ready` is still `false`.
    let mut batch1 = Vec::with_capacity(180);
    for turn in 1..=30 {
        batch1.push(Event::User {
            text: format!("Turn {turn}: inspect module {turn}"),
            queued: false,
            files: Vec::new(),
        });
        batch1.push(Event::Thought {
            text: format!("Thinking about turn {turn}."),
        });
        batch1.push(Event::ToolBegan {
            id: format!("t-{turn}"),
            title: format!("Read src/mod_{turn}.rs"),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        batch1.push(Event::ToolEnded {
            id: format!("t-{turn}"),
            title: format!("Read src/mod_{turn}.rs"),
            ok: true,
            details: vec![Detail::Output("ok".into())],
            stopped: false,
        });
        batch1.push(Event::Said {
            text: format!("Finished turn {turn}."),
            fresh: true,
        });
        batch1.push(Event::Done {
            how: chat::How::Fine,
            words: "done".into(),
            secs: 1,
        });
    }
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&batch1, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();

    let mid_sig_calls = crate::chat_ui::rows::signature_calls();
    assert_eq!(
        mid_sig_calls, 0,
        "intermediate replay batches before Hello(ready: true) must not rebuild rows or signatures"
    );

    // Remaining 1,970 turns arrive followed by `Hello { ready: true }`.
    let mut batch2 = Vec::with_capacity(1970 * 6 + 1);
    for turn in 31..=2000 {
        batch2.push(Event::User {
            text: format!("Turn {turn}: inspect module {turn}"),
            queued: false,
            files: Vec::new(),
        });
        batch2.push(Event::Thought {
            text: format!("Thinking about turn {turn}."),
        });
        batch2.push(Event::ToolBegan {
            id: format!("t-{turn}"),
            title: format!("Read src/mod_{turn}.rs"),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        batch2.push(Event::ToolEnded {
            id: format!("t-{turn}"),
            title: format!("Read src/mod_{turn}.rs"),
            ok: true,
            details: vec![Detail::Output("ok".into())],
            stopped: false,
        });
        batch2.push(Event::Said {
            text: format!("Finished turn {turn}."),
            fresh: true,
        });
        batch2.push(Event::Done {
            how: chat::How::Fine,
            words: "done".into(),
            secs: 1,
        });
    }
    batch2.push(Event::Hello {
        who: "Claude Code".into(),
        cwd: "/w".into(),
        ready: true,
        session: Some("s-10k".into()),
    });
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&batch2, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();

    let total_sig_calls = crate::chat_ui::rows::signature_calls();
    cx.update(|cx| {
        let v = view.read(cx);
        let total_items = terminal.read(cx).chat().unwrap().items.len();
        assert_eq!(total_items, 10_000);
        assert!(
            v.from >= total_items - chat_msgs::FIRST,
            "initial tail must start at or after 10000 - FIRST, got {}",
            v.from
        );
        assert!(
            v.rows.len() <= chat_msgs::FIRST + 5,
            "only the tail rows must be built, got {}",
            v.rows.len()
        );
        assert!(
            total_sig_calls <= chat_msgs::FIRST + 5,
            "signature_at must only run for the tail (~200 items), got {total_sig_calls}"
        );
        assert!(
            v.stamps.len() <= chat_msgs::FIRST,
            "stamps must only be recorded for the visible tail, got {}",
            v.stamps.len()
        );
        assert!(
            v.took.is_empty(),
            "completed replay turns must not populate took timers, got {}",
            v.took.len()
        );
    });
}
