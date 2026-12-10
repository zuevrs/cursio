//! The plan of an ask that is none of a permission's (Cursor Agent's `create_plan` call, and the plan that Antigravity writes as a file) is told to the window whole, as the plan of the ask, so that
//! its card is the card of every plan (`chat_ui::ask_card::plan_ready`). The frames are those of the tests of each agent's own plan.

use super::antigravity::{ends_with, says, signed_in};
use super::*;

/// The shape of the first ask of the kind `Plan` that a window was told.
fn plan_told(told: &[chat::Event]) -> chat::Shape {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { what: chat::AskKind::Plan, shape, .. } => Some(shape.clone()),
            _ => None,
        })
        .expect("a plan to approve")
}

fn cursor_plan(plan: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": 60, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": plan,
    }})
}

#[test]
fn the_plan_that_cursor_asks_to_accept_is_told_to_the_window_whole_and_without_its_name_and_overview() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_plan("1. Look\n2. Change"));
    let told = talk.heard();
    assert_eq!(plan_told(&told).plan.as_deref(), Some("1. Look\n2. Change"));
    // The words above the card are as they were: the name, the overview and the plan, said once.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, fresh: true } if text.contains("Plan: Tidy up") && text.ends_with("2. Change"))), "{told:?}");
}

#[test]
fn a_plan_of_cursor_that_has_no_words_is_told_none_and_the_card_is_the_one_it_was() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_plan("  \n"));
    assert_eq!(plan_told(&talk.heard()).plan, None);
}

#[test]
fn the_plan_that_antigravity_wrote_as_a_file_is_told_to_the_window_whole() {
    const PATH: &str = "/home/someone/.gemini/antigravity-cli/brain/7c1b2d/plan-hello-txt.md";
    let input = json!({"ArtifactMetadata": {"RequestFeedback": true, "UserFacing": true, "Summary": "Plan to make hello.txt"}, "Content": "# Plan: hello.txt\n\n1. Make the file\n2. Say so\n"});
    let mut talk = signed_in();
    talk.heard();
    says(&mut talk, "plan the change");
    for (kind, status) in [("tool_call", "in_progress"), ("tool_call_update", "completed")] {
        talk.update(json!({"sessionUpdate": kind, "toolCallId": "w1", "name": "write_file", "args": input, "status": status, "kind": "edit",
            "title": format!("File {PATH}"), "locations": [{"path": PATH}], "rawInput": input}));
    }
    talk.update(said("You can hit Proceed on the plan."));
    ends_with(&mut talk, "end_turn");
    let plan = plan_told(&talk.heard()).plan.expect("the plan is told");
    assert!(plan.contains("# Plan: hello.txt") && plan.contains("2. Say so"), "{plan}");
    assert!(!plan.contains("brain/"), "no path of the agent's own folder: {plan}");
}
