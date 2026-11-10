//! What the Thread keeps of a plan that a person approved or refused (`build215_thread_content_polish`, 3.1). The call of an approval (`switch_mode`: Claude
//! Code's `ExitPlanMode`, Codex's plan review) has no row of its own whichever way it went, and the ask that went with it keeps ONE line that says how it
//! went, in the agent's words of the choice: before, an allowed plan left nothing in the Thread but a row `Approve Plan` inside the fold that closed after
//! the turn, which opens to the plan as the lines it came in. A call that is no plan keeps what it had: an allowed permission has no line, a refused one
//! says `Skipped`.

use super::*;
use crate::chat_ui::ask_card::{line_texts, line_words, plan_verdict};
use crate::chat_ui::govern::PermissionPairs;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(id: &str, title: &str, kind: &str, lines: usize) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: (0..lines).map(|at| chat::Detail::Output(format!("{at}. a line of the plan"))).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
    })
}

fn ask(id: u64, title: &str, call_id: &str, answer: Option<(&str, bool)>) -> Item {
    Item::Ask(Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { call: Some(call_id.into()), ways: vec!["allow_once".into(), "reject_once".into()], ..Default::default() },
        answer: answer.map(|(label, ok)| chat::Answer { label: Some(label.into()), ok }),
    })
}

fn footer() -> Item {
    Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 3 }
}

#[test]
fn an_allowed_plan_keeps_its_line_and_loses_its_call() {
    let items = vec![user("plan it"), call("plan-1", "Approve Plan", "switch_mode", 12), ask(1, "Approve Plan", "plan-1", Some(("Yes, and manually approve edits", true))), footer()];
    let pairs = PermissionPairs::of(&items);
    assert_eq!(pairs.tool_for_ask(2), Some(1), "the ask is paired with the call of the plan by its id");
    assert!(!pairs.permission_hidden(&items, 2), "what the person chose stays in the Thread, as one line");
    assert!(pairs.tool_hidden(&items, 1), "the call that the line stands for has no row: it would open to the plan as the lines it came in");
}

#[test]
fn a_refused_plan_keeps_its_line_and_loses_its_call_too() {
    let items = vec![user("plan it"), call("plan-1", "Approve Plan", "switch_mode", 12), ask(1, "Approve Plan", "plan-1", Some(("No, keep planning", false))), footer()];
    let pairs = PermissionPairs::of(&items);
    assert!(!pairs.permission_hidden(&items, 2));
    assert!(pairs.tool_hidden(&items, 1));
}

#[test]
fn a_plan_that_waits_is_still_the_card_over_the_field_and_nothing_in_the_list() {
    let items = vec![user("plan it"), call("plan-1", "Approve Plan", "switch_mode", 0), ask(1, "Approve Plan", "plan-1", None)];
    let pairs = PermissionPairs::of(&items);
    assert!(!pairs.permission_hidden(&items, 2), "an ask that waits is not left out here: its row is empty and the card is where it is");
    assert!(pairs.tool_hidden(&items, 1), "a call that has told nothing and waits for its card has no row, as before");
}

#[test]
fn a_call_that_is_no_plan_keeps_what_it_had() {
    let allowed = vec![user("go"), call("c1", "cargo test", "execute", 1), ask(1, "cargo test", "c1", Some(("Allow once", true))), footer()];
    let pairs = PermissionPairs::of(&allowed);
    assert!(pairs.permission_hidden(&allowed, 2), "an allowed permission has no line of its own");
    assert!(!pairs.tool_hidden(&allowed, 1), "and its call is a row");
    let refused = vec![user("go"), call("c1", "cargo test", "execute", 1), ask(1, "cargo test", "c1", Some(("Reject", false))), footer()];
    let pairs = PermissionPairs::of(&refused);
    assert!(!pairs.permission_hidden(&refused, 2), "a refused one says Skipped");
    assert!(pairs.tool_hidden(&refused, 1), "and its call is hidden");
}

#[test]
fn two_plans_in_one_turn_keep_a_line_each_and_none_takes_the_others_call() {
    let items = vec![
        user("plan it"),
        call("plan-1", "Approve Plan", "switch_mode", 8),
        ask(1, "Approve Plan", "plan-1", Some(("No, keep planning", false))),
        call("plan-2", "Approve Plan", "switch_mode", 9),
        ask(2, "Approve Plan", "plan-2", Some(("Yes, and manually approve edits", true))),
        footer(),
    ];
    let pairs = PermissionPairs::of(&items);
    assert_eq!((pairs.tool_for_ask(2), pairs.tool_for_ask(4)), (Some(1), Some(3)));
    assert!(!pairs.permission_hidden(&items, 2) && !pairs.permission_hidden(&items, 4), "a line for each");
    assert!(pairs.tool_hidden(&items, 1) && pairs.tool_hidden(&items, 3), "and no call of either has a row");
}

#[test]
fn the_line_says_how_it_went_in_the_words_of_the_agent_and_never_more_than_a_line() {
    let said = |label: Option<&str>, ok: bool| plan_verdict(&chat::Answer { label: label.map(str::to_string), ok });
    assert_eq!(said(Some("Yes, and manually approve edits"), true), "Approved \u{b7} Yes, and manually approve edits");
    assert_eq!(said(Some("No, keep planning"), false), "Not approved \u{b7} No, keep planning");
    assert_eq!(said(Some(chat::SKIPPED), false), "Not approved", "a turn that ended with no answer is not an approval, and the word it was left with is no choice");
    assert_eq!(said(None, false), "Not approved");
    assert_eq!(said(Some("  \n  "), true), "Approved", "a label of white space says nothing");
    // The agent's words are text that a person reads on a line: the first line of them, with no mark that turns the line round, at most a line's worth.
    let hostile = format!("\u{202e}Yes {}\r\nthe second line", "x".repeat(5_000));
    let words = said(Some(&hostile), true);
    assert!(words.starts_with("Approved \u{b7} Yes x"), "{words:?}");
    assert!(!words.contains("second"), "{words:?}");
    assert!(!words.contains(['\u{202e}', '\n', '\r']), "one line with no mark that turns it: {words:?}");
    assert!(words.chars().count() < 100, "cut to a line's worth: {} letters", words.chars().count());
    // A line that says where it was answered from says it after the verdict, as every answered line does.
    assert_eq!(line_words(&said(Some("Yes"), true), Some("the rail".into())), "Approved \u{b7} Yes \u{b7} answered from the rail");
}

#[test]
fn the_line_of_a_plan_says_plan_and_the_line_of_another_call_says_what_it_asked() {
    let Item::Ask(plan) = ask(1, "Approve Plan", "plan-1", Some(("Yes, and manually approve edits", true))) else { unreachable!() };
    let answer = plan.answer.clone().unwrap();
    assert_eq!(line_texts(&plan, &answer, "switch_mode", None), ("Plan".to_string(), "Approved \u{b7} Yes, and manually approve edits".to_string()));
    assert_eq!(line_texts(&plan, &answer, "switch_mode", Some("the rail".into())).1, "Approved \u{b7} Yes, and manually approve edits \u{b7} answered from the rail");
    // A permission of a call that is no plan says its question and what was said to it, as before.
    let Item::Ask(other) = ask(2, "Run cargo test", "c1", Some(("Allow once", true))) else { unreachable!() };
    let answer = other.answer.clone().unwrap();
    let (question, said) = line_texts(&other, &answer, "execute", None);
    assert_eq!((question.as_str(), said.as_str()), ("Run cargo test?", "Allowed"));
}
