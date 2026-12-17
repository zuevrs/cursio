//! The model's chip says the new model once between the choice and the answer (`fix197`, b829). omp 18.14.0 sends THREE things for ONE change of the
//! model; this is its real wire, as a tap on the connection saw it on 2026-11-04:
//!
//! ```text
//! > {"id":"rpc_7","type":"set_model","provider":"llm-router","modelId":"glm-5.3-flash"}
//! < {"type":"model_changed"}
//! < {"type":"thinking_level_changed","thinkingLevel":"high"}
//! < {"id":"rpc_7","type":"response","command":"set_model","success":true,"data":{"id":"glm-5.3-flash","name":"GLM-5.3-Flash (z.ai)", ...}}
//! ```
//!
//! `model_changed` names no model, only its `type`, and the bridge learns the model from the answer. Each of the two events used to tell the engine
//! the options out of the bridge's own cache, which still had the OLD model, so the chip said the old model twice between the person's choice and the
//! answer. While a change that the engine asked for waits, the events now teach the bridge what they carry and tell the engine nothing: the answer
//! tells the whole truth in one piece. With no change waiting an event is what it was (the options are told at once), except that a `model_changed`
//! that names no model asks omp with `get_state` and tells the options from its answer. The engine's side of the same wire is
//! `src/acp/tests/omp_chip_once.rs`.

use super::*;

const OLD: &str = "llm-router/glm-5.3";
const NEW: &str = "llm-router/glm-5.3-flash";

/// A model of omp's list, as `get_available_models` and the answer to `set_model` write it.
fn glm(id: &str, name: &str) -> Value {
    json!({"provider": "llm-router", "id": id, "name": name, "api": "openai-completions", "reasoning": true, "contextWindow": 200_000})
}

/// A bridge that is on `glm-5.3` at `level`, with `glm-5.3-flash` in omp's list.
fn on_the_old_model(level: ThinkingLevel) -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    bridge.models = vec![glm("glm-5.3", "GLM-5.3 (z.ai)"), glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")];
    bridge.model = OLD.into();
    bridge.thinking = level;
    bridge
}

/// The engine asks for a change of one setting, as the chip does: the command that goes out to omp, as a frame. Nothing is told to the engine yet.
fn asks(bridge: &mut OmpRpcBridge, call: u64, config_id: &str, value: &str) -> Value {
    let (to_rpc, told) = bridge.from_engine(&request(call, "session/set_config_option", json!({"sessionId": "omp-s1", "configId": config_id, "value": value})));
    assert!(told.is_empty(), "nothing is told before omp has answered: {told:?}");
    assert_eq!(to_rpc.len(), 1, "one command goes to omp: {to_rpc:?}");
    serde_json::from_str(&to_rpc[0]).expect("a frame")
}

/// omp's answer to `set_model`: the model that is in use now.
fn set_model_answer(call: &Value, model: Value) -> String {
    json!({"id": call, "type": "response", "command": "set_model", "success": true, "data": model}).to_string()
}

