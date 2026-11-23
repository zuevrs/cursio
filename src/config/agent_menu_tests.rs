//! `[agent_menu]`: which agents the `+` menu lists and in what order. The table is the person's own: read as every table is (a value of the wrong kind is left out with its line and the
//! rest of the file is kept), held to what a list can hold, written by the page of one agent a list at a time (an empty list takes the key out, and the table goes with its last key), and
//! told in the template and the reference. A file that says nothing of it is the menu as it always was.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn ids(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_file_with_no_table_says_nothing_of_the_menu() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.agent_menu.is_empty());
        assert!(!config.agent_menu.is_hidden("claude-code"));
        assert_eq!(config.agent_menu.place_of("claude-code"), usize::MAX, "no place is named: every agent stands where it always stood");
    }
}

#[test]
fn the_table_is_read_by_the_id_of_the_agent_in_the_order_it_is_written() {
    let config = Config::parse("[agent_menu]\norder = [\"codex\", \"claude-code\"]\nhidden = [\"gemini-cli\"]\n").unwrap();
    assert_eq!(config.agent_menu.order, ["codex", "claude-code"]);
    assert_eq!(config.agent_menu.hidden, ["gemini-cli"]);
    assert_eq!((config.agent_menu.place_of("codex"), config.agent_menu.place_of("claude-code")), (0, 1));
    assert!(config.agent_menu.is_hidden("gemini-cli") && !config.agent_menu.is_hidden("codex"));
}

#[test]
fn a_value_of_the_wrong_kind_is_left_out_with_its_line_and_the_rest_is_kept() {
    let text = "theme = \"dark\"\n\n[agent_menu]\norder = \"codex\"\nhidden = [\"gemini-cli\"]\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert!(left_out.iter().any(|left| left.key.contains("agent_menu") && left.line == 4), "{left_out:?}");
    assert!(config.agent_menu.order.is_empty(), "the key that was wrong is left out");
    assert_eq!(config.agent_menu.hidden, ["gemini-cli"], "the key that is good stays");
}

#[test]
fn a_hand_made_file_is_held_to_what_a_list_can_hold() {
    let many: Vec<String> = (0..agent_menu::MOST_AGENTS + 10).map(|n| format!("\"agent-{n}\"")).collect();
    let long = "x".repeat(100);
    let text = format!(
        "[agent_menu]\norder = [{}]\nhidden = [\" codex \", \"codex\", \"\", \"  \", \"two\\nlines\", \"{long}\", \"gemini-cli\"]\n",
        many.join(", ")
    );
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.agent_menu.order.len(), agent_menu::MOST_AGENTS, "the first ones are kept");
    assert_eq!(config.agent_menu.order[0], "agent-0");
    assert_eq!(config.agent_menu.hidden, ["codex", "gemini-cli"], "trimmed, kept once, and what cannot be the id of an agent is left out");
}

#[test]
fn an_agent_put_at_a_place_takes_it_and_the_others_keep_their_order() {
    let here = ids(&["claude-code", "codex", "gemini-cli", "omp"]);
    let none = AgentMenu::default();
    assert_eq!(none.arranged(&here), here, "with no order the list is as the catalogue has it");
    let first = AgentMenu { order: none.moved(&here, "omp", 0), hidden: Vec::new() };
    assert_eq!(first.order, ["omp", "claude-code", "codex", "gemini-cli"], "every agent of the list is named, so that the place is kept");
    assert_eq!(first.arranged(&here), ["omp", "claude-code", "codex", "gemini-cli"]);
    let down = AgentMenu { order: first.moved(&here, "omp", 2), hidden: Vec::new() };
    assert_eq!(down.arranged(&here), ["claude-code", "codex", "omp", "gemini-cli"]);
    assert_eq!(down.moved(&here, "omp", 99), ["claude-code", "codex", "gemini-cli", "omp"], "a place past the end is the last");
    // An agent that is named and is not here now stays named, after the others, and one that came later than the order stands after the ones it names.
    let named = AgentMenu { order: ids(&["omp", "gone", "codex"]), hidden: Vec::new() };
    assert_eq!(named.arranged(&here), ["omp", "codex", "claude-code", "gemini-cli"]);
    assert_eq!(named.moved(&here, "claude-code", 0), ["claude-code", "omp", "codex", "gemini-cli", "gone"]);
}

#[test]
fn an_agent_is_hidden_and_shown_again_without_touching_the_others() {
    let menu = AgentMenu { order: Vec::new(), hidden: ids(&["codex"]) };
    assert_eq!(menu.with_hidden("omp", true), ["codex", "omp"]);
    assert_eq!(menu.with_hidden("codex", true), ["codex"], "hidden twice is hidden once");
    assert_eq!(menu.with_hidden("codex", false), Vec::<String>::new());
    assert_eq!(menu.with_hidden("omp", false), ["codex"], "showing one that is not hidden changes nothing");
}

/// How many lines of a file hold the key (a line of the template that is commented out is not one).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn a_pick_writes_one_key_in_its_table_and_an_empty_list_takes_it_out_and_the_table_with_its_last_key() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let one = apply(start, &Pick::AgentMenuHidden(ids(&["gemini-cli"])).changes()).unwrap();
        assert_eq!(Config::parse(&one).unwrap().agent_menu.hidden, ["gemini-cli"]);
        assert!(one.contains("[agent_menu]"), "{one}");
        let both = apply(&one, &Pick::AgentMenuOrder(ids(&["codex", "claude-code"])).changes()).unwrap();
        let parsed = Config::parse(&both).unwrap();
        assert_eq!((parsed.agent_menu.order.clone(), parsed.agent_menu.hidden.clone()), (ids(&["codex", "claude-code"]), ids(&["gemini-cli"])), "the two keys are each its own:\n{both}");
        let again = apply(&both, &Pick::AgentMenuOrder(ids(&["claude-code", "codex"])).changes()).unwrap();
        assert_eq!(lines_of(&again, "order = "), 1, "the same key is changed in place:\n{again}");
        let no_order = apply(&again, &Pick::AgentMenuOrder(Vec::new()).changes()).unwrap();
        let rest = Config::parse(&no_order).unwrap();
        assert!(rest.agent_menu.order.is_empty() && rest.agent_menu.hidden == ["gemini-cli"], "{no_order}");
        let none = apply(&no_order, &Pick::AgentMenuHidden(Vec::new()).changes()).unwrap();
        assert!(Config::parse(&none).unwrap().agent_menu.is_empty());
        assert_eq!(lines_of(&none, "[agent_menu]"), 0, "the table that is left with nothing goes:\n{none}");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn the_template_shows_the_table_and_the_reference_tells_it() {
    assert!(TEMPLATE.lines().any(|line| line == "# [agent_menu]"), "the template has the table");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [small_job_model]") < at("# [agent_menu]") && at("# [agent_menu]") < at("# [plugins]"));
    // A table of the file, so the reference tells it among the tables of their own, with the line that is written in it.
    let tables = REFERENCE.split("The rest are in tables of their own").nth(1).expect("the part of docs/REFERENCE.md about the tables of their own");
    let row = tables.lines().find(|row| row.starts_with("| `[agent_menu]` |")).expect("docs/REFERENCE.md has no row for `[agent_menu]` among the tables");
    assert!(row.contains("hidden = [\"gemini-cli\"]") && row.contains("`order`") && row.contains("Not set is how it was"), "{row}");
}
