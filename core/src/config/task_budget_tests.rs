//! The key `task_budget`: what a Task may cost, in dollars, before its agent is stopped (b1721). Left out, or `0`, it is no budget, and a default is never written out.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn no_budget_is_set_unless_the_file_says_a_number() {
    assert_eq!(Config::default().task_budget, None, "a default is not written out");
    assert_eq!(Config::default().task_budget(), None);
    assert_eq!(Config::parse("").unwrap().task_budget(), None);
    assert_eq!(Config::parse("task_budget = 25").unwrap().task_budget(), Some(25));
}

#[test]
fn zero_is_no_budget_and_what_is_not_a_whole_number_is_refused() {
    assert_eq!(Config::parse("task_budget = 0").unwrap().task_budget(), None);
    assert!(Config::parse("task_budget = -1").is_err());
    assert!(Config::parse("task_budget = 2.5").is_err());
    assert!(Config::parse("task_budget = true").is_err());
    assert!(Config::parse("task_budget = \"10\"").is_err());
}

#[test]
fn the_template_says_the_key_at_no_budget_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# task_budget")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().task_budget, Some(0));
    assert_eq!(Config::parse(TEMPLATE).unwrap().task_budget(), None, "the template's line is a comment: no Task has a budget until it is changed");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("task_budget")));
}

#[test]
fn the_template_says_what_is_counted_and_what_happens_when_the_budget_is_spent() {
    let said: String = TEMPLATE.lines().skip_while(|line| !line.contains("What a Task may cost")).take(4).collect::<Vec<_>>().join("\n");
    for word in ["dollars", "say what their turns cost", "stopped", "Add", "no budget"] {
        assert!(said.contains(word), "{word}: {said}");
    }
}

#[test]
fn the_stepper_of_settings_writes_the_number_and_takes_the_key_out_for_off() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let ten = apply(start, &Pick::TaskBudget(Some(10)).changes()).unwrap();
        assert_eq!(Config::parse(&ten).unwrap().task_budget(), Some(10), "{ten}");
        assert_eq!(ten.lines().filter(|line| line.starts_with("task_budget = ")).count(), 1, "{ten}");
        let twenty = apply(&ten, &Pick::TaskBudget(Some(20)).changes()).unwrap();
        assert_eq!(Config::parse(&twenty).unwrap().task_budget(), Some(20), "{twenty}");
        assert_eq!(twenty.lines().filter(|line| line.starts_with("task_budget = ")).count(), 1, "one line, changed, not added: {twenty}");
        let off = apply(&twenty, &Pick::TaskBudget(None).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().task_budget(), None, "{off}");
        assert!(!off.lines().any(|line| line.starts_with("task_budget")), "off takes the key out and leaves the default unwritten: {off}");
    }
}
