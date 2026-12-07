//! The `+2` that the second line of a tab ends with for the other panes going on in it (`Row::others`, `others_words`, `is_going`): which panes count, and when the line says nothing of them. The
//! picture of the figure is no test's: only what is counted and when it is said.

use super::idle_tests::row as plain;
use super::*;

fn row(others: usize, lines: usize) -> Row {
    let each = (0..lines)
        .map(|pane| Each { pane: pane as u32, title: "claude".to_string(), words: "Working".to_string(), status: None, focused: false })
        .collect();
    Row { others, each, ..plain(1, None, Idle::Nothing) }
}

#[test]
fn only_a_pane_at_work_or_asking_for_the_person_is_going_on() {
    let going: Vec<Look> = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle].into_iter().filter(|look| is_going(*look)).collect();
    assert_eq!(going, [Look::Working, Look::Waiting], "a finished pane, a failed one and one that has said nothing are not going on");
}

#[test]
fn the_second_line_says_how_many_others_are_going_on_and_nothing_for_none() {
    assert_eq!(others_words(&row(0, 0)), None, "no other pane, no figure");
    assert_eq!(others_words(&row(1, 0)).as_deref(), Some("+1"));
    assert_eq!(others_words(&row(12, 0)).as_deref(), Some("+12"));
}

#[test]
fn the_figure_is_not_said_where_the_list_gives_each_busy_pane_a_line_of_its_own() {
    assert_eq!(others_words(&row(2, EACH_LEAST)), None, "the lines say the panes one by one");
    assert_eq!(others_words(&row(2, EACH_LEAST - 1)).as_deref(), Some("+2"), "a single line is no group: `each_of` takes it away and the figure says what it says");
}
