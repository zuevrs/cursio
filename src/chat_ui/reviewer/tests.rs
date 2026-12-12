//! What the list of `Ask an agent to review…` is made of, and which turns offer it.

use super::offer::{Candidate, has_something, in_order, says_code};
use crate::chat::{Detail, Item, Tool, ToolState};

fn candidate(id: &str, name: &str, same: bool) -> Candidate {
    Candidate { id: id.into(), name: name.into(), same, refused: None, line: None }
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }
}

/// A call that was over and went well, with what it printed.
fn call(title: &str, kind: &str, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: title.into(), title: title.into(), kind: kind.into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

#[test]
fn the_threads_own_agent_is_last_and_the_others_keep_the_order_they_were_given_in() {
    let list = in_order(vec![candidate("claude-code", "Claude Code", true), candidate("codex", "Codex", false), candidate("cursor-agent", "Cursor Agent", false)]);
    assert_eq!(list.iter().map(|each| each.id.as_str()).collect::<Vec<_>>(), ["codex", "cursor-agent", "claude-code"]);
    // Where the Thread's agent was already last, or is the only one, nothing moves.
    let list = in_order(vec![candidate("codex", "Codex", false), candidate("omp", "omp", true)]);
    assert_eq!(list.iter().map(|each| each.id.as_str()).collect::<Vec<_>>(), ["codex", "omp"]);
    let one = in_order(vec![candidate("omp", "omp", true)]);
    assert_eq!(one.len(), 1);
}

#[test]
fn a_turn_is_offered_a_review_when_it_changed_a_file_or_said_code_and_not_when_it_did_neither() {
    // The turn changed a file: its calls say so.
    let changed = vec![
        user("fix the lexer"),
        call("Edit src/lexer.rs", "edit", vec![Detail::File("src/lexer.rs".into()), Detail::Removed("a".into()), Detail::Added("b".into())]),
        Item::Said("Fixed.".into()),
        footer(),
    ];
    assert!(has_something(&changed, 3, "/w"));
    // The turn read a file and answered in words: nothing to review.
    let words = vec![user("what does it do"), call("Read src/lexer.rs", "read", vec![Detail::Output("fn lex() {}".into())]), Item::Said("It cuts the text into tokens.".into()), footer()];
    assert!(!has_something(&words, 3, "/w"), "a turn that read and answered in words has no review");
    // The turn said code: a fenced block of what the agent wrote.
    let code = vec![user("show me"), Item::Said("Try this:\n\n```rust\nfn main() {}\n```\n".into()), footer()];
    assert!(has_something(&code, 2, "/w"));
    // A turn is its own: the files of the turn before it are not its files.
    let two = vec![
        user("fix the lexer"),
        call("Edit src/lexer.rs", "edit", vec![Detail::File("src/lexer.rs".into()), Detail::Added("b".into())]),
        Item::Said("Fixed.".into()),
        footer(),
        user("and what is a token"),
        Item::Said("A token is a word of the language.".into()),
        footer(),
    ];
    assert!(has_something(&two, 3, "/w") && !has_something(&two, 6, "/w"));
    // A turn that was told again from a session has no footer: its end is its last row.
    assert!(has_something(&changed, 2, "/w"));
}

#[test]
fn a_turn_that_changed_a_file_is_offered_a_review_whatever_turns_come_after_it() {
    // The review was offered under the last turn only: a turn began after the footer before it, and the bound that was asked about was one past its own footer.
    let changing = |file: &str| vec![user("go"), call(&format!("Edit {file}"), "edit", vec![Detail::File(file.into()), Detail::Added("b".into())]), Item::Said("Done.".into()), footer()];
    let in_words = || vec![user("and then"), Item::Said("Words only.".into()), footer()];
    let items: Vec<Item> = changing("a.rs").into_iter().chain(in_words()).chain(changing("b.rs")).chain(in_words()).collect();
    let offered: Vec<bool> = [3, 6, 10, 13].into_iter().map(|footer_at| has_something(&items, footer_at, "/w")).collect();
    assert_eq!(offered, [true, false, true, false], "each turn is offered what it did itself, at the footer that ends it");
}

#[test]
fn a_fence_is_code_only_where_a_line_begins_one() {
    assert!(says_code("text\n```\nx\n```"));
    assert!(says_code("  ```rust\nlet a = 1;\n```"));
    assert!(says_code("~~~\nx\n~~~"));
    assert!(!says_code("use `cargo test` and ``` inside a sentence"));
    assert!(!says_code(""));
}
