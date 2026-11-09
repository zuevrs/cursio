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

#[test]
fn a_second_change_asked_while_the_first_waits_is_what_the_bridge_did_before_and_still_does() {
    // PINNED AS IT IS, not as it should be (`fix197`, `Seen, not mended`): the bridge keeps ONE request that waits. A second change replaces the id
    // that is answered (11), each change keeps its own field (`pending_model`, `pending_thinking`), and the first answer takes both, so it says the
    // second change at once. The first request (10) is never answered, and the engine takes it back after its 30 s (`CHANGE_WITHIN`).
    let mut bridge = on_the_old_model(ThinkingLevel::High);
    let first = asks(&mut bridge, 10, "model", NEW);
    let second = asks(&mut bridge, 11, "thinking", "low");
    let (_, told) = bridge.from_rpc(&set_model_answer(&first["id"], glm("glm-5.3-flash", "GLM-5.3-Flash (z.ai)")));
    assert!(matches!(&told[..], [Message::Response { id, result: Ok(_) }] if *id == json!(11)), "the first answer is given to the SECOND request: {told:?}");
    let (_, options) = options_in(&told);
    assert_eq!((current_in(&options, "model").as_str(), current_in(&options, "thinking").as_str()), (NEW, "low"), "and says the second change, which omp has not answered");
    let answer = json!({"id": second["id"], "type": "response", "command": "set_thinking_level", "success": true}).to_string();
    let (_, told) = bridge.from_rpc(&answer);
    assert_eq!(options_in(&told).0, "update", "the second answer has no request left to answer: it is told as an update, and request 10 is never answered");
}
