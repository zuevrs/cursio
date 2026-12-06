//! What the server asks of a person: a decision on an operation and a question of the agent's. Each is a card of the Thread's own; what the person chooses is what the server is told, by the id
//! of the ask and never by anything else, and a card that is let go of is a refusal, never a grant.

use super::*;
use crate::acp::dsh_sdk::ask::MOST_OPEN;

/// The line by which the Thread answers a card of its own: the answer of ACP's `session/request_permission` or `elicitation/create`.
fn thread_answers(id: &str, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// The line by which the Thread's answer is a failure.
fn thread_fails(id: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "the card could not be answered"}}).to_string()
}

fn chose(option: &str) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": option}})
}

/// What the server was last told in answer to what it asked.
fn last_answer(rig: &Rig) -> Value {
    rig.server.answers_heard().last().cloned().expect("the server was answered")
}

fn approval_asked(rig: &mut Rig, server_id: Value) {
    rig.server_says(&server_request(server_id, "approval/request", json!({"toolName": "bash", "callId": "c1", "reason": "run the tests"})));
}

#[test]
fn a_decision_is_a_card_with_two_choices_and_no_third_in_the_words_of_the_agent() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    approval_asked(&mut rig, json!(1));
    let asked = rig.asked_of_engine();
    assert_eq!(asked.len(), 1, "{:?}", rig.told);
    let (id, method, params) = &asked[0];
    assert_eq!(method, "session/request_permission");
    assert_eq!(id, &json!("dsh-ask-1"), "the id is the bridge's own, which cannot meet the server's");
    assert_eq!(params["toolCall"]["title"], json!("bash"));
    assert_eq!(params["toolCall"]["kind"], json!("execute"));
    assert_eq!(params["toolCall"]["toolCallId"], json!("c1"));
    assert_eq!(params["toolCall"]["content"][0]["content"]["text"], json!("run the tests"), "why it asks is what the asker said");
    let options: Vec<(String, String)> = params["options"].as_array().unwrap().iter().map(|option| (option["optionId"].as_str().unwrap().to_string(), option["kind"].as_str().unwrap().to_string())).collect();
    assert_eq!(options, [("allow".to_string(), "allow_once".to_string()), ("reject".to_string(), "reject_once".to_string())], "the server grants one operation, so no choice outlives it");
    assert!(rig.server.answers_heard().is_empty(), "the server waits for the person");
}

#[test]
fn what_the_person_chooses_is_what_the_server_is_told_and_what_is_not_a_choice_is_a_refusal() {
    let cases: [(&str, Option<Value>, &str); 8] = [
        ("allow", Some(chose("allow")), "allowed-once"),
        ("reject", Some(chose("reject")), "rejected"),
        ("let go of", Some(json!({"outcome": {"outcome": "cancelled"}})), "cancelled"),
        ("a choice that was not offered", Some(chose("allow_always")), "cancelled"),
        ("no outcome", Some(json!({})), "cancelled"),
        ("an outcome that is not one", Some(json!({"outcome": "selected"})), "cancelled"),
        ("a null result", Some(Value::Null), "cancelled"),
        ("a failure", None, "cancelled"),
    ];
    for (what, answer, told) in cases {
        let (mut rig, _) = open_rig(Server::new());
        approval_asked(&mut rig, json!(41));
        rig.engine(&match answer {
            Some(result) => thread_answers("dsh-ask-1", result),
            None => thread_fails("dsh-ask-1"),
        });
        assert_eq!(last_answer(&rig), json!({"jsonrpc": "2.0", "id": 41, "result": {"outcome": told}}), "{what}: the server's own id comes back as it came, and only an `allow` grants");
    }
}

#[test]
fn an_ask_is_answered_once_and_a_second_answer_to_it_is_left_alone() {
    let (mut rig, _) = open_rig(Server::new());
    approval_asked(&mut rig, json!("server-1"));
    rig.engine(&thread_answers("dsh-ask-1", chose("allow")));
    rig.engine(&thread_answers("dsh-ask-1", chose("reject")));
    assert_eq!(rig.server.answers_heard().len(), 1, "{:?}", rig.server.heard);
    assert_eq!(last_answer(&rig)["id"], json!("server-1"));
    assert_eq!(last_answer(&rig)["result"]["outcome"], json!("allowed-once"));
}

fn question_params() -> Value {
    json!({
        "requestId": "r1",
        "questions": [
            {"id": "q-db", "question": "Which database?", "header": "Storage", "options": [{"label": "Postgres", "description": "the usual one"}, {"label": "SQLite"}]},
            {"id": "q-many", "question": "Which of these?", "multiSelect": true, "options": ["x", "y", "z"]},
            {"id": "q-free", "question": "Anything else?"},
        ],
    })
}

#[test]
fn a_question_is_a_form_with_a_field_for_each_question_and_the_words_of_the_persons_own() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&server_request(json!(5), "user-question/ask", question_params()));
    let asked = rig.asked_of_engine();
    assert_eq!(asked.len(), 1, "{:?}", rig.told);
    let (id, method, params) = &asked[0];
    assert_eq!((id, method.as_str()), (&json!("dsh-ask-1"), "elicitation/create"));
    assert_eq!(params["mode"], json!("form"));
    assert_eq!(params["message"], json!("Answer these questions"));
    let properties = &params["requestedSchema"]["properties"];
    assert_eq!(properties["q0"]["title"], json!("Which database?"));
    assert_eq!(properties["q0"]["description"], json!("Storage"));
    assert_eq!(properties["q0"]["oneOf"][0], json!({"const": "Postgres", "title": "Postgres", "description": "the usual one"}));
    assert_eq!(properties["q0"]["oneOf"][1], json!({"const": "SQLite", "title": "SQLite"}));
    assert_eq!(properties["q0__other"]["title"], json!("Other (type your own)"));
    assert_eq!(properties["q1"]["type"], json!("array"), "a question that takes more than one is a list of them");
    assert_eq!(properties["q1"]["items"]["oneOf"].as_array().unwrap().len(), 3);
    assert_eq!(properties["q2"]["type"], json!("string"));
    assert!(properties["q2"].get("oneOf").is_none() && properties.get("q2__other").is_none(), "a question with no choices is answered in words, and has no `other` beside it");
    assert_eq!(params["requestedSchema"]["required"], json!(["q0", "q1", "q2"]));
}

