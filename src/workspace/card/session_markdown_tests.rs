//! `Copy session as markdown` in the menu of an earlier row, through the real input path: the line is in the menu of a session whose file is on this computer and is of an agent whose files
//! the reader knows, and in no other; pressing it puts the words of that file on the clipboard as the document of a Thread, and says so; a session with nothing said in it, and one whose file is
//! gone, leave the clipboard as it was and say why. How a file is read is `session_index` and how the document is made is `chat::export`: these say what the menu does with them.

use super::session_archive_tests::{panel, past, point_at, settle};
use super::session_keys_tests::press_key;
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const LINE: &str = "session-menu-copy-markdown";

/// A session file of Claude Code that holds these rows.
fn session_file(name: &str, rows: &[Value]) -> PathBuf {
    let path = crate::testkit::scratch::fresh(name).join("session.jsonl");
    std::fs::write(&path, rows.iter().map(|row| format!("{row}\n")).collect::<String>()).expect("the session file is written");
    path
}

/// A conversation of two turns, with what a tool printed between them, which is no words.
fn talk() -> Vec<Value> {
    vec![
        json!({"type": "user", "message": {"role": "user", "content": "Fix the login page"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "I changed the form."}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "toolsecret printed"}]}}),
        json!({"type": "user", "message": {"role": "user", "content": "And the tests?"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "They pass now."}]}}),
    ]
}

/// A session of Claude Code kept in `file`, last at work `minutes` ago.
fn kept_in(id: &str, title: &str, minutes: u64, file: Option<PathBuf>) -> sessions::Past {
    sessions::Past { file, ..past(id, title, minutes) }
}

/// What the shell is told from here on.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rc<RefCell<Vec<String>>> {
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    told
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The menu of the row at `ix` opened with the pointer on it and a press of its dots, and the names of its lines.
fn menu_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    point_at(cx, handle, &format!("session-earlier-{ix}"));
    click(cx, handle, "session-", &format!("session-menu-{ix}"));
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

#[gpui_kit::test]
fn only_a_session_whose_file_is_here_and_can_be_read_has_copy_session_as_markdown(cx: &mut TestAppContext) {
    let list = vec![
        kept_in("md-a-0", "Fix the login", 10, Some(session_file("md-a", &talk()))),
        // No file: nothing here to read. Cursor Agent keeps no file that the reader knows, whatever is on the row.
        kept_in("md-a-1", "No file kept", 20, None),
        sessions::Past { product: sessions::Product::Cursor, ..kept_in("md-a-2", "An agent of another kind", 30, Some(session_file("md-a-2", &talk()))) },
    ];
    let (_guard, handle, _view) = panel(cx, 244.0, list);
    settle(cx, handle);
    for (ix, offered) in [(0, true), (1, false), (2, false)] {
        let lines = menu_of(cx, handle, ix);
        assert!(lines.iter().any(|name| name == "session-menu-hide"), "the menu of row {ix} is open: {lines:?}");
        assert_eq!(lines.iter().any(|name| name == LINE), offered, "row {ix}: {lines:?}");
        // Close it before the next one is opened.
        press_key(cx, handle, "escape");
        cx.executor().run_until_parked();
    }
}

#[gpui_kit::test]
fn copy_session_as_markdown_puts_the_words_of_the_file_on_the_clipboard_and_tells_the_shell(cx: &mut TestAppContext) {
    let list = vec![kept_in("md-b-0", "Fix the login", 10, Some(session_file("md-b", &talk())))];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    let told = listen(cx, &view);
    menu_of(cx, handle, 0);
    click(cx, handle, "session-menu-", LINE);
    cx.executor().run_until_parked();
    let text = clipboard(cx).expect("the document is on the clipboard");
    assert!(text.starts_with("# Thread with Claude Code\n"), "{text}");
    let at = |words: &str| text.find(words).unwrap_or_else(|| panic!("{words:?} is in the document: {text}"));
    assert!(at("Fix the login page") < at("I changed the form.") && at("I changed the form.") < at("And the tests?") && at("And the tests?") < at("They pass now."), "{text}");
    assert!(!text.contains("toolsecret"), "what a tool printed is no words of the session: {text}");
    assert_eq!(told.borrow().as_slice(), ["Session copied as markdown"], "and the shell is told so");
}

#[gpui_kit::test]
fn a_session_with_nothing_said_or_a_file_that_is_gone_leaves_the_clipboard_as_it_was_and_says_why(cx: &mut TestAppContext) {
    let only_a_tool = [json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "printed"}]}})];
    let gone = crate::testkit::scratch::fresh("md-c-gone").join("never-written.jsonl");
    let list = vec![
        kept_in("md-c-0", "A silent one", 10, Some(session_file("md-c", &only_a_tool))),
        kept_in("md-c-1", "A file that is gone", 20, Some(gone)),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("what was there".to_string())));
    let told = listen(cx, &view);
    for ix in [0, 1] {
        menu_of(cx, handle, ix);
        click(cx, handle, "session-menu-", LINE);
        cx.executor().run_until_parked();
    }
    assert_eq!(told.borrow().as_slice(), ["Nothing was said in that session", "That session could not be read"]);
    assert_eq!(clipboard(cx).as_deref(), Some("what was there"), "neither put anything on the clipboard");
}
