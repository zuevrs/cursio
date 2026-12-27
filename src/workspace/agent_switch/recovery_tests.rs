use super::super::limit_continue_window_tests::{PANE, THREE, at_its_limit, no_accounts, settle, thread_now};
use super::super::switch_waiting_tests::{choose_in, field_and_files, two_wait};
use crate::chat::{Event, Item};
use gpui_kit::{AppContext as _, TestAppContext};

#[gpui_kit::test]
fn dropped_source_failed_destination_and_a_second_choice(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _accounts = no_accounts("switch-closed-origin");
    let scene = at_its_limit(cx, "switch-closed-origin", "Claude Code", &THREE, false, true);
    let file = scene._home.write("project/design.txt", "layout");
    two_wait(cx, &scene, &file);
    cx.update_window(scene.handle, |_, window, cx| {
        let held = &scene.ws.read(cx).panes[&PANE];
        let terminal = held.terminal.clone();
        let field = held.chat.clone().unwrap();
        field.update(cx, |chat, cx| chat.type_text("unsubmitted edits", window, cx));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
    })
    .unwrap();
    let history = thread_now(cx, &scene).1;
    let source = cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone());
    cx.update(|cx| source.update(cx, |terminal, _| terminal.reconnecting = true));
    choose_in(cx, &scene, PANE, "Codex");
    assert_eq!(thread_now(cx, &scene), (PANE, history.clone()));
    let before = field_and_files(cx, &scene);
    cx.update(|cx| source.update(cx, |terminal, _| terminal.reconnecting = false));
    let project = cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.read(cx).cwd.clone());
    choose_in(cx, &scene, PANE, "Codex");
    let failed = thread_now(cx, &scene).0;
    assert_ne!(PANE, failed);
    assert!(cx.update(|cx| scene.ws.read(cx).panes[&failed].terminal.read(cx).chat().is_some_and(|log| !log.over && !log.ready)));
    let draft = field_and_files(cx, &scene);
    assert!(draft.0.ends_with("unsubmitted edits"));
    assert!(draft.0.contains(&before.0));
    assert_eq!(draft.1, vec![file]);
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&failed].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
    });
    settle(cx, scene.handle);
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&failed].terminal.read(cx);
        let log = terminal.chat().unwrap();
        assert!(log.over && !log.ready);
        assert_eq!(log.who, "Claude Code");
        assert_eq!(terminal.cwd, project);
        assert!(terminal.chat_command().is_none());
        assert!(!terminal.send_chat(&crate::chat::Input::Say { text: draft.0.clone(), files: Vec::new() }));
        for item in history.iter().filter(|row| matches!(row, Item::Said(_) | Item::User { queued: false, .. })) {
            assert_eq!(log.items.iter().filter(|row| *row == item).count(), history.iter().filter(|row| *row == item).count());
        }
    });
    assert_eq!(field_and_files(cx, &scene), draft);
    // A buffered declaration from the failed program cannot reopen this field.
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&failed].terminal.clone();
        let late = Event::Hello { who: "Codex".into(), cwd: "/unrelated".into(), ready: true, session: Some("foreign".into()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[late], cx));
        let log = terminal.read(cx).chat().unwrap();
        assert_eq!(log.who, "Claude Code");
        assert!(log.over && !log.ready);
    });
    choose_in(cx, &scene, failed, "Codex");
    let retry = thread_now(cx, &scene).0;
    assert_ne!(retry, failed);
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&retry].terminal.clone();
        let hello = Event::Hello { who: "Codex".into(), cwd: project.as_ref().unwrap().to_string_lossy().into_owned(), ready: true, session: None };
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello], cx));
    });
    settle(cx, scene.handle);
    assert_eq!(field_and_files(cx, &scene), draft);
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&retry].terminal.read(cx);
        let log = terminal.chat().unwrap();
        assert!(log.ready && !log.over);
        assert_eq!(log.who, "Codex");
        assert_eq!(terminal.cwd, project);
        assert!(!log.items.iter().any(|row| matches!(row, Item::User { text, .. } if text.contains("unsubmitted edits"))));
    });
}
