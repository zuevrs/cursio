//! A call whose permission the person refused is no work of its turn (b5962): the Thread says `Skipped cargo test` for it and has no row of the call, and what the tab, the rail and the live line say of the
//! turn (`of_items`) must not count it as a command that ran, nor say that it runs. The call that is paired with the permission is the one the permission names (`Ask::call`).

use super::*;
use crate::chat::{Answer, Ask, Shape, Tool, ToolState};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

/// The command `cargo test` as the agent's call, in the state `state`.
fn command(id: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: "cargo test --locked --release".into(),
        kind: "execute".into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

/// What the agent asked about the call `call`, of this `what` and `head`, and how it was answered.
fn asked(what: AskKind, call: &str, head: Option<&str>, answer: Option<(Option<&str>, bool)>) -> Item {
    Item::Ask(Box::new(Ask {
        id: 7,
        what,
        title: "cargo test --locked --release".into(),
        details: Vec::new(),
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: Some(call.to_string()), head: head.map(str::to_string), ..Shape::default() },
        answer: answer.map(|(label, ok)| Answer { label: label.map(str::to_string), ok }),
    }))
}

fn permission(call: &str, answer: Option<(Option<&str>, bool)>) -> Item {
    asked(AskKind::Permission, call, None, answer)
}

#[test]
fn a_call_whose_permission_was_refused_is_no_command_that_the_turn_ran() {
    let refusals: [(&str, Option<&str>); 3] = [
        ("skipped with Escape", Some(crate::chat::SKIPPED)),
        ("rejected with the card's own button", Some("Reject")),
        ("left with no answer", None),
    ];
    for (how, label) in refusals {
        for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
            let doing = of_items(&[user(), command("t1", state), permission("t1", Some((label, false)))], false);
            assert_eq!(doing.tally, Tally::default(), "{how}, the call {state:?}: nothing was run");
            assert_eq!(doing.now, None, "{how}, the call {state:?}");
        }
    }
    // The same call, allowed, is counted as it always was.
    let allowed = of_items(&[user(), command("t1", ToolState::Done), permission("t1", Some((Some("Allow"), true)))], false);
    assert_ne!(allowed.tally, Tally::default(), "the call that was allowed ran");
    // And one that was not asked about at all.
    assert_ne!(of_items(&[user(), command("t1", ToolState::Done)], false).tally, Tally::default());
}

#[test]
fn a_refused_call_that_the_log_still_holds_as_running_is_not_said_to_run() {
    let items = [user(), command("t1", ToolState::Running), permission("t1", Some((Some(crate::chat::SKIPPED), false)))];
    assert_eq!(of_items(&items, true).now, Some(Now::Thinking), "the agent works and nothing runs");
    let asking = [user(), command("t1", ToolState::Running), permission("t1", None)];
    assert!(matches!(of_items(&asking, true).now, Some(Now::Approval(_))), "a permission that waits is what the turn says: {:?}", of_items(&asking, true).now);
}

#[test]
fn the_refusal_of_one_call_leaves_the_other_calls_of_the_turn_counted() {
    let both = [user(), command("t1", ToolState::Done), command("t2", ToolState::Done), permission("t1", Some((Some(crate::chat::SKIPPED), false)))];
    let alone = [user(), command("t2", ToolState::Done)];
    assert_eq!(of_items(&both, false).tally, of_items(&alone, false).tally, "the call that was refused is out and the one beside it is in");
    assert_ne!(of_items(&both, false).tally, Tally::default());
}

#[test]
fn a_refused_question_and_the_select_of_an_extension_do_not_take_a_call_out_of_the_count() {
    let counted = |ask: Item| of_items(&[user(), command("t1", ToolState::Done), ask], false).tally != Tally::default();
    let skipped = Some((Some(crate::chat::SKIPPED), false));
    assert!(counted(asked(AskKind::Question, "t1", None, skipped)), "a question is no permission to run a call");
    assert!(counted(asked(AskKind::Permission, "t1", Some("Pick one"), skipped)), "what a person picked in the select of an extension is theirs");
    assert!(!counted(asked(AskKind::Permission, "t1", None, skipped)), "and the permission to run it, refused, is");
}
