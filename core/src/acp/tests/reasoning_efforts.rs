//! The levels of effort that each model of an agent says it has before it is picked (`_meta.jetbrains.air.reasoningEfforts` on the model's own entry of the agent's option of models;
//! `acp::air::reasoning_efforts_of`, `efforts_in`): the key is read by its exact name and one that is not well made reads as none; what is read is told to the window once
//! (`Event::Efforts`), held with the Thread and told again to a window that comes later; no capability is named for it, and an agent that says none says nothing new. A stand-in agent is a
//! list of messages, never a real one.

use super::*;
use crate::acp::air::{efforts_in, reasoning_efforts_of};

const CLAUDE: &str = "claude-agent-acp";

fn levels(values: &[&str], recommended: &str) -> Value {
    json!({"values": values, "recommended": recommended})
}

/// An entry of a model option that says its levels.
fn entry(value: &str, efforts: Value) -> Value {
    json!({"value": value, "name": value.to_uppercase(), "_meta": {"jetbrains": {"air": {"version": 1, "reasoningEfforts": efforts}}}})
}

/// An entry that says nothing of its levels: a model with none, or an agent that sends no such key.
fn bare(value: &str) -> Value {
    json!({"value": value, "name": value.to_uppercase()})
}

fn models(entries: Vec<Value>) -> Value {
    json!({"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sonnet", "options": entries})
}

fn said(model: &str, values: &[&str], recommended: &str) -> chat::ModelEfforts {
    chat::ModelEfforts { model: model.into(), values: values.iter().map(|value| (*value).to_string()).collect(), recommended: recommended.into() }
}

#[test]
fn a_key_that_is_well_made_is_read_and_each_way_of_being_wrong_is_no_key_at_all() {
    let good = entry("opus", levels(&["low", "medium", "high"], "medium"));
    assert_eq!(reasoning_efforts_of(&good), Some(said("opus", &["low", "medium", "high"], "medium")));
    // The first is the lowest and the last the highest, as the bridge lists them; a level that is said twice is kept once, where it first stood; the words round the recommended one are let go of.
    let twice = entry("opus", levels(&["low", "high", "low", "max"], " high "));
    assert_eq!(reasoning_efforts_of(&twice), Some(said("opus", &["low", "high", "max"], "high")));
    for (case, efforts) in [
        ("the key is a string", json!("low to high")),
        ("the key is a list", json!(["low", "high"])),
        ("the key is null", Value::Null),
        ("values is a string", json!({"values": "low", "recommended": "low"})),
        ("values has a number", json!({"values": ["low", 3], "recommended": "low"})),
        ("values has a blank", json!({"values": ["low", "  "], "recommended": "low"})),
        ("values is empty", json!({"values": [], "recommended": "low"})),
        ("recommended is none of the values", levels(&["low", "high"], "max")),
        ("recommended is a number", json!({"values": ["low", "high"], "recommended": 1})),
        ("recommended is blank", levels(&["low", "high"], " ")),
        ("recommended is missing", json!({"values": ["low", "high"]})),
        ("values is missing", json!({"recommended": "low"})),
    ] {
        assert_eq!(reasoning_efforts_of(&entry("opus", efforts)), None, "{case}");
    }
    // The key stands only where it is said: under `_meta.jetbrains.air`, on an entry that names its model.
    let efforts = levels(&["low", "high"], "low");
    assert_eq!(reasoning_efforts_of(&bare("opus")), None, "no `_meta`");
    assert_eq!(reasoning_efforts_of(&json!({"value": "opus", "_meta": {"reasoningEfforts": efforts}})), None, "not under jetbrains.air");
    assert_eq!(reasoning_efforts_of(&json!({"value": "opus", "_meta": {"jetbrains": {"air": "yes"}}})), None, "air is not an object");
    assert_eq!(reasoning_efforts_of(&json!({"name": "OPUS", "_meta": {"jetbrains": {"air": {"reasoningEfforts": efforts}}}})), None, "the entry names no model");
    assert_eq!(reasoning_efforts_of(&entry("", levels(&["low", "high"], "low"))), None, "the model's name is empty");
}

