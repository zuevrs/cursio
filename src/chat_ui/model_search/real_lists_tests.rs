//! The search of the model menu on the lists that agents really give: each agent of the fixtures, omp's list as it was recorded (one name on two routes), and dsh's list in groups. A query of
//! words with no join in it finds what it found before the route was looked in, and the words that join a provider and a model find the rows that say both. Logic only: no window.
use super::route_tests::control;
use super::*;
use crate::chat_ui::model_stars::starred_first;
use crate::testkit::chat_options::fixtures;
use chat_options::{ModelControl, ModelRow};
use serde_json::Value;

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

/// The model control that the window makes of what an agent said, where the agent has a model to choose.
fn model_of(who: &str, said: &Value) -> Option<ModelControl> {
    chat_options::footer(who, &fixtures::learned(said)).model
}

/// The values of the rows that `query` leaves of `control`, in the order the list draws them.
fn values(control: &ModelControl, query: &str) -> Vec<String> {
    plan(control, query).iter().filter_map(|line| if let Line::Model(row) = line { Some(row.value.clone()) } else { None }).collect()
}

/// What the search was before it looked in a route: every word in the name, the value and the group, as one text.
fn before(row: &ModelRow, words: &[String]) -> bool {
    let text = crate::fold::lower(&format!("{} {} {}", row.title, row.value, row.group));
    words.iter().all(|word| text.contains(word.as_str()))
}

/// What a person may type at a row: a word of its name or its group, a piece of its id, its whole id, a word of its name beside a piece of its id as two words, and as one word.
fn typed_at(row: &ModelRow) -> Vec<String> {
    let name: Vec<&str> = row.title.split_whitespace().collect();
    let pieces: Vec<&str> = row.value.split(JOINS).filter(|piece| !piece.is_empty()).collect();
    let mut typed: Vec<String> = name.iter().copied().chain(row.group.split_whitespace()).chain(pieces.iter().copied()).map(str::to_string).collect();
    typed.push(row.value.clone());
    if let (Some(word), Some(piece)) = (name.first(), pieces.first()) {
        typed.push(format!("{word} {piece}"));
        typed.push(format!("{piece}/{word}"));
    }
    typed
}

