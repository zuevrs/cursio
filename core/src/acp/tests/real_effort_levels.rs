//! The levels of effort that a real agent names for its models in the answer to `session/new` (`_meta.jetbrains.air.reasoningEfforts` on the entries of its option of models), read from the recordings of
//! `src/acp/tests/captures/`: Codex 2.13.0 names them for eleven of its twelve models and lists no option of effort, so those levels are all that a Thread has to draw its control from; Claude Code names them
//! for four of its five models and lists an option of effort besides. `acp::air::efforts_in` reads them in the order of the agent's own list, and a model that names none is left out.

use super::*;
use crate::acp::air::efforts_in;

/// The options that the answer to `session/new` of a recording lists.
fn options_of(recording: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(crate::testkit::tree::root().join("core/src/acp/tests/captures").join(recording)).unwrap_or_else(|why| panic!("{recording}: {why}"));
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|row| row["d"] == "<")
        .filter_map(|row| serde_json::from_str::<Value>(row["line"].as_str()?).ok())
        .find_map(|frame| frame["result"]["configOptions"].as_array().cloned())
        .unwrap_or_else(|| panic!("{recording} holds no answer to session/new that lists options"))
}

/// The option of models.
fn models_of(recording: &str) -> Value {
    options_of(recording).into_iter().find(|option| option["id"] == "model").unwrap_or_else(|| panic!("{recording} lists no option of models"))
}

/// The ids of the models that the option lists, in its order.
fn models_listed(option: &Value) -> Vec<String> {
    option["options"].as_array().expect("its models").iter().filter_map(|entry| entry["value"].as_str().map(str::to_string)).collect()
}

/// Whether the recording lists an option of how much the agent thinks, apart from what its models say.
fn lists_an_option_of_effort(recording: &str) -> bool {
    options_of(recording).iter().any(|option| option["category"] == "thought_level" || option["id"] == "reasoning_effort")
}

/// What the table of a recording must be: `said` of its `of` models, in the order of the list, each with its levels from the lowest and a recommended one that is among them.
fn holds(recording: &str, said: usize, of: usize) {
    let option = models_of(recording);
    let models = models_listed(&option);
    let table = efforts_in(&option);
    assert_eq!(models.len(), of, "{recording}: {models:?}");
    assert_eq!(table.len(), said, "{recording}: {table:?}");
    let place = |model: &str| models.iter().position(|listed| listed == model).expect("a model of the list");
    assert!(table.windows(2).all(|pair| place(pair[0].model.as_str()) < place(pair[1].model.as_str())), "{recording}: not in the order of the list: {table:?}");
    for efforts in &table {
        assert_eq!(efforts.values.first().map(String::as_str), Some("low"), "{recording}: {efforts:?}");
        assert!(efforts.values.len() >= 4, "{recording}: {efforts:?}");
        assert!(efforts.values.contains(&efforts.recommended), "{recording}: {efforts:?}");
    }
}

#[test]
fn a_real_codex_says_the_levels_of_effort_of_eleven_of_its_twelve_models_and_lists_no_option_of_effort() {
    holds("codex-2.13.0-command-stopped.jsonl", 11, 12);
    assert!(!lists_an_option_of_effort("codex-2.13.0-command-stopped.jsonl"));
}

#[test]
fn a_real_claude_code_says_the_levels_of_effort_of_four_of_its_five_models_and_lists_an_option_of_effort_too() {
    holds("claude-background-command.jsonl", 4, 5);
    assert!(lists_an_option_of_effort("claude-background-command.jsonl"));
}
