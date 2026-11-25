//! What a model's control keeps of the levels of effort that the agent says each of its models has (`Footer::efforts`, `ModelRange`, `chat::ModelEfforts`): the range that a row says in the agent's own
//! words, the model that a range belongs to, and where nothing is said. The Thread of Claude Code and the Thread of Codex are made from the frames of `vendors/fixtures/`, as the agents say them.

use super::*;
use serde_json::Value;

const CLAUDE: &str = include_str!("../vendors/fixtures/claude.json");
const CODEX: &str = include_str!("../vendors/fixtures/codex.json");

fn said(model: &str, values: &[&str], recommended: &str) -> chat::ModelEfforts {
    chat::ModelEfforts { model: model.into(), values: values.iter().map(|value| (*value).to_string()).collect(), recommended: recommended.into() }
}

/// The footer of a Thread of `who` that the frame makes, with what the agent says of its models' levels taken in.
fn footer_of(who: &str, frame: &str, table: &[chat::ModelEfforts]) -> Footer {
    let frame: Value = serde_json::from_str(frame).expect("a frame of `vendors/fixtures/` is JSON");
    let mut footer = footer(who, &fixtures::learned(&frame));
    footer.efforts(table);
    footer
}

/// What the row of the model `value` says after its name, none where it says nothing.
fn words_of(footer: &Footer, value: &str) -> Option<String> {
    footer.model.as_ref().and_then(|model| model.range_of(value)).map(ModelRange::words)
}

#[test]
fn a_row_says_the_lowest_and_the_highest_level_of_its_model_in_the_agents_own_words() {
    // Claude Code: one model with all five levels, one with three, and the frame's list of levels names each of them (`Xhigh` is the agent's own spelling).
    let claude = footer_of("Claude Code", CLAUDE, &[said("model-a", &["low", "medium", "high", "xhigh", "max"], "high"), said("model-b", &["low", "medium", "high"], "medium")]);
    assert_eq!(words_of(&claude, "model-a").as_deref(), Some("Low to Max"));
    assert_eq!(words_of(&claude, "model-b").as_deref(), Some("Low to High"));
    // Codex: six levels, the highest of them `Ultra`.
    let codex = footer_of("Codex", CODEX, &[said("model-a", &["low", "medium", "high", "xhigh", "max", "ultra"], "xhigh")]);
    assert_eq!(words_of(&codex, "model-a").as_deref(), Some("Low to Ultra"));
    // A model that the agent says nothing of has no range: its row is the row that it was.
    assert_eq!(words_of(&codex, "model-b"), None);
    assert!(codex.model.as_ref().is_some_and(|model| model.range_of("model-b").is_none()));
}

#[test]
fn a_model_with_one_level_says_that_level_and_a_range_is_only_for_a_model_with_a_choice() {
    let claude = footer_of("Claude Code", CLAUDE, &[said("model-a", &["high"], "high")]);
    assert_eq!(words_of(&claude, "model-a").as_deref(), Some("High"));
    let range = claude.model.as_ref().and_then(|model| model.range_of("model-a")).expect("the model says its level");
    assert_eq!(range.count, 1);
}

#[test]
fn the_levels_that_the_option_of_the_model_in_use_does_not_list_have_the_spelling_of_their_ids() {
    // `model-b` says two levels that the option of the model in use (`model-a`) does not have; `low` it has, and its own word for it is the one that the row says.
    let claude = footer_of("Claude Code", CLAUDE, &[said("model-b", &["minimal", "low", "ultra"], "low")]);
    let range = claude.model.as_ref().and_then(|model| model.range_of("model-b")).expect("the model says its levels");
    assert_eq!(range.words(), "Minimal to Ultra");
    assert_eq!(range.count, 3);
    assert_eq!(range.recommended, "Low", "the level that the agent recommends is named as the others are");
    assert_eq!(range.recommended_line(), "Recommended effort: Low");
}

#[test]
fn a_name_of_a_level_that_is_very_long_is_cut_so_that_the_range_stays_short() {
    let long = "an-extremely-long-name-of-a-level-that-nobody-would-read-in-a-row";
    let claude = footer_of("Claude Code", CLAUDE, &[said("model-b", &["low", long], "low")]);
    let range = claude.model.as_ref().and_then(|model| model.range_of("model-b")).expect("the model says its levels");
    assert_eq!(range.high.chars().count(), 24);
    assert!(range.words().starts_with("Low to An-extremely"), "{}", range.words());
}

#[test]
fn a_range_belongs_to_the_model_that_the_agent_named_and_a_model_that_the_list_does_not_have_gets_none() {
    let claude = footer_of(
        "Claude Code",
        CLAUDE,
        &[said("nobody", &["low", "high"], "low"), said("model-b", &["medium", "high"], "high"), said("model-b", &["low", "max"], "low")],
    );
    let model = claude.model.as_ref().expect("a model");
    assert_eq!(model.efforts.iter().map(|range| range.model.as_str()).collect::<Vec<_>>(), ["model-b"], "a model that the list lacks is let go of, and one that is named twice has its first: {:?}", model.efforts);
    assert_eq!(words_of(&claude, "model-b").as_deref(), Some("Medium to High"));
    assert_eq!(words_of(&claude, "nobody"), None);
}

#[test]
fn where_the_agents_own_settings_force_the_level_no_model_says_a_range() {
    let frame: Value = serde_json::from_str(CLAUDE).expect("a frame is JSON");
    let mut footer = footer("Claude Code", &fixtures::learned(&frame));
    let model = footer.model.as_mut().expect("a model");
    model.forced = Some(ForcedLevel { name: "Max".into(), words: "Set in your Claude settings".into(), id: "effort".into() });
    model.efforts = vec![ModelRange { model: "model-a".into(), low: "Low".into(), high: "Max".into(), count: 5, recommended: "High".into() }];
    footer.efforts(&[said("model-a", &["low", "high", "max"], "high")]);
    assert!(footer.model.as_ref().is_some_and(|model| model.efforts.is_empty()), "the levels are no choice: {:?}", footer.model.as_ref().map(|model| &model.efforts));
}

#[test]
fn an_agent_that_says_no_levels_has_the_footer_that_it_had() {
    // omp, and every agent of the table that sends no key: an empty table changes nothing, and a table that names no model of the list changes nothing either.
    let settings = fixtures::learned(&fixtures::omp_non_reasoning());
    let before = footer("omp", &settings);
    let mut after = before.clone();
    after.efforts(&[]);
    assert_eq!(before, after);
    after.efforts(&[said("not-one-of-omps-models", &["low", "high"], "low")]);
    assert_eq!(before, after);
    // A footer with no model takes in nothing and does not fail.
    let mut bare = footer("", &[]);
    bare.efforts(&[said("model-a", &["low"], "low")]);
    assert!(bare.model.is_none());
}

#[test]
fn a_table_that_is_told_again_replaces_the_one_before_it() {
    let frame: Value = serde_json::from_str(CODEX).expect("a frame is JSON");
    let mut footer = footer("Codex", &fixtures::learned(&frame));
    footer.efforts(&[said("model-a", &["low", "ultra"], "low"), said("model-b", &["low", "high"], "high")]);
    assert_eq!(footer.model.as_ref().map(|model| model.efforts.len()), Some(2));
    footer.efforts(&[said("model-b", &["low", "high"], "high")]);
    assert_eq!(footer.model.as_ref().map(|model| model.efforts.len()), Some(1));
    footer.efforts(&[]);
    assert_eq!(footer.model.as_ref().map(|model| model.efforts.len()), Some(0));
}
