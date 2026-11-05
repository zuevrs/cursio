//! `model_stars` and `small_job_model` (`build138_thread_send_models` t2): the models that a person starred in a Thread's list of models, and the model that
//! writes the small jobs of an agent. Both are tables by the key of the agent's card, read as every table is (a value of the wrong kind is left out with its line and
//! the rest of the file is kept), held to what a list can hold, and written by the window one agent at a time: an agent with nothing to say has no key, and a
//! table that is left with nothing goes with its last key.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_file_with_neither_table_has_no_star_and_no_model_for_small_jobs() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.model_stars.is_empty());
        assert!(config.small_job_model.is_empty());
        assert!(config.stars_of("claude").is_empty());
        assert_eq!(config.small_job_model_of("claude"), None);
    }
}

#[test]
fn the_two_tables_are_read_by_the_key_of_the_agent() {
    let config = Config::parse(
        "[model_stars]\nclaude = [\"sonnet\", \"haiku\"]\nomp = [\"anthropic/claude-sonnet-4\"]\n\n[small_job_model]\nclaude = \"haiku\"\n",
    )
    .unwrap();
    assert_eq!(config.stars_of("claude"), ["sonnet", "haiku"], "in the order they were starred");
    assert_eq!(config.stars_of("omp"), ["anthropic/claude-sonnet-4"]);
    assert!(config.stars_of("codex").is_empty(), "an agent that is not in the table has none");
    assert_eq!(config.small_job_model_of("claude"), Some("haiku"));
    assert_eq!(config.small_job_model_of("codex"), None);
}

#[test]
fn a_value_of_the_wrong_kind_is_left_out_with_its_line_and_the_rest_is_kept() {
    let text = "theme = \"dark\"\n\n[model_stars]\nclaude = \"sonnet\"\ncodex = [\"gpt-5\"]\n\n[small_job_model]\nclaude = [\"haiku\"]\ncodex = \"gpt-5-mini\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!(left_out.len(), 2, "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("model_stars") && left.line == 4), "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("small_job_model") && left.line == 8), "{left_out:?}");
    assert_eq!(config.stars_of("codex"), ["gpt-5"], "the key that is good stays");
    assert!(config.stars_of("claude").is_empty());
    assert_eq!(config.small_job_model_of("codex"), Some("gpt-5-mini"));
    assert_eq!(config.small_job_model_of("claude"), None);
}

#[test]
fn a_hand_made_file_is_held_to_what_a_list_can_hold() {
    let many: Vec<String> = (0..MOST_STARS + 10).map(|n| format!("model-{n}")).collect();
    let quoted: Vec<String> = many.iter().map(|word| format!("\"{word}\"")).collect();
    let long = "x".repeat(300);
    let text = format!(
        "[model_stars]\nclaude = [{}]\ncodex = [\" gpt-5 \", \"gpt-5\", \"\", \"two\\nlines\", \"{long}\"]\nomp = [\"\", \"  \"]\n\n[small_job_model]\nclaude = \"  haiku  \"\ncodex = \"\"\nomp = \"{long}\"\n",
        quoted.join(", ")
    );
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.stars_of("claude").len(), MOST_STARS, "the first ones are kept");
    assert_eq!(config.stars_of("claude")[0], "model-0");
    assert_eq!(config.stars_of("codex"), ["gpt-5"], "trimmed, kept once, and what cannot be a model's value is left out");
    assert!(!config.model_stars.contains_key("omp"), "an agent with none left has no key");
    assert_eq!(config.small_job_model_of("claude"), Some("haiku"), "trimmed");
    assert_eq!(config.small_job_model_of("codex"), None, "an empty word is no model");
    assert_eq!(config.small_job_model_of("omp"), None, "nor one that is too long to be one");
}

