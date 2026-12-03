//! What the Thread's find says of the line that an answered permission leaves: the words that stand on the row, and no others. The line of a refused
//! plan says `Plan` and `Not approved` with the agent's choice after it (`ask_card::plan_verdict`), and the find said `Skipped <title>`, which no row of
//! a plan has; a refused call that is no plan says `Skipped <command>` on its row and keeps saying it in the find.

use super::*;
use crate::chat_ui::find::matches;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(id: &str, title: &str, kind: &str) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: vec![chat::Detail::Output("a line of what it did".into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn ask(id: u64, title: &str, call_id: &str, answer: Option<(&str, bool)>) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { call: Some(call_id.into()), ways: vec!["allow_once".into(), "reject_once".into()], ..Default::default() },
        answer: answer.map(|(label, ok)| chat::Answer { label: Some(label.into()), ok }),
    }))
}

fn footer() -> Item {
    Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 3 }
}

fn plan(answer: (&str, bool)) -> Vec<Item> {
    vec![user("plan it"), call("plan-1", "Approve Plan", "switch_mode"), ask(1, "Approve Plan", "plan-1", Some(answer)), footer()]
}

#[test]
fn a_refused_plan_is_found_by_the_words_of_its_line_and_not_by_skipped() {
    let items = plan(("No, keep planning", false));
    assert_eq!(matches(&items, "not approved"), vec![2], "the line says `Plan` and `Not approved` and the find reads the same words");
    assert_eq!(matches(&items, "plan not approved \u{b7} no, keep planning"), vec![2], "the whole of the line, in the agent's words of the choice");
    assert!(matches(&items, "skipped").is_empty(), "no row of a plan says `Skipped`: {:?}", matches(&items, "skipped"));
}

#[test]
fn an_allowed_plan_is_found_by_the_words_of_its_line_too() {
    let items = plan(("Yes, and manually approve edits", true));
    assert_eq!(matches(&items, "plan approved"), vec![2]);
    assert!(matches(&items, "skipped").is_empty());
}

#[test]
fn a_refused_call_that_is_no_plan_still_says_skipped_and_its_command() {
    let items = vec![user("go"), call("c1", "cargo test", "execute"), ask(1, "cargo test", "c1", Some(("Reject", false))), footer()];
    assert_eq!(matches(&items, "skipped cargo test"), vec![2]);
    assert!(matches(&items, "not approved").is_empty(), "`Not approved` is the word of a plan's line, not of a refused command");
}

#[test]
fn the_words_of_two_lines_that_a_search_spans_are_the_words_of_the_row() {
    let items = plan(("No, keep planning", false));
    assert_eq!(matches(&items, "no, keep planning\nplan not approved"), vec![2], "the offers and then the line of the row");
    assert!(matches(&items, "no, keep planning\nskipped approve plan").is_empty());
}
