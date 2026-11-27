//! The key `fence_agents` (b1702): OpenCode, omp and Pi, which have no fence of their own, start inside one on a Mac. Off unless the file says on; a key at the top of
//! the file (beside `agents_may_focus`, not in a table); what the switch of the Agents page writes; told in the template and in `docs/REFERENCE.md`.

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_agents_are_fenced_only_where_the_file_says_so_and_the_value_is_a_yes_or_a_no() {
    assert!(!Config::default().fence_agents);
    assert!(!Config::parse("").unwrap().fence_agents, "a file that says nothing leaves it off");
    assert!(Config::parse("fence_agents = true").unwrap().fence_agents);
    assert!(!Config::parse("fence_agents = false").unwrap().fence_agents);
    for wrong in ["\"yes\"", "1", "\"true\"", "[]"] {
        assert!(Config::parse(&format!("fence_agents = {wrong}")).is_err(), "{wrong} is not a yes or a no");
    }
}

#[test]
fn the_key_sits_beside_the_persons_own_agents_which_stay_what_they_were() {
    let both = Config::parse("fence_agents = true\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n").unwrap();
    assert!(both.fence_agents);
    assert_eq!(both.agents.len(), 1);
}

#[test]
fn the_switch_of_the_page_writes_the_key_at_the_top_and_turning_it_off_changes_the_same_line() {
    assert_eq!(Pick::FenceAgents(true).changes(), [Change::Set { table: "", key: "fence_agents", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::FenceAgents(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.fence_agents, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("fence_agents = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &Pick::FenceAgents(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().fence_agents, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("fence_agents")).count(), 1, "one key, changed and not added again:\n{off}");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_before_the_first_table_and_it_parses() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# fence_agents")).collect();
    assert_eq!(lines, ["# fence_agents = false"], "the key stands once, at its default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    assert!(TEMPLATE.lines().position(|line| line.starts_with("# fence_agents")).unwrap() < first_table, "a key at the top of the file, not one of a table");
    let line = format!("{}\n", &lines[0][2..]);
    assert!(!Config::parse(&line).unwrap().fence_agents, "the line says what is already so");
    // What the lines above it say is what the code does: who is fenced, what stays open, and what can fail.
    let at = TEMPLATE.lines().position(|line| line.starts_with("# fence_agents")).unwrap();
    let about: String = TEMPLATE.lines().skip(at.saturating_sub(6)).take(6).collect::<Vec<_>>().join(" ");
    for word in ["OpenCode, omp and Pi", "network", "~/.ssh", "push over ssh", "not a Mac"] {
        assert!(about.contains(word), "the template does not say `{word}`: {about}");
    }
}

#[test]
fn the_reference_says_who_is_fenced_what_is_let_through_and_what_its_default_is() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `fence_agents` |")).expect("REFERENCE.md has a row for fence_agents");
    assert!(row.contains("| `false` |"), "the default: {row}");
    for word in ["OpenCode, omp and Pi", "network", "~/.ssh", "ssh"] {
        assert!(row.contains(word), "the row of fence_agents does not say {word}: {row}");
    }
}