/// How many lines of a file hold the key (a line of the template that is commented out is not one).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn a_star_writes_one_key_in_its_table_and_the_last_one_taken_off_takes_the_table_with_it() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let one = apply(start, &Pick::ModelStars("claude", strings(&["sonnet"])).changes()).unwrap();
        assert_eq!(Config::parse(&one).unwrap().stars_of("claude"), ["sonnet"]);
        assert!(one.contains("[model_stars]"), "{one}");
        let two = apply(&one, &Pick::ModelStars("claude", strings(&["sonnet", "haiku"])).changes()).unwrap();
        assert_eq!(Config::parse(&two).unwrap().stars_of("claude"), ["sonnet", "haiku"]);
        assert_eq!(lines_of(&two, "claude = [\"sonnet\""), 1, "the same key is changed in place:\n{two}");
        let other = apply(&two, &Pick::ModelStars("codex", strings(&["gpt-5"])).changes()).unwrap();
        let both = Config::parse(&other).unwrap();
        assert_eq!((both.stars_of("claude").len(), both.stars_of("codex").len()), (2, 1), "an agent's stars are its own");
        let gone = apply(&other, &Pick::ModelStars("claude", Vec::new()).changes()).unwrap();
        let rest = Config::parse(&gone).unwrap();
        assert!(!rest.model_stars.contains_key("claude"), "an agent with none has no key:\n{gone}");
        assert_eq!(rest.stars_of("codex"), ["gpt-5"], "and the other agent's are not touched");
        let none = apply(&gone, &Pick::ModelStars("codex", Vec::new()).changes()).unwrap();
        assert!(Config::parse(&none).unwrap().model_stars.is_empty());
        assert_eq!(lines_of(&none, "[model_stars]"), 0, "the table that is left with nothing goes:\n{none}");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn the_model_for_small_jobs_is_written_for_one_agent_and_taken_out_to_be_as_it_was() {
    for start in [TEMPLATE, "theme = \"dark\"\n"] {
        let set = apply(start, &Pick::SmallJobModel("claude", Some("haiku".to_string())).changes()).unwrap();
        assert_eq!(Config::parse(&set).unwrap().small_job_model_of("claude"), Some("haiku"));
        let other = apply(&set, &Pick::SmallJobModel("codex", Some(" gpt-5-mini ".to_string())).changes()).unwrap();
        let both = Config::parse(&other).unwrap();
        assert_eq!((both.small_job_model_of("claude"), both.small_job_model_of("codex")), (Some("haiku"), Some("gpt-5-mini")));
        let same = apply(&other, &Pick::SmallJobModel("claude", None).changes()).unwrap();
        let rest = Config::parse(&same).unwrap();
        assert_eq!((rest.small_job_model_of("claude"), rest.small_job_model_of("codex")), (None, Some("gpt-5-mini")), "{same}");
        let blank = apply(&same, &Pick::SmallJobModel("codex", Some("   ".to_string())).changes()).unwrap();
        assert!(Config::parse(&blank).unwrap().small_job_model.is_empty(), "a blank word is the same as none:\n{blank}");
        assert_eq!(lines_of(&blank, "[small_job_model]"), 0, "{blank}");
    }
}

#[test]
fn the_template_shows_both_tables_at_their_defaults_and_the_reference_tells_them() {
    assert!(TEMPLATE.lines().any(|line| line == "# [model_stars]"), "the template has the stars' table");
    assert!(TEMPLATE.lines().any(|line| line == "# [small_job_model]"), "and the small jobs'");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [prompts]") < at("# [model_stars]") && at("# [model_stars]") < at("# [small_job_model]") && at("# [small_job_model]") < at("# [plugins]"));
    // Both are tables of the file, so the reference tells them in its part about the tables of their own (not in the top table of keys, whose rows
    // have a line in the new file), each with the line that is written in it.
    let tables = REFERENCE.split("The rest are in tables of their own").nth(1).expect("the part of docs/REFERENCE.md about the tables of their own");
    for (section, line) in [("[model_stars]", "claude = [\"sonnet\", \"haiku\"]"), ("[small_job_model]", "claude = \"haiku\"")] {
        let row = tables.lines().find(|row| row.starts_with(&format!("| `{section}` |"))).unwrap_or_else(|| panic!("docs/REFERENCE.md has no row for `{section}` among the tables"));
        assert!(row.contains(line), "the row shows the line that is written in the table: {row}");
    }
}
