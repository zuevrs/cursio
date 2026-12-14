//! A row that the person opened is open again when the Thread is opened again in a new window (`open_rows`): a press on a call is kept in the file of its session, and the conversation that is told
//! again from the session finds the row where it stands and opens it, once. No agent runs: the Thread is told by hand, twice, as a restart tells it.

use super::*;
use crate::chat::{Detail, Event, How};
use crate::chat_ui::open_rows;

/// A turn with two commands that printed, so that each has something to open to.
fn told() -> Vec<Event> {
    let call = |id: &str, title: &str, lines: &[&str]| {
        vec![
            Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: lines.iter().map(|line| Detail::Output((*line).into())).collect(), stopped: false },
        ]
    };
    let mut said = vec![Event::User { text: "run them".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", "cargo test", &["test a ... ok", "test b ... ok"]));
    said.extend(call("c2", "cargo build", &["Finished release"]));
    said.push(Event::Said { text: "Both ran.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

/// Where a call stands among the items of the Thread, as its key says.
fn key_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> String {
    let log = terminal.read(cx).chat().expect("a conversation");
    let at = log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"));
    format!("tool-{at}")
}

#[gpui_kit::test]
fn a_call_that_was_opened_is_open_when_the_thread_is_told_again_in_a_new_window_and_one_that_was_not_is_shut(cx: &mut TestAppContext) {
    let dir = open_rows::use_test_dir("open_rows_restart");
    {
        // The window that the person worked in: he opens the first command, and the file of the Thread says so.
        let (_guard, handle, terminal, view) = chat_window(cx, true, told());
        let first = cx.update(|cx| key_of(&terminal, cx, "c1"));
        cx.update_window(handle, |_, window, cx| {
            drawn_at(window, cx, 860.0);
            view.update(cx, |view, cx| view.toggle(&first, 1, cx));
        })
        .unwrap();
        let kept = open_rows::load("s1", open_rows::Rest::default());
        assert_eq!(kept, ["call:c1"], "the file of the Thread has the call that was opened, by its id");
        assert!(std::fs::read_dir(dir.path()).unwrap().flatten().any(|entry| entry.file_name() == "s1.json"));
    }
    // The window that the restart brings: the Thread is told again from the session, and the row is found where it stands now.
    let mut again = told();
    again.push(Event::Resumed { loaded: true, told: 6 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, again);
    let (first, second) = cx.update(|cx| (key_of(&terminal, cx, "c1"), key_of(&terminal, cx, "c2")));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        drawn_at(window, cx, 860.0);
    })
    .unwrap();
    let open = |key: &str, cx: &mut TestAppContext| cx.update(|cx| view.read(cx).is_open(key, false));
    assert!(open(&first, cx), "the command that was open is open again");
    assert!(!open(&second, cx), "the one that was shut stays shut");
    // The person shuts it, and the file follows him; a later sync does not open it again.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.toggle(&first, 1, cx));
        view.update(cx, |view, cx| view.sync(cx));
        drawn_at(window, cx, 860.0);
    })
    .unwrap();
    assert!(!open(&first, cx), "his press is his");
    assert!(open_rows::load("s1", open_rows::Rest::default()).is_empty(), "nothing is open: nothing is kept");
}

#[gpui_kit::test]
fn the_rows_are_looked_for_once_the_conversation_is_told_again_and_not_before(cx: &mut TestAppContext) {
    let _dir = open_rows::use_test_dir("open_rows_timing");
    open_rows::save("s1", &["call:c1".to_string()], open_rows::Rest::default()).expect("a file of the Thread");
    // The Thread is told, but not yet read back from the session: the window looks at it, and has nothing to find the row among.
    let (_guard, handle, terminal, view) = chat_window(cx, true, told());
    let first = cx.update(|cx| key_of(&terminal, cx, "c1"));
    let settle = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.sync(cx));
            drawn_at(window, cx, 860.0);
        })
        .unwrap();
    };
    settle(cx);
    assert!(!cx.update(|cx| view.read(cx).is_open(&first, false)), "the rows of a Thread that was not read back are as they were told");
    // The load is done: now the rows are there, and the one that was kept is opened.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Resumed { loaded: true, told: 6 }], cx)));
    settle(cx);
    assert!(cx.update(|cx| view.read(cx).is_open(&first, false)), "the row is opened when the conversation is there");
}