/// What a list of options says that one setting is.
fn current_in(options: &Value, id: &str) -> String {
    let option = options.as_array().and_then(|all| all.iter().find(|option| option["id"] == id)).unwrap_or_else(|| panic!("no option {id} in {options}"));
    match &option["currentValue"] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The options that the one message told says, whether it is the answer to a request or an update; the message must be only that.
fn options_in(told: &[Message]) -> (&'static str, Value) {
    match told {
        [Message::Response { result: Ok(result), .. }] => ("answer", result["configOptions"].clone()),
        [Message::Notice { params, .. }] if params["update"]["sessionUpdate"] == "config_option_update" => ("update", params["update"]["configOptions"].clone()),
        other => panic!("one message that tells the options, and no other: {other:?}"),
    }
}

#[test]
fn the_events_omp_sends_before_it_answers_set_model_tell_the_engine_nothing_and_the_answer_says_the_new_model() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let call = asks(&mut bridge, 10, "model", NEW);
    assert_eq!(call["type"], "set_model");
    // omp says THAT the model changed, and not which: nothing is told, and omp is not asked again, for its answer is on its way.
    let (to_rpc, told) = bridge.from_rpc(r#"{"type":"model_changed"}"#);
    assert!(told.is_empty(), "a model_changed that came before the answer told the options of the old model: {told:?}");
    assert!(to_rpc.is_empty(), "omp is not asked what it will say in a moment: {to_rpc:?}");
    // The level of the new model, in the same way.
    let (to_rpc, told) = bridge.from_rpc(r#"{"type":"thinking_level_changed","thinkingLevel":"high"}"#);
    assert!(told.is_empty() && to_rpc.is_empty(), "{told:?} {to_rpc:?}");
    // The answer is ONE message, the answer to the engine's request, and its options say the new model.
    let (to_rpc, told) = bridge.from_rpc(&set_model_answer(&call["id"], glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")));
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    assert!(matches!(&told[..], [Message::Response { id, result: Ok(_) }] if *id == json!(10)), "{told:?}");
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "answer");
    assert_eq!(current_in(&options, "model"), NEW);
    assert_eq!(current_in(&options, "thinking"), "high");
}

#[test]
fn a_level_that_the_new_model_clamped_is_the_level_the_answer_says() {
    // The person was at `xhigh` and the new model goes no higher than `high`: omp says the level that it runs at and, beside it, the selector that it keeps.
    let mut bridge = on_the_old_model(ThinkingLevel::Xhigh);
    let call = asks(&mut bridge, 10, "model", NEW);
    let (_, told) = bridge.from_rpc(r#"{"type":"model_changed"}"#);
    assert!(told.is_empty(), "{told:?}");
    let (_, told) = bridge.from_rpc(r#"{"type":"thinking_level_changed","thinkingLevel":"high","configured":"xhigh"}"#);
    assert!(told.is_empty(), "the level that the model clamped is not told before the answer either: {told:?}");
    let (_, told) = bridge.from_rpc(&set_model_answer(&call["id"], glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")));
    let (_, options) = options_in(&told);
    assert_eq!(current_in(&options, "model"), NEW);
    assert_eq!(current_in(&options, "thinking"), "high", "the clamped level, not the one that was before");
}

#[test]
fn a_config_update_that_comes_before_the_answer_is_learned_and_not_told() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let call = asks(&mut bridge, 10, "model", NEW);
    let (to_rpc, told) = bridge.from_rpc(&json!({"type": "config_update", "model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)"), "thinkingLevel": "medium"}).to_string());
    assert!(told.is_empty() && to_rpc.is_empty(), "{told:?} {to_rpc:?}");
    assert_eq!((bridge.model.as_str(), bridge.thinking), (NEW, ThinkingLevel::Medium), "what the event carries is learned");
    // The answer has no model in it (an empty `data`): it says what the event taught.
    let answer = json!({"id": call["id"], "type": "response", "command": "set_model", "success": true, "data": {}}).to_string();
    let (_, told) = bridge.from_rpc(&answer);
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "answer");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "medium"));
}

#[test]
fn an_effort_change_that_omp_announces_before_it_answers_is_told_once_by_the_answer() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let call = asks(&mut bridge, 10, "thinking", "low");
    assert_eq!(call["type"], "set_thinking_level");
    let (_, told) = bridge.from_rpc(r#"{"type":"thinking_level_changed","thinkingLevel":"low"}"#);
    assert!(told.is_empty(), "{told:?}");
    // `set_thinking_level` answers with no data: the answer says the level that was asked, over the model that never changed.
    let answer = json!({"id": call["id"], "type": "response", "command": "set_thinking_level", "success": true}).to_string();
    let (_, told) = bridge.from_rpc(&answer);
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "answer");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (OLD, "low"));
}

#[test]
fn a_model_changed_that_names_no_model_asks_omp_when_no_change_waits_and_tells_the_options_from_its_answer() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    // omp changed its model by itself (a fallback after an error, say). The bridge has the old one: nothing may be told out of it.
    let (to_rpc, told) = bridge.from_rpc(r#"{"type":"model_changed"}"#);
    assert!(told.is_empty(), "the options of the old model were told: {told:?}");
    let [line] = &to_rpc[..] else { panic!("one question to omp: {to_rpc:?}") };
    let question: Value = serde_json::from_str(line).expect("a frame");
    assert_eq!(question["type"], "get_state");
    // Its answer is what is told: the options, and nothing else of the state (the title, the plan and the usage are told by their own events).
    let state = json!({"model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)"), "thinkingLevel": "medium", "isStreaming": false, "sessionName": "A name"});
    let answer = json!({"id": question["id"], "type": "response", "command": "get_state", "success": true, "data": state}).to_string();
    let (to_rpc, told) = bridge.from_rpc(&answer);
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "update");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "medium"));
    assert_eq!(bridge.model, NEW);
}

