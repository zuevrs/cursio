//! `model_hidden`: the models that a Thread's list of models leaves out, for each agent by the key of its card. Read as every table is (a value of the wrong kind is left out
//! with its line and the rest of the file is kept), held to what a list can hold as the stars are, and written by the window one agent at a time: an agent with nothing left out has no
//! key, and a table that is left with nothing goes with its last key. A file that has no such table is every list as it was.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_file_with_no_table_leaves_no_model_out_of_any_list() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.model_hidden.is_empty());
        assert!(config.hidden_of("claude").is_empty());
    }
}

#[test]
fn the_table_is_read_by_the_key_of_the_agent_and_is_not_the_stars() {
    let config = Config::parse("[model_stars]\nclaude = [\"sonnet\"]\n\n[model_hidden]\nclaude = [\"haiku\", \"opus\"]\nomp = [\"anthropic/claude-sonnet-4\"]\n").unwrap();
    assert_eq!(config.hidden_of("claude"), ["haiku", "opus"], "in the order the file says them");
    assert_eq!(config.hidden_of("omp"), ["anthropic/claude-sonnet-4"]);
    assert!(config.hidden_of("codex").is_empty(), "an agent that is not in the table leaves none out");
    assert_eq!(config.stars_of("claude"), ["sonnet"], "what is starred is its own table");
}

#[test]
fn a_value_of_the_wrong_kind_is_left_out_with_its_line_and_the_rest_is_kept() {
    let text = "theme = \"dark\"\n\n[model_hidden]\nclaude = \"haiku\"\ncodex = [\"gpt-5\"]\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("model_hidden") && left.line == 4), "{left_out:?}");
    assert_eq!(config.hidden_of("codex"), ["gpt-5"], "the key that is good stays");
    assert!(config.hidden_of("claude").is_empty());
}

#[test]
fn a_hand_made_file_is_held_to_what_a_list_can_hold() {
    let many: Vec<String> = (0..MOST_STARS + 10).map(|n| format!("\"model-{n}\"")).collect();
    let long = "x".repeat(300);
    let text = format!("[model_hidden]\nclaude = [{}]\ncodex = [\" gpt-5 \", \"gpt-5\", \"\", \"two\\nlines\", \"{long}\"]\nomp = [\"\", \"  \"]\n", many.join(", "));
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.hidden_of("claude").len(), MOST_STARS, "the first ones are kept");
    assert_eq!(config.hidden_of("claude")[0], "model-0");
    assert_eq!(config.hidden_of("codex"), ["gpt-5"], "trimmed, kept once, and what cannot be a model's value is left out");
    assert!(!config.model_hidden.contains_key("omp"), "an agent with none left has no key");
}

/// How many lines of a file hold the key (a line of the template that is commented out is not one).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn a_pick_writes_one_key_in_its_table_and_the_last_one_taken_out_takes_the_table_with_it() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let one = apply(start, &Pick::ModelHidden("claude", strings(&["haiku"])).changes()).unwrap();
        assert_eq!(Config::parse(&one).unwrap().hidden_of("claude"), ["haiku"]);
        assert!(one.contains("[model_hidden]"), "{one}");
        let two = apply(&one, &Pick::ModelHidden("claude", strings(&["haiku", "opus"])).changes()).unwrap();
        assert_eq!(Config::parse(&two).unwrap().hidden_of("claude"), ["haiku", "opus"]);
        assert_eq!(lines_of(&two, "claude = [\"haiku\""), 1, "the same key is changed in place:\n{two}");
        let other = apply(&two, &Pick::ModelHidden("codex", strings(&["gpt-5"])).changes()).unwrap();
        let both = Config::parse(&other).unwrap();
        assert_eq!((both.hidden_of("claude").len(), both.hidden_of("codex").len()), (2, 1), "an agent's list is its own");
        let gone = apply(&other, &Pick::ModelHidden("claude", Vec::new()).changes()).unwrap();
        let rest = Config::parse(&gone).unwrap();
        assert!(!rest.model_hidden.contains_key("claude"), "an agent with none left out has no key:\n{gone}");
        assert_eq!(rest.hidden_of("codex"), ["gpt-5"], "and the other agent's is not touched");
        let none = apply(&gone, &Pick::ModelHidden("codex", Vec::new()).changes()).unwrap();
        assert!(Config::parse(&none).unwrap().model_hidden.is_empty());
        assert_eq!(lines_of(&none, "[model_hidden]"), 0, "the table that is left with nothing goes:\n{none}");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn the_template_shows_the_table_at_its_default_and_the_reference_tells_it() {
    assert!(TEMPLATE.lines().any(|line| line == "# [model_hidden]"), "the template has the table");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [model_stars]") < at("# [model_hidden]") && at("# [model_hidden]") < at("# [small_job_model]"), "it stands with its siblings, the stars and the model for small jobs");
    // A table of the file: the reference tells it in its part about the tables of their own, with the line that is written in it.
    let tables = REFERENCE.split("The rest are in tables of their own").nth(1).expect("the part of docs/REFERENCE.md about the tables of their own");
    let row = tables.lines().find(|row| row.starts_with("| `[model_hidden]` |")).expect("docs/REFERENCE.md has a row for `[model_hidden]` among the tables");
    assert!(row.contains("claude = [\"haiku\"]"), "the row shows the line that is written in the table: {row}");
    assert!(row.contains("Not set is how it was") && row.contains("model in use"), "and says what not set is and that the model in use stays: {row}");
}
