//! The help of `cursio hooks` names every agent whose hooks it installs. It named seven and left dsh out, while `cursio hooks install dsh` was understood and
//! `cursio hooks install` went through dsh with the others; the line of `cursio --help` and the row of `docs/REFERENCE.md` are mended, and these tests say that
//! they follow the cards (`spec.hooks`) from now on, so an agent that gets hooks is named in the help or the test fails.

use crate::{help, vendors};
use std::collections::BTreeSet;

/// The cards that have hooks to install: the agents that `cursio hooks install` goes through.
fn agents_with_hooks() -> Vec<&'static vendors::VendorSpec> {
    vendors::all().iter().map(|vendor| vendor.spec()).filter(|spec| spec.hooks.is_some()).collect()
}

/// The entry of `cursio hooks [install|...]` in the help: its first line and the lines indented under it, up to the next entry.
fn hooks_entry() -> String {
    let all = help();
    let mut lines = all.lines().skip_while(|line| !line.trim_start().starts_with("cursio hooks [install|uninstall|status|look]"));
    let mut entry = vec![lines.next().expect("the help has the entry of `cursio hooks`").to_string()];
    entry.extend(lines.take_while(|line| !line.trim_start().starts_with("cursio ")).map(str::to_string));
    entry.join("\n")
}

#[test]
fn the_help_of_the_hooks_lists_the_key_of_every_agent_that_has_hooks_and_no_other() {
    let entry = hooks_entry();
    let first = entry.lines().next().unwrap();
    let inside = first.rsplit_once('[').and_then(|(_, rest)| rest.strip_suffix(']')).unwrap_or_else(|| panic!("no list of agents at the end of `{first}`"));
    let listed: BTreeSet<&str> = inside.split('|').collect();
    let cards: BTreeSet<&str> = agents_with_hooks().iter().map(|spec| spec.key).collect();
    assert_eq!(listed, cards, "the agents that `cursio hooks` lists in the help are not the cards that have hooks");
    assert!(listed.contains("dsh"), "dsh is an agent whose hooks `cursio hooks install` puts in: it is named in the help");
}

#[test]
fn the_sentence_of_the_hooks_in_the_help_names_every_agent_that_has_hooks_by_its_own_name() {
    let said: String = hooks_entry().split_whitespace().collect::<Vec<_>>().join(" ");
    for spec in agents_with_hooks() {
        assert!(said.contains(spec.display_name), "the help of `cursio hooks` does not name {}: {said}", spec.display_name);
    }
    // Mended to the new fact: Devin got hooks (`vendors::devin`), so it is the last of the agents, in the order of the registry after those that stood in the list before it.
    // Mended to the new fact (the hooks of Hermes Agent, 2026-11-22, `hermes_hooks_tests`): Hermes Agent got hooks after it, so it is the last and the sentence says `Devin or Hermes Agent`.
    assert!(said.contains("pi, OpenCode, dsh, Devin or Hermes Agent say it by themselves"), "the sentence ends with the agents as the REFERENCE says them: {said}");
}

#[test]
fn the_row_of_the_hooks_in_the_reference_says_the_same_agents_as_the_help() {
    let reference = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/REFERENCE.md")).expect("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `cursio hooks` |")).expect("the Reference has a row for `cursio hooks`");
    for spec in agents_with_hooks() {
        assert!(row.contains(spec.display_name), "the row of `cursio hooks` in docs/REFERENCE.md does not name {}: {row}", spec.display_name);
    }
}