#[test]
fn words_with_no_join_find_in_every_list_of_the_fixtures_what_they_found_before_the_route_was_looked_in() {
    let mut asked = 0;
    for (name, who, said) in agents() {
        let Some(model) = model_of(who, &said) else { continue };
        for typed in model.rows.iter().flat_map(typed_at) {
            let words = words_of(&typed);
            for row in &model.rows {
                let (was, is) = (before(row, &words), matches(row, &words));
                assert!(!was || is, "{name}: {typed:?} found {:?} before and does not now", row.title);
                if !typed.contains(JOINS) {
                    assert_eq!(is, was, "{name}: {typed:?} at {:?}", row.title);
                }
                asked += 1;
            }
        }
        assert_eq!(values(&model, "").len(), model.rows.len(), "{name}: with nothing typed every row is in the list");
    }
    assert!(asked > 100, "the lists of the fixtures were asked a good many questions ({asked})");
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
fn omps_recorded_list_has_one_name_twice_and_a_route_finds_one_of_the_two_and_the_light_stays_on_its_own() {
    let model = model_of("omp 18.13.3", &omp_recorded()).expect("omp has a model to choose");
    let [_, _, one, other] = &model.rows[..] else { panic!("the recorded list has four models: {:?}", model.rows) };
    assert!(model.fast.is_none(), "no Fast mode row stands before the models, and the presses below count none");
    assert_eq!(one.title, other.title, "two rows share a name");
    assert_ne!(one.value, other.value, "and the route is what tells them apart");
    assert_eq!(values(&model, &one.title), [one.value.clone(), other.value.clone()], "the name finds both, as they were listed");
    assert_eq!(values(&model, &one.value), [one.value.clone()], "the route of one finds the one");
    assert_eq!(values(&model, &other.value), [other.value.clone()]);
    let (provider, id) = other.value.split_once('/').expect("a route is `provider/id`");
    assert_eq!(values(&model, &format!("{id}/{provider}")).len(), 1, "the pieces, in the other order, find the one");
    assert_eq!(values(&model, &format!("{} {provider}", one.title)).len(), 2, "a name and the provider that all four have");
    // The light follows the value: a word that keeps both leaves it at the row's place in that list, a word of the other route takes the row away and puts no one else in its place.
    let at = |query: &str, value: &str| presses_to(&plan(&model, query), &|row| row.value == value);
    let walk = |before: usize| Some(before + PRESSES_BESIDES_ROWS);
    assert_eq!(at("", &other.value), walk(3));
    assert_eq!(at(&one.title, &other.value), walk(1));
    assert_eq!(at(&one.value, &other.value), None, "the sibling of the same name is not the row that was lit");
    assert_eq!(at(&one.value, &one.value), walk(0));
}

#[test]
fn an_agents_models_are_found_by_the_provider_and_the_route_with_the_name_and_without_it() {
    let model = model_of("omp", &fixtures::omp_non_reasoning()).expect("omp has a model to choose");
    let found = |query: &str| values(&model, query);
    assert_eq!(found("llm-router"), ["llm-router/deepseek", "llm-router/glm-5.3-flashx"], "a provider that the names do not say");
    assert_eq!(found("router/deepseek"), ["llm-router/deepseek"], "a whole piece of the route");
    assert_eq!(found("llm-router/flashx"), ["llm-router/glm-5.3-flashx"], "the provider and a word of the name");
    assert_eq!(found("anthropic/sonnet"), ["anthropic/claude-sonnet-4-5"]);
    assert_eq!(found("deepseek anthropic"), Vec::<String>::new());
    let opencode = model_of("OpenCode", &fixtures::opencode()).expect("OpenCode has a model to choose");
    assert_eq!(values(&opencode, "openai/gpt"), ["openai/gpt-5.2"]);
    assert_eq!(values(&opencode, "anthropic"), ["anthropic/claude-sonnet-4-5"]);
}

#[test]
fn dsh_in_groups_is_found_by_the_group_and_the_route_and_a_star_moves_a_row_and_not_the_light() {
    let model = model_of("dsh", &fixtures::dsh()).expect("dsh has a model to choose");
    let [chat, reasoner, claude] = &model.rows[..] else { panic!("the fixture has three models: {:?}", model.rows) };
    assert!(model.fast.is_none(), "no Fast mode row stands before the models, and the presses below count none");
    let found = |query: &str| values(&model, query);
    assert_eq!(found("deepseek"), [chat.value.clone(), reasoner.value.clone()], "the group, the name and the route say it");
    assert_eq!(found("deepseek/reasoner"), [reasoner.value.clone()], "the pieces of a route that says it twice");
    assert_eq!(found("deepseek r1"), [reasoner.value.clone()]);
    assert_eq!(found("anthropic/sonnet"), [claude.value.clone()]);
    assert_eq!(found("deepseek/sonnet"), Vec::<String>::new());
    assert_eq!(plan(&model, "deepseek/sonnet"), [Line::Nothing]);
    assert_eq!(plan(&model, "anthropic"), [Line::Group("Anthropic"), Line::Model(claude)], "a group is told once, before its first row that stays");
    // A model starred while the menu is open moves up inside its group; the light is on the value, so it is on the row where the row is now.
    let on = |lines: &[Line<'_>], row: &ModelRow| presses_to(lines, &|other| other.value == row.value);
    let walk = |before: usize| Some(before + PRESSES_BESIDES_ROWS);
    let plain = plan(&model, "");
    let starred = starred_first(plan(&model, ""), std::slice::from_ref(&reasoner.value));
    assert_eq!((on(&plain, chat), on(&plain, reasoner), on(&plain, claude)), (walk(0), walk(1), walk(2)));
    assert_eq!((on(&starred, chat), on(&starred, reasoner), on(&starred, claude)), (walk(1), walk(0), walk(2)));
    let narrowed = plan(&model, "deepseek");
    assert_eq!((on(&narrowed, reasoner), on(&narrowed, claude)), (walk(1), None), "the row that the word left out has no place");
    let empty = control(Vec::new());
    assert_eq!(on(&plan(&empty, ""), chat), None, "and nothing is lit where the agent lists nothing");
}
