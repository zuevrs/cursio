//! A permission that the agent went on without (`acp/engine/overtaken.rs`) is closed as answered with nothing said, and a permission that was refused is closed as refused: the first
//! leaves the row of the call that ran, with what it printed, where the card stood; the second says what was skipped and takes the row of the call away, for there is none to show.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn call(id: &str, title: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

/// A permission for the call `id` that was closed with `answer`.
fn closed(id: &str, title: &str, answer: chat::Answer) -> Item {
    Item::Ask(Box::new(Ask {
        id: 1,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: chat::Shape { call: Some(id.into()), ways: vec!["allow_once".into(), "reject_once".into()], ..Default::default() },
        answer: Some(answer),
    }))
}

#[test]
fn a_permission_closed_as_answered_leaves_the_row_of_the_call_that_ran() {
    // 0 the question, 1 the call, which ran, 2 the permission that stood while it did, 3 the end of the turn.
    let items = vec![user("go"), call("t1", "cargo test"), closed("t1", "cargo test", chat::Answer { label: None, ok: true }), footer()];
    let pairs = govern::PermissionPairs::of_told(&items, 0);
    assert_eq!(pairs.tool_for_ask(2), Some(1), "the permission is the one of that call");
    assert!(!pairs.tool_hidden(&items, 1), "the call ran: its row stays");
    assert!(pairs.permission_hidden(&items, 2), "and the card of the permission leaves no line that says Skipped over a command that ran");
    assert_ne!(slots(&items, &[])[1].shown, Shown::Hidden);
    assert_eq!(slots(&items, &[])[2].shown, Shown::Hidden);
}

#[test]
fn a_permission_closed_as_refused_still_takes_the_row_of_the_call_that_did_not_run() {
    let items = vec![user("go"), call("t1", "cargo test"), closed("t1", "cargo test", chat::Answer { label: None, ok: false }), footer()];
    let pairs = govern::PermissionPairs::of_told(&items, 0);
    assert!(pairs.tool_hidden(&items, 1), "nothing ran: the line of the permission is what is left");
    assert!(!pairs.permission_hidden(&items, 2));
}
