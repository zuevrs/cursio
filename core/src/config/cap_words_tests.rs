//! The words of the cap on a Manager's helpers in the template of `config.toml` (`fix94`, t3, backlog b282). Since fix92 the cap counts the helpers AT WORK
//! (an agent that is starting, working or waiting for the person) and holds the panes that a Manager keeps open to a second, larger ceiling, four times
//! `max_children` and never more than 64; the template still said "limits how many live child panes one parent pane may have at once". The KEY stays,
//! `max_children`; the words of the comment over it are the owner's: Manager, helper, Settings (never child, never orchestration).
//!
//! The older builds' templates in `fixtures/config_*.toml` keep only the example lines, with the comments left out, so they pin the keys and not these words.

use super::*;

/// The comment that stands over the table `[orchestration]` in the template: the run of `#` lines above the table's own line.
fn about_the_cap() -> String {
    let lines: Vec<&str> = TEMPLATE.lines().collect();
    let table = lines.iter().position(|line| *line == "# [orchestration]").expect("the template has the table");
    let mut start = table;
    while start > 0 && lines[start - 1].starts_with('#') {
        start -= 1;
    }
    assert!(start < table, "the table has a comment over it");
    lines[start..table].join("\n")
}

#[test]
fn the_template_says_that_the_cap_counts_the_helpers_at_work_and_holds_the_ones_kept_open_to_a_second_ceiling() {
    let said = about_the_cap();
    // Mended to the new fact (the word for an agent that a Manager starts is `workers`).
    assert!(said.contains("workers") && said.contains("at work"), "the cap counts the workers at work: {said}");
    assert!(said.contains("four times") && said.contains("64"), "the second ceiling is said, with its most: {said}");
    assert!(said.contains("done") || said.contains("finished"), "and that a helper that is done is not counted: {said}");
}

#[test]
fn the_template_does_not_call_a_helper_a_child_or_the_cap_orchestration() {
    // The key `max_children` is named in it, and stays: only the words around the key are looked at.
    let said = about_the_cap().to_lowercase().replace("max_children", "");
    for old in ["child", "orchestration", "subagent", "grandchild", "parent pane"] {
        assert!(!said.contains(old), "the comment over `[orchestration]` still says `{old}`: {said}");
    }
}