#[test]
fn a_question_that_omp_cannot_answer_tells_nothing_and_is_not_asked_again_by_its_answer() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let (to_rpc, _) = bridge.from_rpc(r#"{"type":"model_changed"}"#);
    let question: Value = serde_json::from_str(&to_rpc[0]).expect("a frame");
    let failed = json!({"id": question["id"], "type": "response", "command": "get_state", "success": false, "error": "busy"}).to_string();
    let (to_rpc, told) = bridge.from_rpc(&failed);
    assert!(to_rpc.is_empty() && told.is_empty(), "{to_rpc:?} {told:?}");
    assert_eq!(bridge.model, OLD, "nothing was learned");
    // The same answer again, from nobody's question, is the old arm's: it is not taken for an answer to the options' question.
    let again = json!({"id": question["id"], "type": "response", "command": "get_state", "success": true, "data": {"model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")}}).to_string();
    let (_, told) = bridge.from_rpc(&again);
    assert!(told.is_empty(), "an answer that was already taken tells no options: {told:?}");
}

#[test]
fn a_model_changed_that_names_no_model_while_a_change_waits_asks_nothing_and_a_state_that_comes_then_is_not_told() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    // An answer to a question that was asked before the person chose arrives while the choice waits: it is learned, and the answer to the choice tells it.
    let (to_rpc, _) = bridge.from_rpc(r#"{"type":"model_changed"}"#);
    let question: Value = serde_json::from_str(&to_rpc[0]).expect("a frame");
    let call = asks(&mut bridge, 10, "model", NEW);
    let state = json!({"id": question["id"], "type": "response", "command": "get_state", "success": true, "data": {"model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)"), "thinkingLevel": "high"}}).to_string();
    let (_, told) = bridge.from_rpc(&state);
    assert!(told.is_empty(), "the answer to the change is the one that tells the options: {told:?}");
    let (_, told) = bridge.from_rpc(&set_model_answer(&call["id"], glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")));
    assert_eq!(options_in(&told).0, "answer");
}

#[test]
fn a_model_changed_that_names_its_model_is_told_at_once_when_no_change_waits() {
    // What it always did, pinned: with no change of the engine's waiting, an event that carries its news tells the options.
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let (to_rpc, told) = bridge.from_rpc(&json!({"type": "model_changed", "model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")}).to_string());
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "update");
    assert_eq!(current_in(&options, "model"), NEW);
    // So does a level that omp changed by itself.
    let (_, told) = bridge.from_rpc(r#"{"type":"thinking_level_changed","thinkingLevel":"low"}"#);
    let (kind, options) = options_in(&told);
    assert_eq!(kind, "update");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "low"));
}

/// omp's answer to `set_thinking_level`, which carries no data.
fn set_level_answer(call: &Value, success: bool) -> String {
    if success {
        json!({"id": call, "type": "response", "command": "set_thinking_level", "success": true}).to_string()
    } else {
        json!({"id": call, "type": "response", "command": "set_thinking_level", "success": false, "error": "this model has no such level"}).to_string()
    }
}

/// What the engine is told when it is the answer to the request `call`, and the options that it says (none for a refusal).
fn answered(told: &[Message], call: u64) -> Result<Value, String> {
    match told {
        [Message::Response { id, result: Ok(result) }] if *id == json!(call) => Ok(result["configOptions"].clone()),
        [Message::Response { id, result: Err(failure) }] if *id == json!(call) => Err(failure.message.clone()),
        other => panic!("the one message that answers request {call}, and no other: {other:?}"),
    }
}

fn new_model_answer(call: &Value) -> String {
    set_model_answer(&call["id"], glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)"))
}

#[test]
fn a_second_change_asked_while_the_first_waits_is_answered_by_its_own_answer() {
    // `fix197` saw this and left it (`Seen, not mended`): the bridge kept ONE request that waited, so a second change took the place of the first, the first answer was given to the second
    // request (and said the second change before omp had answered it), and request 10 was never answered, so the engine took it back after its 30 s and told a model change that omp had made
    // as one that did not happen. A start by a profile (`--model` with `--effort`) asks for both in one breath. Mended to the new fact: each change is answered by the answer to its own command.
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    let (_, told) = bridge.from_rpc(&new_model_answer(&first));
    let options = answered(&told, 10).expect("the model change is answered by its own answer");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "high"), "and says the effort as it is, for omp has not answered that change");
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], true));
    let options = answered(&told, 11).expect("and the effort change by its own");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "low"));
    assert_eq!((bridge.model.as_str(), bridge.thinking), (NEW, ThinkingLevel::Low));
}

