//! What omp says of each of its models (`get_available_models`: a score, a speed, a window, a price, badges), kept and told to a window (o4 of
//! `build66_omp_overlays`): the bridge says it in a word of its own, the engine tells it in groups that each fit in one event and tells it again to
//! a window that comes later, and the log of the window has it as data. The list of options that the model menu reads is not changed.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.heard();
    talk
}

fn fact(value: &str, int: f64) -> chat::ModelFact {
    let (provider, id) = value.split_once('/').unwrap_or(("", value));
    chat::ModelFact { value: value.into(), provider: provider.into(), id: id.into(), name: id.into(), intelligence: Some(int), ..chat::ModelFact::default() }
}

fn facts_told(told: &[chat::Event]) -> Vec<Vec<chat::ModelFact>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::ModelFacts { models, .. } => Some(models.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_facts_of_the_models_are_told_to_the_window_and_again_to_one_that_comes_later() {
    let mut talk = omp_thread();
    let models = vec![fact("anthropic/claude-x", 61.0), fact("openai/gpt-y", 52.5)];
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": models}));
    let told = talk.heard();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(matches!(&told[0], chat::Event::ModelFacts { models, append: false } if models.len() == 2), "{told:?}");
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(facts_told(&again), vec![models], "what a window that comes later is told is the same facts");
    assert!(matches!(again.first(), Some(chat::Event::Reset)));
}

#[test]
fn a_catalog_of_hundreds_comes_in_groups_the_first_replaces_and_the_others_add() {
    let mut talk = omp_thread();
    let models: Vec<chat::ModelFact> = (0..900)
        .map(|n| chat::ModelFact { blurb: "a line about what the model is good at ".repeat(5), ..fact(&format!("router/vendor-{n}/model"), 30.0) })
        .collect();
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": models}));
    let told = talk.heard();
    let appended: Vec<bool> = told.iter().filter_map(|event| match event { chat::Event::ModelFacts { append, .. } => Some(*append), _ => None }).collect();
    assert!(appended.len() > 1 && !appended[0] && appended[1..].iter().all(|append| *append), "{appended:?}");
    for event in &told {
        assert!(serde_json::to_string(event).unwrap().len() < crate::osc::REPORT_LIMIT, "an event that a window would drop whole");
    }
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.model_facts, models, "the window has them all, in omp's order");
}

#[test]
fn a_new_catalog_replaces_the_old_and_a_word_with_no_models_tells_nothing() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": [fact("a/one", 1.0)]}));
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": [fact("b/two", 2.0), fact("b/three", 3.0)]}));
    talk.heard();
    talk.says(chat::Input::Resend);
    let flat: Vec<String> = facts_told(&talk.heard()).concat().into_iter().map(|fact| fact.value).collect();
    assert_eq!(flat, ["b/two", "b/three"]);
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": []}));
    talk.update(json!({"sessionUpdate": "omp_model_facts", "models": "not a list"}));
    talk.update(json!({"sessionUpdate": "omp_model_facts"}));
    assert!(talk.heard().is_empty());
}

#[test]
fn the_bridge_says_the_facts_when_omp_gives_its_models_and_leaves_the_options_as_they_were() {
    let mut bridge = OmpRpcBridge::new();
    let line = json!({"id": "rpc_1", "type": "response", "command": "get_available_models", "success": true, "data": {"models": [
        {"provider": "anthropic", "id": "claude-x", "name": "Claude X", "contextWindow": 200000, "int": 61, "tps": 85, "cost": {"input": 3, "output": 15}, "isNew": true},
        {"provider": "nvidia", "id": "glm-5.2", "name": "GLM 5.2", "contextWindow": 1000000, "int": 24.4, "cost": {"input": 0, "output": 0}},
    ]}});
    let (_, told) = bridge.from_rpc(&line.to_string());
    let facts: Vec<&Value> = told
        .iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "omp_model_facts" => Some(&params["update"]["models"]),
            _ => None,
        })
        .collect();
    assert_eq!(facts.len(), 1, "{told:?}");
    assert_eq!(facts[0][0]["value"], "anthropic/claude-x");
    assert_eq!(facts[0][0]["intelligence"], 61.0);
    assert_eq!(facts[0][0]["new"], true);
    assert_eq!(facts[0][1]["price_in"], 0.0);
    // The options of the model menu are the same as before: a model is its value, its name and its description, and nothing else.
    let options = told.iter().find_map(|message| match message {
        Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "config_option_update" => Some(params["update"]["configOptions"].clone()),
        _ => None,
    });
    let model = options.as_ref().and_then(|options| options.as_array()).and_then(|options| options.iter().find(|option| option["id"] == "model"));
    let row = model.and_then(|model| model["options"].get(0)).expect("a row");
    assert!(row.get("int").is_none() && row.get("cost").is_none(), "{row}");
}
