//! The example line of the template for a key that has a default is that default. A person who takes the comment off a line of the new file wants to see what the key does and
//! changes nothing until they edit the value, so the line says what a file with no line gets (`worktree_clean_days` showed `7`, which turns on the clean-up of merged Tasks for
//! whoever only took the comment off).

use super::*;

/// The one example line of the template for a key, with its comment taken off, as it stands in a file. The tables of a project at the end of the template show a number of their own
/// (what one project may say instead), so the lines from the first of them on are not looked at.
fn example(key: &str) -> String {
    let start = format!("{key} = ");
    let general = TEMPLATE.split("# [projects").next().expect("the template has text");
    let lines: Vec<String> = general.lines().filter_map(|line| line.strip_prefix("# ")).filter(|line| line.starts_with(&start)).map(|line| format!("{line}\n")).collect();
    assert_eq!(lines.len(), 1, "the template has one example line for `{key}`");
    lines.concat()
}

#[test]
fn the_example_of_the_days_after_which_a_merged_task_is_cleaned_away_is_the_default_that_cleans_nothing() {
    let default = Config::default().worktree_clean_days;
    assert_eq!(default, 0, "a file with no line cleans nothing by itself");
    assert_eq!(Config::parse(&example("worktree_clean_days")).unwrap().worktree_clean_days, default, "taking the comment off the example changes nothing");
}

#[test]
fn the_example_of_the_days_after_which_an_idle_task_is_cleaned_away_is_the_default_that_cleans_nothing() {
    let default = Config::default().worktree_idle_days;
    assert_eq!(default, 0, "a file with no line cleans nothing by itself");
    assert_eq!(Config::parse(&example("worktree_idle_days")).unwrap().worktree_idle_days, default, "taking the comment off the example changes nothing");
}
