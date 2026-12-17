//! Two changes of the Thread's settings that are out together on pi's own protocol (the model and then the effort, as a start by a profile asks for both): each is answered by pi's answer to its own
//! command, whichever order pi answers in, and a change that pi refuses is the refusal of that change only. The bridge keeps each change by the id of its command (`Asked`), so this holds for pi as it
//! does not for omp's bridge before it was mended (`omp_rpc/change_in_flight_tests.rs`); these tests say that it stays so.

use super::stand_in::*;
use super::*;

/// What a list of options says that one setting is.
fn current_in(result: &Value, id: &str) -> String {
    let options = result["configOptions"].as_array().unwrap_or_else(|| panic!("an answer with the options: {result}"));
    let option = options.iter().find(|option| option["id"] == id).unwrap_or_else(|| panic!("no option {id} in {result}"));
    option["currentValue"].as_str().unwrap_or_default().to_string()
}

/// A wire that is open, with the model asked for as request 3 and the effort as request 4 before pi has answered either.
fn both_out(wire: &mut Wire) {
    wire.asks(3, "session/set_config_option", json!({"sessionId": "s", "configId": "model", "value": "openai/gpt-5.2"}));
    wire.asks(4, "session/set_config_option", json!({"sessionId": "s", "configId": "thought_level", "value": "low"}));
}

#[test]
fn a_model_that_pi_answers_after_the_effort_is_answered_by_its_own_answer() {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("set_model".into());
    both_out(&mut wire);
    let effort = wire.answer(4).expect("the effort change is answered by its own answer").expect("pi took it");
    assert_eq!(current_in(&effort, "thought_level"), "low");
    assert!(wire.answer(3).is_none(), "the model change that pi has not answered is not answered by that");
    wire.answer_late("set_model");
    let model = wire.answer(3).expect("and is answered when pi does").expect("pi took it");
    assert_eq!((current_in(&model, "model").as_str(), current_in(&model, "thought_level").as_str()), ("openai/gpt-5.2", "low"), "the model that came late is the model, over the effort that was taken before it");
    assert_eq!((wire.answers(3), wire.answers(4)), (1, 1), "each is answered once");
}

#[test]
fn an_effort_that_pi_refuses_while_the_model_change_waits_is_the_refusal_of_the_effort_only() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("set_thinking_level".into(), "this model has no such level".into());
    both_out(&mut wire);
    assert_eq!(wire.answer(4).and_then(Result::err).map(|failure| failure.message), Some("this model has no such level".to_string()));
    let model = wire.answer(3).expect("the model change is answered").expect("pi took it");
    assert_eq!(current_in(&model, "model"), "openai/gpt-5.2");
    assert_ne!(current_in(&model, "thought_level"), "low", "the effort that pi refused is not the effort that the options say");
    assert_eq!((wire.answers(3), wire.answers(4)), (1, 1));
}

#[test]
fn a_model_that_pi_refuses_while_the_effort_change_waits_is_the_refusal_of_the_model_only() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("set_model".into(), "no such model".into());
    both_out(&mut wire);
    assert_eq!(wire.answer(3).and_then(Result::err).map(|failure| failure.message), Some("no such model".to_string()));
    let effort = wire.answer(4).expect("the effort change is answered").expect("pi took it");
    assert_eq!(current_in(&effort, "thought_level"), "low");
    assert_ne!(current_in(&effort, "model"), "openai/gpt-5.2", "the model that pi refused is not the model that the options say");
}
