//! The find of a Thread when the conversation changes under an open bar and the change is in the middle of the list: two calls run together and the first ends after the second began, so the
//! first item and the last one are as they were and the one between them is what changed. The bar says what the list says now, for a word that came late and for one that went.
use super::*;
use crate::chat::{Tool, ToolState};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A call as it stands while it runs (nothing printed yet) or after it ended (a line for each of `printed`).
fn call(id: &str, title: &str, state: ToolState, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "execute".into(),
        state,
        details: printed.iter().map(|text| Detail::Output(text.to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

#[test]
fn what_a_call_printed_when_it_ended_after_a_later_one_began_is_found_by_a_bar_that_was_open() {
    let mut items = vec![user("run both"), call("a", "Run one", ToolState::Running, &[]), call("b", "Run two", ToolState::Running, &[])];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "no such file");
    assert_eq!(find.count(), 0);
    // The first call ends with the words that are asked for while the second still runs.
    items[1] = call("a", "Run one", ToolState::Failed, &["error: no such file or directory"]);
    find.refresh(&items);
    assert_eq!((find.count(), find.item(), find.label()), (1, Some(1), "1 of 1".to_string()), "the call in the middle says the words now");
}

#[test]
fn a_word_that_an_item_in_the_middle_no_longer_says_is_not_a_match_after_the_bar_looks_again() {
    let mut items = vec![user("run both"), call("a", "Run one", ToolState::Done, &["error: no such file"]), call("b", "Run two", ToolState::Running, &[])];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "no such file");
    assert_eq!(find.count(), 1);
    // The call is told again with other lines: the item before the last one is another.
    items[1] = call("a", "Run one", ToolState::Done, &["fine"]);
    find.refresh(&items);
    assert_eq!((find.count(), find.item(), find.label()), (0, None, "No matches".to_string()), "nothing says the words now");
}
