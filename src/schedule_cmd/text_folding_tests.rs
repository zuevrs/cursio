//! The tables that `cursio schedule` prints: the name of a schedule is in a column of cells, counted as a terminal gives them (a han takes two,
//! a mark that goes on its letter none, a family of emoji what `unicode-width` says), and not in `char`s. A name that is Russian is one cell for
//! each letter, so for the owner nothing moves; a name in Chinese or with an emoji did not line up.
use super::*;
use crate::runs::Seat;
use crate::testkit::text_folding_pairs::{self as pairs, COLUMN_NAMES};

fn run_of(name: &str) -> Run {
    Run {
        id: 12,
        schedule: name.into(),
        started: 1_760_000_000,
        finished: Some(1_760_000_042),
        status: Status::Failed,
        why: "schedule".into(),
        seats: vec![Seat { pane: 1 << 20, name: "x/run".into(), machine: None, watch: true }],
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

#[test]
fn a_table_has_each_column_at_one_cell_in_every_row_whatever_room_a_name_takes() {
    let rows: Vec<Vec<String>> = COLUMN_NAMES.iter().map(|name| vec![name.to_string(), "@ here".to_string()]).collect();
    let text = table(&rows);
    let at: Vec<usize> = text.lines().map(|line| pairs::cell_of(line, "@")).collect();
    assert!(at.windows(2).all(|two| two[0] == two[1]), "the second column starts at one cell in every row: {at:?}\n{text}");
}

#[test]
fn a_line_of_the_history_has_the_status_at_one_cell_whatever_room_the_name_of_the_schedule_takes() {
    let at: Vec<usize> = COLUMN_NAMES.iter().map(|name| pairs::cell_of(&history_line(&run_of(name), 1_760_000_100), "failed")).collect();
    assert!(at.windows(2).all(|two| two[0] == two[1]), "the status starts at one cell in every line: {at:?}");
}