#[test]
fn a_question_alone_is_asked_in_its_own_words() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&server_request(json!(5), "user-question/ask", json!({"requestId": "r2", "questions": [{"id": "only", "question": "Shall I go on?", "options": ["Yes", "No"]}]})));
    assert_eq!(rig.asked_of_engine()[0].2["message"], json!("Shall I go on?"));
}

#[test]
fn what_the_person_answers_to_a_question_is_told_by_the_label_of_each_choice_and_by_the_id_of_each_question() {
    let (mut rig, _) = open_rig(Server::new());
    rig.server_says(&server_request(json!(5), "user-question/ask", question_params()));
    rig.engine(&thread_answers("dsh-ask-1", json!({"action": "accept", "content": {"q0": "SQLite", "q1": ["x", "z"], "q2": "  words of mine  "}})));
    assert_eq!(
        last_answer(&rig),
        json!({"jsonrpc": "2.0", "id": 5, "result": {"answers": [
            {"id": "q-db", "selected": ["SQLite"]},
            {"id": "q-many", "selected": ["x", "z"]},
            {"id": "q-free", "selected": [], "custom": "words of mine"},
        ]}}),
        "every question is named once, with the labels that were chosen and the words that were typed"
    );
}

#[test]
fn a_choice_that_is_not_offered_is_not_an_answer_and_the_persons_own_words_win_over_a_choice_of_a_question_of_one() {
    let (mut rig, _) = open_rig(Server::new());
    rig.server_says(&server_request(json!(5), "user-question/ask", question_params()));
    rig.engine(&thread_answers("dsh-ask-1", json!({"action": "accept", "content": {"q0": "Oracle", "q0__other": "my own", "q1": ["x", "x", "w"], "q1__other": "and more"}})));
    let answers = last_answer(&rig)["result"]["answers"].clone();
    assert_eq!(answers[0], json!({"id": "q-db", "selected": [], "custom": "my own"}), "a label that was not on offer is no choice, and words of the person's own stand for it");
    assert_eq!(answers[1], json!({"id": "q-many", "selected": ["x"], "custom": "and more"}), "none twice, none that was not offered, and the words beside the choices that were");
    assert_eq!(answers[2], json!({"id": "q-free", "selected": []}), "a question that was not answered is named all the same");
    // A question of one choice that has a choice and words together is answered by the words.
    let (mut rig, _) = open_rig(Server::new());
    rig.server_says(&server_request(json!(6), "user-question/ask", question_params()));
    rig.engine(&thread_answers("dsh-ask-1", json!({"action": "accept", "content": {"q0": "Postgres", "q0__other": "neither"}})));
    assert_eq!(last_answer(&rig)["result"]["answers"][0], json!({"id": "q-db", "selected": [], "custom": "neither"}));
}

#[test]
fn a_question_let_go_of_is_a_dismissal_and_never_an_answer() {
    let letting_go: [(&str, Option<Value>); 5] = [
        ("declined", Some(json!({"action": "decline"}))),
        ("cancelled", Some(json!({"action": "cancel"}))),
        ("accepted with nothing", Some(json!({"action": "accept"}))),
        ("no action", Some(json!({"content": {"q0": "SQLite"}}))),
        ("a failure", None),
    ];
    for (what, answer) in letting_go {
        let (mut rig, _) = open_rig(Server::new());
        rig.server_says(&server_request(json!(5), "user-question/ask", question_params()));
        rig.engine(&match answer {
            Some(result) => thread_answers("dsh-ask-1", result),
            None => thread_fails("dsh-ask-1"),
        });
        assert_eq!(last_answer(&rig), json!({"jsonrpc": "2.0", "id": 5, "result": {"cancelled": true}}), "{what}");
    }
}

#[test]
fn asks_past_the_most_that_wait_are_refused_at_the_server_and_never_shown() {
    let (mut rig, _) = open_rig(Server::new());
    rig.forget();
    for at in 0..MOST_OPEN {
        approval_asked(&mut rig, json!(1000 + at as u64));
    }
    assert_eq!(rig.asked_of_engine().len(), MOST_OPEN);
    assert!(rig.server.answers_heard().is_empty());
    approval_asked(&mut rig, json!("one too many"));
    assert_eq!(rig.asked_of_engine().len(), MOST_OPEN, "no card is made for it");
    assert_eq!(last_answer(&rig), json!({"jsonrpc": "2.0", "id": "one too many", "result": {"outcome": "cancelled"}}), "a decision that cannot be shown is a refusal, which grants nothing");
    rig.server_says(&server_request(json!("a question too many"), "user-question/ask", question_params()));
    assert_eq!(rig.asked_of_engine().len(), MOST_OPEN);
    assert_eq!(last_answer(&rig), json!({"jsonrpc": "2.0", "id": "a question too many", "result": {"cancelled": true}}));
}