#[test]
fn two_changes_that_omp_answers_in_the_other_order_are_each_given_their_own_answer() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    // The effort is answered at once and the model is answered when omp has checked it: the answers come the other way round.
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], true));
    let options = answered(&told, 11).expect("the effort change is answered by its own answer");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (OLD, "low"), "the model is still what it was: omp has not answered that change");
    let (_, told) = bridge.from_rpc(&new_model_answer(&first));
    let options = answered(&told, 10).expect("and the model change by its own");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "low"));
}

#[test]
fn an_effort_that_omp_refuses_while_the_model_change_waits_is_a_refusal_of_the_effort_and_leaves_the_model_taken() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    let (_, told) = bridge.from_rpc(&new_model_answer(&first));
    answered(&told, 10).expect("the model change is taken");
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], false));
    assert_eq!(answered(&told, 11), Err("this model has no such level".to_string()), "the refusal is the effort change's");
    assert_eq!((bridge.model.as_str(), bridge.thinking), (NEW, ThinkingLevel::High), "the effort is what it was, and the options say so");
    let (_, options) = options_in(&told_options(&mut bridge));
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "high"));
}

/// The options that the bridge tells when omp says the model it is in (a `model_changed` that names it, with nothing waiting), as the engine is told them.
fn told_options(bridge: &mut OmpRpcBridge) -> Vec<Message> {
    bridge.from_rpc(&json!({"type": "model_changed", "model": glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")}).to_string()).1
}

#[test]
fn a_model_that_omp_refuses_while_the_effort_change_waits_is_a_refusal_of_the_model_only() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    let refusal = json!({"id": first["id"], "type": "response", "command": "set_model", "success": false, "error": "model unavailable"}).to_string();
    let (_, told) = bridge.from_rpc(&refusal);
    assert_eq!(answered(&told, 10), Err("model unavailable".to_string()));
    assert_eq!((bridge.model.as_str(), bridge.thinking), (OLD, ThinkingLevel::High), "nothing was taken, and the effort that waits is not taken early");
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], true));
    let options = answered(&told, 11).expect("the effort is answered by its own answer");
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (OLD, "low"));
}

#[test]
fn two_changes_of_the_same_setting_are_answered_each_and_the_last_asked_is_what_stays() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "thinking", "low");
    let second = asks(&mut bridge, 11, "thinking", "medium");
    let (_, told) = bridge.from_rpc(&set_level_answer(&first["id"], true));
    let options = answered(&told, 10).expect("the first");
    assert_eq!(current_in(&options, "thinking"), "low", "what the first change asked, which is what omp has done so far");
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], true));
    let options = answered(&told, 11).expect("the second");
    assert_eq!(current_in(&options, "thinking"), "medium");
    assert_eq!(bridge.thinking, ThinkingLevel::Medium);
}

#[test]
fn an_event_that_says_the_old_level_between_two_answers_is_learned_and_not_told_and_the_last_answer_is_the_truth() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    let (_, told) = bridge.from_rpc(&new_model_answer(&first));
    answered(&told, 10).expect("the model change is answered");
    // The change of the effort is still out, so an event that comes now (here one that was written before it, with the old level) tells the engine nothing.
    let (to_rpc, told) = bridge.from_rpc(r#"{"type":"thinking_level_changed","thinkingLevel":"high"}"#);
    assert!(told.is_empty() && to_rpc.is_empty(), "{told:?} {to_rpc:?}");
    let (_, told) = bridge.from_rpc(&set_level_answer(&second["id"], true));
    let options = answered(&told, 11).expect("the effort change is answered");
    assert_eq!(current_in(&options, "thinking"), "low", "the answer of the change is what the effort is, whatever the event said");
}

#[test]
fn an_answer_for_a_change_that_nobody_here_asked_for_tells_the_options_as_an_update_as_it_did() {
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let (_, told) = bridge.from_rpc(&set_level_answer(&json!("rpc_77"), true));
    assert_eq!(options_in(&told).0, "update", "no request of the engine waits for it: {told:?}");
}
