//! Where the rows were changed (`Rows::mark`, `Rows::first_changed_since`): the readers that keep what they made of a long Thread (the find's verdicts, the summary of what was said, the
//! count of what the turns changed) keep what they made of the rows before the first change, and make again only from there. A change that nobody placed says that every row may have
//! changed, so that a reader never keeps what such a change broke. What is counted is rows, never time.

use super::filed_rows::{Mark as RowsMark, EDITS_KEPT, MIN_ROWS};
use super::{Item, Rows};
use crate::testkit::scratch::Scratch;

fn said(at: usize) -> Item {
    Item::Said(format!("Answer {at}"))
}

fn long() -> Rows {
    Rows::new((0..200).map(said).collect())
}

#[test]
fn rows_that_nothing_changed_since_the_mark_have_no_first_change() {
    let rows = long();
    let mark = rows.mark();
    assert_eq!(rows.first_changed_since(mark), usize::MAX);
    // A read is no change.
    let _ = rows.iter().count();
    let _ = &rows[3];
    assert_eq!(rows.first_changed_since(mark), usize::MAX);
}

#[test]
fn each_call_that_says_where_it_changes_the_rows_names_that_place() {
    let mut rows = long();
    let mark = rows.mark();
    rows.push(said(200));
    assert_eq!(rows.first_changed_since(mark), 200, "a row that comes at the end is the first that is changed");

    let mark = rows.mark();
    if let Some(Item::Said(text)) = rows.last_mut() {
        text.push_str(" and more");
    }
    assert_eq!(rows.first_changed_since(mark), 200, "the words of the last row that grow");

    let mark = rows.mark();
    rows.insert(150, said(1_000));
    assert_eq!(rows.first_changed_since(mark), 150, "a row put in before the end moves the ones after it");

    let mark = rows.mark();
    if let Some(Item::Said(text)) = rows.get_mut(40) {
        text.push('!');
    }
    assert_eq!(rows.first_changed_since(mark), 40);

    let mark = rows.mark();
    rows[30] = said(3_000);
    assert_eq!(rows.first_changed_since(mark), 30, "a row that is put in the place of another");

    let mark = rows.mark();
    let _ = rows.remove(70);
    assert_eq!(rows.first_changed_since(mark), 70);

    let mark = rows.mark();
    rows.swap(90, 60);
    assert_eq!(rows.first_changed_since(mark), 60, "the first of the two rows");

    let mark = rows.mark();
    let _ = rows.pop();
    assert_eq!(rows.first_changed_since(mark), rows.len(), "the row that was the last is gone");

    let mark = rows.mark();
    rows.truncate(120);
    assert_eq!(rows.first_changed_since(mark), 120);
    assert_eq!(rows.len(), 120);
}

#[test]
fn what_changes_the_rows_without_saying_where_says_that_every_row_may_have_changed() {
    let mut rows = long();
    let mark = rows.mark();
    rows.retain(|item| matches!(item, Item::Said(text) if text != "Answer 5"));
    assert_eq!(rows.first_changed_since(mark), 0, "retain");

    let mark = rows.mark();
    for item in rows.iter_mut().skip(100) {
        if let Item::Said(text) = item {
            text.push('.');
        }
    }
    assert_eq!(rows.first_changed_since(mark), 0, "an iterator that hands out every row");

    let mark = rows.mark();
    rows.extend([said(1), said(2)]);
    assert_eq!(rows.first_changed_since(mark), 0, "extend");

    let mark = rows.mark();
    rows.clear();
    assert_eq!(rows.first_changed_since(mark), 0, "clear");
}

#[test]
fn the_first_change_of_many_is_the_lowest_and_the_latest_ones_alone_are_remembered() {
    let mut rows = long();
    let mark = rows.mark();
    rows.push(said(200));
    rows.push(said(201));
    if let Some(Item::Said(text)) = rows.get_mut(7) {
        text.push('x');
    }
    rows.push(said(202));
    assert_eq!(rows.first_changed_since(mark), 7, "the change at 7 comes between two that are later");

    // A reader that comes back after the most that is remembered is still told the place.
    let mark = rows.mark();
    for at in 0..EDITS_KEPT {
        rows.push(said(300 + at));
    }
    assert_eq!(rows.first_changed_since(mark), 203);
    // One change more than is remembered: any row may have changed.
    let mark = rows.mark();
    for at in 0..=EDITS_KEPT {
        rows.push(said(400 + at));
    }
    assert_eq!(rows.first_changed_since(mark), 0, "more changes than the rows remember");
}

#[test]
fn the_mark_of_other_rows_is_no_mark_of_these() {
    let mut one = long();
    let other = long();
    let mark = other.mark();
    assert_eq!(one.first_changed_since(mark), 0, "rows that were not the ones that were marked");
    // The same goes for rows that were taken out and put back as new ones.
    let mark = one.mark();
    one = long();
    assert_eq!(one.first_changed_since(mark), 0);
    let marks: Vec<RowsMark> = (0..3).map(|_| long().mark()).collect();
    assert!(marks.windows(2).all(|pair| pair[0] != pair[1]), "each rows has a number of its own");
}

#[test]
fn a_mark_and_a_question_about_it_do_not_read_rows_that_lie_in_a_file() {
    let scratch = Scratch::new("filed-rows-marks");
    let mut rows = Rows::new((0..MIN_ROWS + 10).map(said).collect());
    let mark = rows.mark();
    rows.file_away(scratch.path()).expect("the rows are filed");
    assert!(rows.is_filed());
    assert_eq!(rows.first_changed_since(mark), usize::MAX);
    assert!(rows.is_filed(), "a question about the marks is no read of the rows");
    let again = rows.mark();
    rows.push(said(9_999));
    assert!(!rows.is_filed(), "a change brings the rows back");
    assert_eq!(rows.first_changed_since(again), MIN_ROWS + 10);
    assert_eq!(rows.first_changed_since(mark), MIN_ROWS + 10, "what was marked before the rows were filed is still known");
}