#[test]
fn a_table_is_kept_to_what_a_window_takes_and_nothing_is_cut_to_fit() {
    // Ten levels are the most that a model has, and eleven are no key; an id that is too long or has a control character in it is no key either, and a level that was cut would be none of the agent's.
    let ids: Vec<String> = (0..11).map(|n| format!("level-{n}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert!(reasoning_efforts_of(&entry("opus", levels(&ids[..10], "level-3"))).is_some());
    assert_eq!(reasoning_efforts_of(&entry("opus", levels(&ids, "level-3"))), None);
    let (long, longest) = ("x".repeat(49), "x".repeat(48));
    assert_eq!(reasoning_efforts_of(&entry("opus", levels(&["low", long.as_str()], "low"))), None);
    assert!(reasoning_efforts_of(&entry("opus", levels(&["low", longest.as_str()], "low"))).is_some());
    assert_eq!(reasoning_efforts_of(&entry("opus", levels(&["low", "hi\u{7}gh"], "low"))), None);
    assert!(reasoning_efforts_of(&entry(&"m".repeat(128), levels(&["low"], "low"))).is_some());
    assert_eq!(reasoning_efforts_of(&entry(&"m".repeat(129), levels(&["low"], "low"))), None);
    // A list of a hundred thousand levels that are all one is read as one; one of a hundred thousand that differ is given up at the eleventh.
    let same: Vec<&str> = vec!["low"; 100_000];
    assert_eq!(reasoning_efforts_of(&entry("opus", levels(&same, "low"))), Some(said("opus", &["low"], "low")));
    let others: Vec<String> = (0..100_000).map(|n| format!("l{n}")).collect();
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    assert_eq!(reasoning_efforts_of(&entry("opus", levels(&others, "l1"))), None);
    // Of seventy models that say levels the table has the first sixty-four.
    let seventy: Vec<Value> = (0..70).map(|n| entry(&format!("m{n}"), levels(&["low", "high"], "low"))).collect();
    let table = efforts_in(&models(seventy));
    assert_eq!((table.len(), table[0].model.as_str(), table[63].model.as_str()), (64, "m0", "m63"));
}

#[test]
fn the_models_that_say_levels_are_read_from_a_flat_list_and_from_groups_in_the_order_of_the_list() {
    let flat = models(vec![entry("sonnet", levels(&["low", "high"], "high")), bare("haiku"), entry("opus", levels(&["low", "medium", "max"], "medium"))]);
    assert_eq!(efforts_in(&flat), [said("sonnet", &["low", "high"], "high"), said("opus", &["low", "medium", "max"], "medium")]);
    // The entries of a group are among them, and a model that the list has twice is read where it first stands.
    let grouped = models(vec![
        json!({"group": "claude", "name": "Claude", "options": [entry("sonnet", levels(&["low", "high"], "high")), bare("haiku")]}),
        json!({"group": "more", "name": "More", "options": [entry("sonnet", levels(&["max"], "max")), entry("opus", levels(&["low", "max"], "low"))]}),
    ]);
    assert_eq!(efforts_in(&grouped), [said("sonnet", &["low", "high"], "high"), said("opus", &["low", "max"], "low")]);
    // An option with no list, a list of things that are no entries, and an option that says nothing give no table.
    assert!(efforts_in(&json!({"id": "model"})).is_empty());
    assert!(efforts_in(&json!({"id": "model", "options": [1, "two", null]})).is_empty());
    assert!(efforts_in(&models(vec![bare("sonnet"), bare("opus")])).is_empty());
}

/// What a Thread of Claude Code's bridge is told in its answer to `session/new`; the bridge says no capability of the extensions in `initialize`.
fn up_with(options: Vec<Value>) -> Talk {
    let mut talk = Talk::new(Options { command: vec![CLAUDE.into()], ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": CLAUDE, "version": "1"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": options}}));
    talk
}

fn efforts_told(told: &[chat::Event]) -> Vec<Vec<chat::ModelEfforts>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Efforts { table } => Some(table.clone()),
            _ => None,
        })
        .collect()
}

fn snapshot(options: Vec<Value>) -> Value {
    json!({"sessionUpdate": "config_option_update", "configOptions": options})
}

