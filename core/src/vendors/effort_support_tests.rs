//! What the recorded starts of dsh and Devin say of effort, and what the footer of a Thread makes of each: how the two agents describe their effort support.
//!
//! dsh lists its levels with the model that its session begins on. A start on a DeepSeek model lists the option `reasoning_effort` (Off, Low, High, Max) and a start on a model of the local
//! router lists none, so its levels follow the model and are not a thing that the agent lacks. Devin lists none in any start that was recorded, though its docs say that some models have levels, and
//! the footer draws them from any option of the category `thought_level` (`chat_options::devin_levels_tests`). A start that lists no level is a Thread with no card for them and no level asked of the
//! agent, and the no of Devin's card (`thread_caps`) gives way to a session that lists some. Every start here is a file of a real run and the one typed option is the shape that those tests type;
//! nothing is run.

use super::VendorId;
use super::thread_caps::tests::start_of;
use super::thread_caps::{Run, Which};
use crate::chat::Setting;
use crate::chat_options::{fixtures, footer};
use serde_json::{Value, json};

/// The recorded starts of an agent: each file of its runs that holds an answer to `session/new`, with that answer. Its handshakes and captures are the files named `PREFIX*.jsonl` and its traces
/// are the files of `traces`; a file of a session that was opened again holds no answer of its own and is left out.
fn recorded_starts(prefix: &str, traces: &str) -> Vec<(String, Value)> {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    for (dir, named_by_prefix) in [("core/src/acp/tests/wires", true), ("core/src/acp/tests/captures", true), (traces, false)] {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".jsonl") && (!named_by_prefix || name.starts_with(prefix)) {
                files.push(format!("{dir}/{name}"));
            }
        }
    }
    files.sort();
    files
        .into_iter()
        .filter_map(|file| {
            let (_, session) = start_of(&file);
            (!session.is_null()).then_some((file, session))
        })
        .collect()
}

#[test]
fn dsh_lists_its_levels_with_the_model_its_session_begins_on_and_a_start_that_lists_none_has_no_card_for_them() {
    let starts = recorded_starts("dsh-", "core/src/vendors/traces/dsh");
    let (mut with_levels, mut without) = (0, 0);
    for (file, session) in &starts {
        let settings = fixtures::learned(session);
        let on_the_router = settings.iter().any(|setting| setting.category == "model" && setting.current.starts_with("[\"router\""));
        let levels: Vec<&Setting> = settings.iter().filter(|setting| setting.category == "thought_level").collect();
        let control = footer("dsh", &settings).model.unwrap_or_else(|| panic!("{file}: a Thread of dsh has a model chip"));
        if on_the_router {
            without += 1;
            assert!(levels.is_empty(), "{file}: a start on the router's model lists no level: {levels:?}");
            assert!(control.levels.is_empty() && control.levels_id.is_none() && control.level.is_none(), "{file}: and its footer has no card for levels");
        } else {
            with_levels += 1;
            assert_eq!(levels.len(), 1, "{file}: a start on any other model lists one option of levels: {levels:?}");
            assert_eq!(levels[0].id, "reasoning_effort", "{file}");
            let said: Vec<&str> = levels[0].choices.iter().map(|choice| choice.value.as_str()).collect();
            assert_eq!(said, ["off", "low", "high", "max"], "{file}: the levels that dsh says");
            let drawn: Vec<&str> = control.levels.iter().map(|level| level.value.as_str()).collect();
            assert_eq!(drawn, said, "{file}: a stop for each level that it said, in its order");
            assert_eq!(control.levels_id.as_deref(), Some("reasoning_effort"), "{file}: a pick of a stop is asked of the agent by its own option");
        }
    }
    assert!(with_levels > 0 && without > 0, "the recorded starts hold both kinds: {with_levels} list levels and {without} list none, of {}", starts.len());
}

#[test]
fn devin_lists_no_levels_in_any_recorded_start_and_the_levels_that_a_session_lists_win_over_its_card() {
    let starts = recorded_starts("devin-", "core/src/vendors/traces/devin");
    assert!(!starts.is_empty(), "the recorded starts of Devin are read");
    for (file, session) in &starts {
        let settings = fixtures::learned(session);
        assert!(settings.iter().all(|setting| setting.category != "thought_level"), "{file}: a start of Devin lists no level of effort");
        let control = footer("Devin", &settings).model.unwrap_or_else(|| panic!("{file}: a Thread of Devin has a model chip"));
        assert!(control.levels.is_empty() && control.levels_id.is_none() && control.level.is_none(), "{file}: and its footer has no card for levels");
    }
    // What its card says of that is a no, and the agent's own list gives way to nothing but itself: a model of Devin that has levels says them in its session, and the Thread draws them.
    let mut run = Run::of_card(Some(VendorId::Devin));
    assert!(run.get(Which::Effort).is_no(), "the card of Devin says that its start lists no level");
    let typed = json!({"sessionId": "typed", "configOptions": [
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "glm-5-2", "options": [{"value": "glm-5-2", "name": "GLM-5.2 High"}]},
        {"id": "thought_level", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": "high",
         "options": [{"value": "none", "name": "No Thinking"}, {"value": "high", "name": "High"}, {"value": "max", "name": "Max"}]}
    ]});
    let listed = fixtures::learned(&typed);
    run.at_settings(&listed);
    assert!(run.get(Which::Effort).is_yes() && run.draws(Which::Effort), "a session that lists levels is the agent speaking: {}", run.get(Which::Effort));
    let shown = run.drawn(&listed);
    assert!(shown.iter().any(|setting| setting.category == "thought_level"), "the levels reach the window: {shown:?}");
    assert_eq!(footer("Devin", &shown).model.map(|control| control.levels.len()), Some(3), "and the footer has a stop for each");
}
