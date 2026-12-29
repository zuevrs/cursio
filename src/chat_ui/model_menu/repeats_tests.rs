//! The id that a row says after a name that two models share (`repeats`, fix137 i6): which rows say one, and the proof that a list with no repeat is
//! drawn as it was, for every agent of `chat_options::fixtures` and for omp's own list as it was recorded.

use super::repeats::{id_note, repeating};
use crate::chat_options::{self, ModelRow};
use crate::testkit::chat_options::fixtures;
use serde_json::Value;

fn row(value: &str, title: &str) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: String::new(), current: false }
}

/// What each row of `rows` says after its name, read over all of them as the menu reads it.
fn notes(rows: &[ModelRow]) -> Vec<Option<String>> {
    let repeats = repeating(rows);
    rows.iter().map(|row| id_note(&repeats, row)).collect()
}

fn said(id: &str) -> Option<String> {
    Some(id.to_string())
}

#[test]
fn a_name_that_is_in_the_list_twice_says_the_id_of_each_row_and_a_name_that_is_there_once_says_nothing() {
    let rows = [row("anthropic/sonnet", "Claude Sonnet"), row("openai/gpt-5", "GPT-5"), row("openai/gpt-5-high", "GPT-5"), row("google/pro", "Gemini Pro")];
    assert_eq!(notes(&rows), [None, said("openai/gpt-5"), said("openai/gpt-5-high"), None]);
}

#[test]
fn a_name_that_is_in_the_list_three_times_says_the_id_of_all_three() {
    let rows = [row("a/one", "Pro"), row("a/two", "Pro"), row("b/three", "Pro")];
    assert_eq!(notes(&rows), [said("a/one"), said("a/two"), said("b/three")]);
}

#[test]
fn case_and_the_spaces_around_a_name_do_not_hide_a_repeat() {
    let rows = [row("a/one", "GPT-5"), row("a/two", " gpt-5 ")];
    assert_eq!(notes(&rows), [said("a/one"), said("a/two")]);
}

#[test]
fn a_row_whose_id_is_its_name_or_has_no_id_says_nothing_even_in_a_repeat() {
    // The same words twice tell nothing; an id that is empty is nothing to say.
    let rows = [row("fast", "fast"), row("other/fast", "fast"), row("", "Pro"), row("b/pro", "Pro")];
    assert_eq!(notes(&rows), [None, said("other/fast"), None, said("b/pro")]);
}

#[test]
fn a_list_of_one_model_or_of_none_says_nothing() {
    assert_eq!(notes(&[]), Vec::<Option<String>>::new());
    assert_eq!(notes(&[row("a/one", "Pro")]), [None]);
}

/// Each agent of the fixtures, with the name the window calls it and what it says in `session/new`.
fn agents() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("omp, a model that does not reason", "omp", fixtures::omp_non_reasoning()),
        ("omp, a model that reasons", "omp", fixtures::omp_reasoning()),
        ("Claude Code", "Claude", fixtures::claude_code()),
        ("Codex", "Codex", fixtures::codex()),
        ("Codex, the newest presets", "Codex", fixtures::codex_new()),
        ("Cursor Agent, a select of how much it thinks", "Cursor", fixtures::cursor_select()),
        ("Cursor Agent, a switch of thinking", "Cursor", fixtures::cursor_boolean()),
        ("OpenCode", "OpenCode", fixtures::opencode()),
        ("Pi", "Pi", fixtures::pi()),
        ("dsh", "dsh", fixtures::dsh()),
        ("Gemini CLI", "Gemini CLI", fixtures::gemini()),
    ]
}

#[test]
fn no_agent_of_the_fixtures_has_two_models_of_one_name_so_that_none_of_their_menus_is_drawn_other_than_it_was() {
    for (name, who, said_by_agent) in agents() {
        let footer = chat_options::footer(who, &fixtures::learned(&said_by_agent));
        let Some(model) = footer.model else { continue };
        assert!(repeating(&model.rows).is_empty(), "{name}: a name that is in its list twice would change its menu: {:?}", repeating(&model.rows));
        assert!(notes(&model.rows).iter().all(Option::is_none), "{name}: no row says an id");
    }
}

/// What omp said in `session/new` when it was recorded (`omp-18.13.3-acp-handshake.jsonl`, line 4, scrubbed): four models, two of them under ONE name.
fn omp_recorded() -> Value {
    let wire = include_str!("../../../core/src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl");
    wire.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["d"] == "<")
        .find_map(|line| {
            let message: Value = serde_json::from_str(line["line"].as_str()?).ok()?;
            message["result"]["configOptions"].is_array().then(|| message["result"].clone())
        })
        .expect("the answer of `session/new` with the options in the recorded wire")
}

#[test]
fn omps_recorded_list_has_one_name_twice_and_the_two_rows_say_which_model_each_is() {
    let footer = chat_options::footer("omp 18.13.3", &fixtures::learned(&omp_recorded()));
    let model = footer.model.expect("omp has a model to choose");
    assert_eq!(model.rows.len(), 4, "the recorded list has four models");
    let titles: Vec<&str> = model.rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles.iter().filter(|title| **title == titles[2]).count(), 2, "two rows share a name: {titles:?}");
    // MENDED to the new fact: omp's models stand under a label of their provider, and a row under a label that names its provider does not say the provider again (`id_note`), so each of the
    // two rows says the rest of its id: the ids are still what tells them apart.
    let (first, second) = (&model.rows[2], &model.rows[3]);
    assert!(!first.group.is_empty() && first.group == second.group, "the two rows stand under one label of their provider: {first:?} {second:?}");
    let rest = |row: &ModelRow| said(row.value.strip_prefix(&format!("{}/", row.group)).expect("the id of a row under a provider's label begins with the provider"));
    assert_eq!(notes(&model.rows), [None, None, rest(first), rest(second)], "the two rows of the shared name say the rest of their ids and the two others say nothing");
    assert_ne!(rest(first), rest(second), "the ids are what tells them apart");
}