fn effort_option() -> Value {
    json!({"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]})
}

#[test]
fn what_the_models_say_of_their_levels_is_told_once_and_again_only_when_it_changes() {
    let both = models(vec![entry("sonnet", levels(&["low", "high"], "high")), bare("haiku"), entry("opus", levels(&["low", "medium", "max"], "medium"))]);
    let mut talk = up_with(vec![both.clone(), effort_option()]);
    let table = vec![said("sonnet", &["low", "high"], "high"), said("opus", &["low", "medium", "max"], "medium")];
    let told = talk.heard();
    assert_eq!(efforts_told(&told), std::slice::from_ref(&table), "told once, with the levels of the models that say them, in the order of the list: {told:?}");
    // The same snapshot of the options tells nothing again.
    talk.update(snapshot(vec![both.clone(), effort_option()]));
    assert!(efforts_told(&talk.heard()).is_empty());
    // A change in the levels of one model, a model that goes, and a list that says none each tell the table as it is now.
    let less = models(vec![entry("sonnet", levels(&["low", "high"], "low")), bare("haiku"), entry("opus", levels(&["low", "medium", "max"], "medium"))]);
    talk.update(snapshot(vec![less, effort_option()]));
    assert_eq!(efforts_told(&talk.heard()), [vec![said("sonnet", &["low", "high"], "low"), said("opus", &["low", "medium", "max"], "medium")]]);
    talk.update(snapshot(vec![models(vec![entry("opus", levels(&["low", "medium", "max"], "medium"))])]));
    assert_eq!(efforts_told(&talk.heard()), [vec![said("opus", &["low", "medium", "max"], "medium")]]);
    talk.update(snapshot(vec![models(vec![bare("sonnet"), bare("opus")])]));
    assert_eq!(efforts_told(&talk.heard()), [Vec::<chat::ModelEfforts>::new()], "the bridge that stops saying them takes them back");
    talk.update(snapshot(vec![models(vec![bare("sonnet"), bare("opus")])]));
    assert!(efforts_told(&talk.heard()).is_empty(), "and says it once");
    // An update that carries no list of options says nothing of them: what the window holds stays.
    talk.update(snapshot(vec![both]));
    talk.heard();
    talk.update(json!({"sessionUpdate": "config_option_update"}));
    assert!(efforts_told(&talk.heard()).is_empty());
}

#[test]
fn the_option_that_the_footer_takes_for_the_model_is_the_one_whose_levels_are_read() {
    // The model option is found by its category or its name, as `chat_options::footer` finds it: a level option that carries the same key on its entries is not read.
    let by_name = json!({"id": "model", "name": "Model", "type": "select", "currentValue": "sonnet", "options": [entry("sonnet", levels(&["low", "high"], "low"))]});
    let by_category = json!({"id": "picker", "name": "Pick", "category": "model", "type": "select", "currentValue": "sonnet", "options": [entry("sonnet", levels(&["low", "high"], "low"))]});
    let level_option = json!({"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "low", "options": [entry("low", levels(&["low", "high"], "low"))]});
    for (case, options) in [("by its name", vec![by_name.clone()]), ("by its category", vec![by_category.clone()]), ("with a level option first", vec![level_option.clone(), by_name.clone()])] {
        let mut talk = up_with(options);
        assert_eq!(efforts_told(&talk.heard()), [vec![said("sonnet", &["low", "high"], "low")]], "{case}");
    }
    let mut talk = up_with(vec![level_option]);
    assert!(efforts_told(&talk.heard()).is_empty(), "an option that is no model option says no levels of models");
}

#[test]
fn a_window_that_comes_later_is_told_the_table_again_and_the_log_keeps_it_until_it_is_told_a_new_one() {
    let mut talk = up_with(vec![models(vec![entry("sonnet", levels(&["low", "high"], "high")), bare("haiku")]), effort_option()]);
    talk.heard();
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(efforts_told(&again), [vec![said("sonnet", &["low", "high"], "high")]], "{again:?}");
    let mut log = chat::ChatLog::default();
    for event in again {
        log.apply(event);
    }
    assert_eq!(log.efforts, [said("sonnet", &["low", "high"], "high")]);
    // A Thread that begins again says what it has said before the rest, and what is told next replaces what the log held.
    log.apply(chat::Event::Reset);
    assert!(log.efforts.is_empty(), "a log that begins again holds none until it is told");
    log.apply(chat::Event::Efforts { table: vec![said("opus", &["low", "max"], "max")] });
    log.apply(chat::Event::Efforts { table: Vec::new() });
    assert!(log.efforts.is_empty());
}

#[test]
fn an_agent_whose_options_carry_no_key_is_told_nothing_and_says_nothing_new() {
    // omp, OpenCode, Cursor Agent and dsh send no key: no event, whatever the options are, and none for a Thread whose answer has no options at all.
    let mut talk = up_with(vec![models(vec![bare("sonnet"), bare("opus")]), effort_option(), json!({"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "a", "options": [bare("a")]})]);
    let told = talk.heard();
    assert!(efforts_told(&told).is_empty(), "{told:?}");
    let mut plain = Talk::new(chatty());
    plain.up();
    assert!(efforts_told(&plain.heard()).is_empty());
    plain.says(chat::Input::Resend);
    assert!(efforts_told(&plain.heard()).is_empty(), "a window that comes later is told none either");
}

#[test]
fn no_capability_is_named_to_either_bridge_for_the_levels_to_be_heard() {
    // `initialize` says the capabilities that the card of the agent lists (`VendorSpec::air`), and none of them is called for these levels: they are heard from a bridge that was told none
    // (`up_with`), and a card that names a new capability for them would be a new fact that this line says.
    for program in [CLAUDE, "codex-acp"] {
        let mut talk = Talk::new(Options { command: vec![program.into()], ..chatty() });
        talk.ev(Ev::Start);
        let named = talk.sent[0]["params"]["clientCapabilities"]["_meta"]["jetbrains"]["air"]["capabilities"].as_array().expect("the capabilities that the card lists");
        assert!(!named.is_empty());
        for name in named.iter().filter_map(Value::as_str) {
            assert!(!name.to_lowercase().contains("effort") && !name.to_lowercase().contains("reasoning"), "{program}: {name}");
        }
    }
}
