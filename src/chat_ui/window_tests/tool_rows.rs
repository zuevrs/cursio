//! Tool rows and permission asks in one turn: an allowed permission does not split the run of work or repeat the command, a refused
//! permission stays one quiet `Skipped <command>` line in the order of the work, a pending permission stays the docked card, and two
//! permissions of two tools do not take each other's.

use super::*;

#[gpui_kit::test]
fn an_allowed_permission_with_a_changed_end_title_gives_one_fold_and_keeps_allowed_in_the_tool_body_and_find(cx: &mut TestAppContext) {
    let cmd1 = "curl -s --max-time 8 'https://wttr.in/Moscow?format=j1' | python3 -c \"import sys\"";
    let cmd2 = "curl -s --max-time 8 'https://wttr.in/Moscow?format=%C+%t'";
    let cmd3 = "curl -s --max-time 8 'https://open-meteo.com/v1/forecast?latitude=55.75'";
    let said = vec![
        Event::User { text: "weather in Moscow".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "call-1".into(), title: format!("Run {cmd1}"), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: format!("Run {cmd1}"),
            details: vec![Detail::Output(format!("$ {cmd1}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
        Event::Answered { id: 1, label: Some("Allow once".into()), ok: true },
        Event::ToolEnded {
            id: "call-1".into(),
            title: format!("`{cmd1}`"),
            ok: true,
            details: vec![Detail::Output("Moscow: +12C".into())],
            stopped: false,
        },
        Event::ToolBegan { id: "call-2".into(), title: cmd2.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "call-2".into(), title: cmd2.into(), ok: true, details: vec![Detail::Output("Clear +12C".into())], stopped: false },
        Event::ToolBegan { id: "call-3".into(), title: cmd3.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "call-3".into(), title: cmd3.into(), ok: true, details: vec![Detail::Output("{\"temperature\":12}".into())], stopped: false },
        Event::Said { text: "It is 12C and clear in Moscow.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 900.0);
        assert_eq!(names_with(&shut, "chat-fold-"), vec!["chat-fold-1"], "one fold header for the whole run of three commands: {:?}", shut.keys().collect::<Vec<_>>());
        assert!(!shut.contains_key("chat-answered-1"), "an allowed permission has no row of its own");

        // Opening the one fold shows the three command rows and still no separate permission row.
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        let open = drawn_again(window, cx);
        assert_eq!(names_with(&open, "chat-fold-"), vec!["chat-fold-1"]);
        assert_eq!(names_with(&open, "chat-tool-"), vec!["chat-tool-1", "chat-tool-3", "chat-tool-4"]);
        assert!(!open.contains_key("chat-answered-1"));

        // Opening the first tool shows `Allowed` in the first line of its body, above what it printed.
        view.update(cx, |view, cx| {
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        let body = drawn_again(window, cx);
        assert!(body.contains_key("chat-tool-body-1"), "the tool body is drawn");
        assert!(body.contains_key("chat-tool-allowed-1"), "the first line of the expanded body says Allowed: {:?}", names_with(&body, "chat-tool-"));

        // The Thread's Find finds `Allowed` on the tool's item (index 1), not on the hidden Ask (index 2), and opens the fold and the tool.
        view.update(cx, |view, cx| {
            view.folds.clear();
            view.flipped.clear();
            let items = view.terminal.read(cx).chat().unwrap().items.clone();
            view.find.open(&items);
            view.find.ask(&items, "Allowed");
            assert_eq!(view.find.item(), Some(1), "Find matches the tool row that carries Allowed");
            assert!(view.found_in_run(1), "Find opens the run that holds the tool");
            assert!(view.found_open("tool-1"), "Find opens the tool's body to show Allowed");
            cx.notify();
        });
        let found = drawn_again(window, cx);
        assert!(found.contains_key("chat-tool-allowed-1"), "Find reveals the Allowed line inside the tool's body");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_refused_permission_is_one_muted_skipped_line_in_the_order_of_the_work(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "deploy it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "call-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "call-1".into(), title: "cargo test".into(), ok: true, details: vec![Detail::Output("ok".into())], stopped: false },
        Event::ToolBegan { id: "call-2".into(), title: "Run rm -rf dist".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 2,
            what: AskKind::Permission,
            title: "Run rm -rf dist".into(),
            details: vec![Detail::Output("$ rm -rf dist".into())],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
        Event::Answered { id: 2, label: Some("Reject".into()), ok: false },
        Event::ToolEnded { id: "call-2".into(), title: "rm -rf dist".into(), ok: false, details: vec![Detail::Output("rejected".into())], stopped: false },
        Event::ToolBegan { id: "call-3".into(), title: "ls dist".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "call-3".into(), title: "ls dist".into(), ok: true, details: vec![Detail::Output("index.html".into())], stopped: false },
        Event::Said { text: "Left dist untouched.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-answered-2"), "the refused permission is drawn as one line: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(!boxes.contains_key("chat-tool-2"), "the refused tool has no separate failed row");
        assert!(!boxes.contains_key("chat-tool-fail-2"), "and no red failure line");
        let (before, skipped, after) = (boxes["chat-fold-1"], boxes["chat-answered-2"], boxes["chat-fold-4"]);
        assert!(before.1 < skipped.1 && skipped.1 < after.1, "the Skipped line stands in the order of the work: {before:?} -> {skipped:?} -> {after:?}");

        let items = view.read(cx).terminal.read(cx).chat().unwrap().items.clone();
        assert_eq!(find::matches(&items, "Skipped rm -rf dist"), vec![3], "the Skipped <command> line is findable");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pending_permission_stays_the_docked_card_and_hides_its_empty_tool(cx: &mut TestAppContext) {
    let mut said = vec![
        Event::User { text: "run tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ];
    said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-1") && boxes.contains_key("chat-ask-1-0") && boxes.contains_key("chat-ask-1-2"), "the docked permission card is drawn");
        assert!(!boxes.contains_key("chat-tool-1"), "the waiting empty tool is hidden while the permission card is up");
        assert!(!boxes.contains_key("chat-answered-1"), "no answered row while pending");
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_permissions_of_two_tools_do_not_take_each_others(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "check both".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "call-a".into(), title: "Run cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolBegan { id: "call-b".into(), title: "Run cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![Detail::Output("$ cargo test".into())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape { call: Some("call-a".into()), ..chat::Shape::default() },
        },
        Event::Ask {
            id: 2,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![Detail::Output("$ cargo test".into())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: chat::Shape { call: Some("call-b".into()), ..chat::Shape::default() },
        },
        Event::Answered { id: 1, label: Some("Allow always".into()), ok: true },
        Event::ToolEnded { id: "call-a".into(), title: "cargo test".into(), ok: true, details: vec![Detail::Output("ok".into())], stopped: false },
        Event::Answered { id: 2, label: Some("Reject".into()), ok: false },
        Event::ToolEnded { id: "call-b".into(), title: "cargo test".into(), ok: false, details: vec![], stopped: false },
        Event::Said { text: "Ran the first and skipped the second.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-tool-1"), "the first tool (allowed) has its row");
        assert!(boxes.contains_key("chat-tool-allowed-1"), "and carries Always allowed in its body");
        assert!(!boxes.contains_key("chat-answered-1"), "its permission row is hidden");
        assert!(!boxes.contains_key("chat-tool-2"), "the second tool (refused) is hidden by its own permission");
        assert!(boxes.contains_key("chat-answered-2"), "and the second permission stays as the Skipped line");

        let items = view.read(cx).terminal.read(cx).chat().unwrap().items.clone();
        assert_eq!(find::matches(&items, "Always allowed"), vec![1], "only the first tool carries Always allowed");
    })
    .unwrap();
}
