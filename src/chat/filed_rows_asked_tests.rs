//! What the window's saves ask of a Thread's rows is asked while the rows are still in memory, just before they go to their file (`Rows::look_asking`), so that a save after the filing
//! answers from what was kept and reads nothing back. Every file is in the folder that the window's look writes to, and goes with its rows.

use super::filed_rows::{MIN_ROWS, QUIET_LOOKS};
use super::{Item, Rows};

fn said(count: usize) -> Vec<Item> {
    (0..count).map(|at| Item::Said(format!("Answer {at}\n"))).collect()
}

/// A question that is answered from the rows themselves, so that it reads them back where they lie in a file.
fn counted(items: &[Item]) -> usize {
    items.len()
}

#[test]
fn the_rows_are_asked_when_they_are_due_and_before_they_are_written_and_a_save_after_it_reads_nothing_back() {
    let mut rows = Rows::new(said(MIN_ROWS));
    for look in 1..QUIET_LOOKS {
        assert!(!rows.look_asking(false, true, |_| panic!("asked at look {look}, before the rows were due")));
    }
    let mut asked = Vec::new();
    assert!(rows.look_asking(false, true, |held| {
        assert!(!held.is_filed(), "asked while the rows are still in memory");
        asked.push(held.memo("count", counted));
    }));
    assert_eq!(asked, [MIN_ROWS]);
    assert!(rows.is_filed());
    // A save of the window's state now: the answer was kept, and the rows stay in their file.
    assert_eq!(rows.memo("count", |_| -> usize { panic!("read back for a question that was answered before the filing") }), MIN_ROWS);
    assert!(rows.is_filed(), "nothing was read back");
}

#[test]
fn a_look_that_files_nothing_asks_nothing() {
    let asks = |_: &Rows| panic!("asked for a look that filed nothing");
    let mut short = Rows::new(said(MIN_ROWS - 1));
    for _ in 0..=QUIET_LOOKS {
        assert!(!short.look_asking(true, true, asks), "too few rows for a file");
    }
    let mut due = Rows::new(said(MIN_ROWS));
    for _ in 0..=QUIET_LOOKS {
        assert!(!due.look_asking(false, false, asks), "a look that may not write");
    }
    assert!(!due.is_filed());
}

#[test]
fn a_system_short_of_memory_asks_them_too_and_a_change_of_the_rows_makes_the_answer_be_asked_again() {
    let mut rows = Rows::new(said(MIN_ROWS));
    assert!(rows.look_asking(true, true, |held| {
        held.memo("count", counted);
    }));
    assert!(rows.is_filed());
    // A change reads the rows back and lets go of what was kept: the next answer is of the rows as they are.
    rows.push(Item::Said("one more".into()));
    assert_eq!(rows.memo("count", counted), MIN_ROWS + 1);
    assert!(rows.look_asking(true, true, |held| {
        held.memo("count", counted);
    }));
    assert!(rows.is_filed());
    assert_eq!(rows.memo("count", |_| -> usize { panic!("read back after the second filing") }), MIN_ROWS + 1);
    assert!(rows.is_filed());
}
