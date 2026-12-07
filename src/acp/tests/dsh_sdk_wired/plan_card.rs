//! The plan that dsh writes over its SDK, the whole way that a Thread goes (`DshWired`): the question that asks for its review is the card that every agent's plan has, with the plan whole in its shape, and
//! what the person chooses is what the server is told.

use super::*;
use crate::acp::dsh_sdk::stand_in::plan_review;

#[test]
fn the_plan_that_dsh_writes_is_the_card_of_a_plan_that_approve_answers() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    // The model finishes its plan: the server puts it to the person for review, and the Thread shows the card that every agent's plan has.
    wired.server_says(&plan_review(json!(9), "r1", "call-1", "1. read the loaders\n2. add the cache", "Implement", &["Keep planning"]));
    let told = wired.heard();
    let (ask, what, title, offers) = ask_of(&told);
    // It is a permission to leave planning, with the plan whole in its shape (`acp::ask::plan_of`).
    assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Plan ready"));
    assert_eq!(offers, ["Implement", "Keep planning"]);
    let shape = told.iter().rev().find_map(|event| if let chat::Event::Ask { shape, .. } = event { Some(shape.clone()) } else { None }).expect("the card has a shape");
    assert_eq!(shape.plan.as_deref(), Some("1. read the loaders\n2. add the cache"));
    wired.says(chat::Input::Answer { ask, choice: Some(0) });
    let answered = wired.server.answers_heard().last().cloned().expect("the server was answered");
    assert_eq!(answered, json!({"jsonrpc": "2.0", "id": 9, "result": {"answers": [{"id": "q-plan", "selected": ["Implement"]}]}}));
    assert!(wired.server.queries().is_empty(), "approving sends no copy of the plan as a message or as a command");
    assert_eq!(wired.prompts_at_server(), ["go"]);
}

#[test]
fn a_plan_that_is_sent_back_is_answered_with_the_label_that_asks_for_more_planning() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.server_says(&plan_review(json!(10), "r2", "call-2", "the plan", "Implement", &["Keep planning"]));
    let (ask, ..) = ask_of(&wired.heard());
    wired.says(chat::Input::Answer { ask, choice: Some(1) });
    let answered = wired.server.answers_heard().last().cloned().expect("the server was answered");
    assert_eq!(answered, json!({"jsonrpc": "2.0", "id": 10, "result": {"answers": [{"id": "q-plan", "selected": ["Keep planning"]}]}}));
}
