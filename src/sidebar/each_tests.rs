//! The lines of what each busy pane of a tab is doing, as the model of the list tells them (`build117`, t2): a row has none unless the window
//! gave it some, lists them from the second busy pane on, keeps their order, and a row with lines is listed by the eye as any row that goes on.

use super::idle_tests::row;
use super::*;

fn line(pane: u32, title: &str, words: &str, status: Option<crate::mark::Status>) -> Each {
    Each { pane, title: title.to_string(), words: words.to_string(), status, focused: false }
}

fn with(lines: Vec<Each>) -> Row {
    Row { agents: lines.len(), each: lines, ..row(1, None, Idle::Nothing) }
}

#[test]
fn a_row_has_no_lines_unless_the_window_gave_it_some() {
    let plain = row(1, None, Idle::Nothing);
    assert!(plain.each.is_empty() && each_of(&plain).is_empty());
}

#[test]
fn the_lines_are_listed_from_the_second_busy_pane_on_and_one_pane_is_the_row_as_it_always_was() {
    assert_eq!(EACH_LEAST, 2);
    let panes = [line(4, "Claude Code", "Working", Some(crate::mark::Status::Working)), line(5, "Codex", "Needs you", Some(crate::mark::Status::Needs))];
    for count in 0..=panes.len() {
        let row = with(panes[..count].to_vec());
        let lines = each_of(&row);
        assert_eq!(lines.len(), if count >= EACH_LEAST { count } else { 0 }, "{count} busy panes");
    }
    let many = with((0..30).map(|pane| line(pane, "Claude Code", "Working", None)).collect());
    assert_eq!(each_of(&many).len(), 30, "thirty panes are thirty lines: the list scrolls, nothing is left out");
}

#[test]
fn the_lines_keep_the_order_they_were_given_and_say_which_pane_each_is() {
    let row = with(vec![line(9, "cargo", "Running", None), line(3, "Claude Code", "Done", None), line(7, "Shell", "Needs you", None)]);
    assert_eq!(each_of(&row).iter().map(|each| each.pane).collect::<Vec<_>>(), [9, 3, 7]);
    assert_eq!(each_of(&row).iter().map(|each| each.title.as_str()).collect::<Vec<_>>(), ["cargo", "Claude Code", "Shell"]);
}

#[test]
fn a_row_with_lines_is_listed_by_the_eye_like_any_row_that_goes_on_and_a_row_without_is_left_out_as_before() {
    let busy = with(vec![line(1, "Claude Code", "Working", None), line(2, "Codex", "Idle", None)]);
    assert!(is_active(&busy) && is_listed(&busy, true));
    let rows = [row(0, None, Idle::Nothing), busy, row(2, None, Idle::Nothing)];
    let list = sections(&rows, true, &[]);
    assert_eq!(top_to_bottom(&rows, &list), [1]);
}

#[test]
fn the_lines_of_a_program_say_its_name_and_a_word_for_how_it_stands() {
    let running = Idle::Running("cargo".to_string());
    assert_eq!((running.name(), running.state_word()), (Some("cargo"), Some("Running")));
    let ended = Idle::Ended("make".to_string());
    assert_eq!((ended.name(), ended.state_word()), (Some("make"), Some("Ended")));
    assert_eq!((Idle::Nothing.name(), Idle::Nothing.state_word()), (None, None));
}
