//! The review of a plan over the SDK: when the model has written its plan, the tool that leaves plan mode puts it to the person as a question, and the Thread shows it as the card that every agent's plan
//! has. What the person chooses is what the server is told, and a card that is let go of is never an approval.

use super::*;

#[test]
fn the_review_of_a_plan_is_the_card_of_a_plan_and_what_the_person_chooses_is_what_the_server_is_told() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    // The server asks for the review as it does when the model has written its plan and calls `exit_plan_mode`.
    rig.server_says(&plan_review(json!(9), "r1", "call-1", "1. read the loaders\n2. add the cache", "Implement", &["Keep planning"]));
    let asked = rig.asked_of_engine();
    assert_eq!(asked.len(), 1, "{:?}", rig.told);
    let (id, method, params) = &asked[0];
    assert_eq!(method, "session/request_permission", "the card that a permission to leave planning is, which every agent's plan is");
    assert_eq!(params["toolCall"]["kind"], json!("switch_mode"));
    assert_eq!(params["toolCall"]["toolCallId"], json!("call-1"));
    assert_eq!(params["toolCall"]["rawInput"]["plan"], json!("1. read the loaders\n2. add the cache"), "the plan as it was written, every line of it");
    let offered: Vec<(String, String)> = params["options"].as_array().unwrap().iter().map(|option| (option["name"].as_str().unwrap().to_string(), option["kind"].as_str().unwrap().to_string())).collect();
    assert_eq!(offered, [("Implement".to_string(), "allow_once".to_string()), ("Keep planning".to_string(), "reject_once".to_string())]);
    assert!(rig.server.answers_heard().is_empty(), "the server waits for the person");
    // Approve: the label that the server named for it.
    let card = id.clone();
    rig.engine(&json!({"jsonrpc": "2.0", "id": card, "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}).to_string());
    assert_eq!(rig.server.answers_heard().last(), Some(&json!({"jsonrpc": "2.0", "id": 9, "result": {"answers": [{"id": "q-plan", "selected": ["Implement"]}]}})));
    // And no copy of the plan goes beside it, as a message or as a command: the plan is in the server's hands.
    assert!(rig.server.params_of("session/prompt").is_empty());
    assert!(rig.server.queries().is_empty());
}

#[test]
fn a_plan_that_is_sent_back_or_let_go_of_is_never_taken_for_an_approval() {
    for (what, answer, told) in [
        ("keep planning", Some(json!({"outcome": {"outcome": "selected", "optionId": "reject"}})), json!({"answers": [{"id": "q-plan", "selected": ["Keep planning"]}]})),
        ("let go of", Some(json!({"outcome": {"outcome": "cancelled"}})), json!({"cancelled": true})),
        ("a failure", None, json!({"cancelled": true})),
        ("an option that is none of the two", Some(json!({"outcome": {"outcome": "selected", "optionId": "allow_always"}})), json!({"cancelled": true})),
    ] {
        let (mut rig, _) = open_rig(Server::new());
        rig.forget();
        rig.server_says(&plan_review(json!("r-7"), "r1", "call-1", "the plan", "Implement", &["Keep planning"]));
        let (id, ..) = rig.asked_of_engine().remove(0);
        rig.engine(&match answer {
            Some(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string(),
            None => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "no card"}}).to_string(),
        });
        assert_eq!(rig.server.answers_heard().last(), Some(&json!({"jsonrpc": "2.0", "id": "r-7", "result": told})), "{what}");
    }
}

#[test]
fn a_review_with_no_other_choice_has_the_words_of_the_agent_for_it_and_one_that_is_withdrawn_is_taken_back() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&plan_review(json!(9), "r1", "", "the plan", "Go", &[]));
    let (id, _, params) = rig.asked_of_engine().remove(0);
    assert_eq!(params["options"][1]["name"], json!("Keep planning"), "the label that sends it back is the agent's words when the server names none");
    assert_eq!(params["toolCall"]["toolCallId"], json!("plan-dsh-ask-1"), "a call with no id of its own is named after the ask");
    rig.forget();
    rig.server_says(&server_notice("user-question.cancelled", json!({"requestId": "r1"})));
    assert!(rig.notices_of("$/cancel_request").iter().any(|notice| notice["requestId"] == id), "the card is taken back: {:?}", rig.told);
    let sent = rig.server.answers_heard().len();
    rig.engine(&json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}).to_string());
    assert_eq!(rig.server.answers_heard().len(), sent, "a late answer to a review that was withdrawn is dropped");
}

#[test]
fn a_question_whose_intent_is_not_a_plan_review_stays_a_form_and_so_does_a_review_that_has_no_plan() {
    let (mut rig, _) = open_rig(Server::new());
    for (n, question) in [
        json!({"id": "q1", "question": "Ready?", "detail": "plan", "options": [{"label": "Go"}], "intent": {"kind": "other", "approve": "Go"}}),
        json!({"id": "q2", "question": "Ready?", "detail": "   ", "options": [{"label": "Go"}], "intent": {"kind": "plan-review", "approve": "Go"}}),
        json!({"id": "q3", "question": "Ready?", "detail": "plan", "options": [{"label": "Stop"}], "intent": {"kind": "plan-review", "approve": "Go"}}),
        json!({"id": "q4", "question": "Ready?", "detail": "plan", "options": [{"label": "Go"}]}),
    ]
    .into_iter()
    .enumerate()
    {
        rig.forget();
        rig.server_says(&server_request(json!(100 + n), "user-question/ask", json!({"requestId": format!("r{n}"), "questions": [question]})));
        let asked = rig.asked_of_engine();
        assert_eq!(asked.len(), 1, "{n}");
        assert_eq!(asked[0].1, "elicitation/create", "{n}: it is a question like any other");
    }
}

#[test]
fn the_call_that_leaves_plan_mode_is_a_row_of_the_kind_that_plans() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c1", "name": "exit_plan_mode", "arguments": {}})));
    let began = rig.updates_of("tool_call");
    assert_eq!(began.len(), 1, "{:?}", rig.updates());
    assert_eq!(began[0]["kind"], json!("switch_mode"));
}
