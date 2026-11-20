//! A pane that an answer lists twice: the rail keys an agent by the number of its pane, and an ask is told once for each pane, so the second row of a number is no second
//! agent. The first of them stands, as it does wherever the rows are looked through for a pane.

use super::*;

const TWICE: &str = "[\n  {\"pane\": 4, \"program\": \"claude\", \"state\": \"waiting\", \"message\": \"Run the tests?\"},\n  {\"pane\": 4, \"program\": \"claude\", \"state\": \"waiting\", \"message\": \"Delete the folder?\"},\n  {\"pane\": 5, \"program\": \"claude\", \"state\": \"working\"}\n]\n";

#[test]
fn a_pane_that_the_answer_lists_twice_is_one_row_the_first_of_them() {
    let rows = parse(TWICE).unwrap();
    assert_eq!(rows.iter().map(|row| row.pane).collect::<Vec<_>>(), vec![4, 5]);
    assert_eq!(rows[0].message.as_deref(), Some("Run the tests?"));
}

#[test]
fn a_pane_that_the_answer_lists_twice_is_told_once_and_not_at_every_answer() {
    let now = Instant::now();
    let mut watch = Watch::new("devbox", now);
    let first = watch.answered(parse(TWICE), now);
    let again = watch.answered(parse(TWICE), now);
    assert_eq!(first.iter().map(|ask| ask.pane).collect::<Vec<_>>(), vec![4], "{first:?}");
    assert!(again.is_empty(), "the same answer, asked again, is told again: {again:?}");
}

#[test]
fn the_rail_has_one_agent_for_a_pane_that_is_listed_twice() {
    let now = Instant::now();
    let mut watch = Watch::new("devbox", now);
    let _ = watch.answered(parse(TWICE), now);
    let keys: Vec<_> = watch.agents(now).into_iter().map(|agent| agent.key).collect();
    assert_eq!(keys, vec![(Some("devbox".to_string()), 4), (Some("devbox".to_string()), 5)]);
}
