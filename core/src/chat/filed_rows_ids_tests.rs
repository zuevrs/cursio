//! The name of a row (`Rows::id_of`, `Rows::place_of`): it stays with its row while rows are put in before it, taken out before it or moved, while the row grows, and while the rows lie in
//! their file; it is never the name of another row; and where the rows that went cannot be told it finds nothing, which is the answer that does no harm. A message that a person picked
//! while the agent was writing is found again by it, and a message that is gone is not found at all.

use super::filed_rows::{RowId, MIN_ROWS};
use super::{Item, Rows};
use crate::testkit::scratch::Scratch;

fn said(at: usize) -> Item {
    Item::Said(format!("Answer {at}"))
}

fn user(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

fn named(rows: &Rows, at: usize) -> RowId {
    rows.id_of(at).expect("the row has a name")
}

#[test]
fn a_row_keeps_its_name_while_rows_come_in_before_it_and_go_out_before_it() {
    let mut rows = Rows::new((0..5).map(said).collect());
    let third = named(&rows, 2);
    assert_eq!(rows.place_of(third), Some(2));

    rows.insert(0, said(100));
    assert_eq!(rows.place_of(third), Some(3), "a row put in before it moves it by one");
    rows.insert(4, said(101));
    assert_eq!(rows.place_of(third), Some(3), "a row put in after it does not");

    let _ = rows.remove(0);
    assert_eq!(rows.place_of(third), Some(2), "a row taken out before it moves it back");
    rows.push(said(102));
    assert_eq!(rows.place_of(third), Some(2));
    let _ = rows.pop();
    assert_eq!(rows.place_of(third), Some(2));
    assert_eq!(rows[2], said(2), "and the place says the row it names");
}

#[test]
fn a_name_is_the_name_of_one_row_and_never_of_another_after_it_is_gone() {
    let mut rows = Rows::new((0..4).map(said).collect());
    let names: Vec<RowId> = (0..4).map(|at| named(&rows, at)).collect();
    assert_eq!(names.iter().collect::<std::collections::HashSet<_>>().len(), 4, "two rows have two names");
    let gone = names[1];
    let _ = rows.remove(1);
    assert_eq!(rows.place_of(gone), None, "a row that was taken out is not found");
    rows.insert(1, said(50));
    rows.push(said(51));
    assert_eq!(rows.place_of(gone), None, "and a row that comes in its place is not it");
    assert_ne!(named(&rows, 1), gone);
    assert_eq!(rows.place_of(names[0]), Some(0));
    assert_eq!(rows.place_of(names[2]), Some(2));
    assert_eq!(rows.place_of(names[3]), Some(3));
}

#[test]
fn rows_that_change_places_take_their_names_along() {
    let mut rows = Rows::new(vec![user("first", false), said(1), user("queued", true), user("queued too", true)]);
    let (first, queued, queued_too) = (named(&rows, 0), named(&rows, 2), named(&rows, 3));
    rows.swap(2, 3);
    assert_eq!(rows.place_of(queued), Some(3));
    assert_eq!(rows.place_of(queued_too), Some(2));
    assert_eq!(rows.place_of(first), Some(0));
}

#[test]
fn the_answer_that_is_being_written_is_the_same_row_while_it_grows_and_queued_messages_stay_behind_it() {
    let mut rows = Rows::new(vec![user("ask", false), said(0), user("and then?", true)]);
    let (answer, queued) = (named(&rows, 1), named(&rows, 2));
    // What the Thread does while the agent writes: the answer grows in place, what the agent does next goes in before the messages that wait, and that grows in its turn.
    if let Some(Item::Said(text)) = rows.get_mut(1) {
        text.push_str(" and more");
    }
    rows.insert(2, Item::Said("second answer".into()));
    if let Some(Item::Said(text)) = rows.get_mut(2) {
        text.push_str(" and more");
    }
    assert_eq!(rows.place_of(answer), Some(1));
    assert_eq!(rows.place_of(queued), Some(3), "the message that waits moved down by the row that came before it");
    assert_eq!(rows[1], Item::Said("Answer 0 and more".into()));
    assert_eq!(rows[2], Item::Said("second answer and more".into()));
    // A message that is taken back from the queue is gone, and the one that goes in its place at the end is another row.
    let item = rows.remove(3);
    rows.push(item);
    assert_eq!(rows.place_of(answer), Some(1));
    assert_eq!(rows.place_of(queued), None);
}

#[test]
fn a_cut_back_thread_does_not_find_the_rows_that_went() {
    let mut rows = Rows::new((0..6).map(said).collect());
    let names: Vec<RowId> = (0..6).map(|at| named(&rows, at)).collect();
    rows.truncate(3);
    assert_eq!(rows.place_of(names[2]), Some(2));
    for gone in &names[3..] {
        assert_eq!(rows.place_of(*gone), None);
    }
    rows.push(said(7));
    assert_eq!(rows.place_of(names[3]), None, "a row that comes after the cut is not the one that went");
}

#[test]
fn rows_that_stay_when_others_are_let_go_of_keep_their_names() {
    let mut rows = Rows::new(vec![said(0), Item::Note { text: "quiet".into(), bad: false }, said(2), Item::Note { text: "quiet too".into(), bad: false }, said(4)]);
    let names: Vec<RowId> = (0..5).map(|at| named(&rows, at)).collect();
    rows.retain(|item| !matches!(item, Item::Note { bad: false, .. }));
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.place_of(names[0]), Some(0));
    assert_eq!(rows.place_of(names[2]), Some(1));
    assert_eq!(rows.place_of(names[4]), Some(2));
    assert_eq!(rows.place_of(names[1]), None);
    assert_eq!(rows.place_of(names[3]), None);
}

#[test]
fn rows_that_come_by_a_call_that_does_not_say_where_are_named_at_the_end() {
    let mut rows = Rows::new((0..3).map(said).collect());
    let before = named(&rows, 1);
    rows.extend((10..12).map(said));
    assert_eq!(rows.place_of(before), Some(1), "what was there keeps its name");
    let added = named(&rows, 4);
    assert_ne!(added, before);
    assert_eq!(rows.place_of(added), Some(4));
    // A call that says nothing of where it changes the rows, and the next that does.
    rows.extend([said(20)]);
    rows.insert(0, said(21));
    assert_eq!(rows.place_of(before), Some(2));
    assert_eq!(rows.place_of(added), Some(5));
}

#[test]
fn where_rows_went_by_a_call_that_does_not_say_which_no_name_is_trusted() {
    let mut rows = Rows::new((0..6).map(said).collect());
    let names: Vec<RowId> = (0..6).map(|at| named(&rows, at)).collect();
    let _ = rows.drain(..2);
    for name in &names {
        assert_eq!(rows.place_of(*name), None, "none of the old names is taken for a row that is there now");
    }
    // The rows that are there are named anew, and keep those names from then on.
    let first = named(&rows, 0);
    rows.insert(0, said(99));
    assert_eq!(rows.place_of(first), Some(1));
}

#[test]
fn a_whole_list_that_takes_the_place_of_the_rows_has_none_of_the_old_names() {
    let mut rows = Rows::new((0..3).map(said).collect());
    let old = named(&rows, 1);
    rows = Rows::new((0..3).map(said).collect());
    assert_eq!(rows.place_of(old), None, "the rows that replace them are other rows, whatever they say");
    let _ = named(&rows, 1);
    assert_eq!(rows.place_of(old), None);
}

#[test]
fn a_name_of_one_thread_is_found_in_no_other() {
    let one = Rows::new((0..3).map(said).collect());
    let other = Rows::new((0..3).map(said).collect());
    let name = named(&one, 1);
    let _ = named(&other, 1);
    assert_eq!(other.place_of(name), None);
    assert_eq!(one.place_of(name), Some(1));
}

#[test]
fn a_place_that_is_no_row_has_no_name_and_rows_nobody_named_have_no_place() {
    let rows = Rows::new((0..2).map(said).collect());
    assert_eq!(rows.id_of(2), None);
    assert_eq!(Rows::default().id_of(0), None);
    let stranger = named(&Rows::new(vec![said(0)]), 0);
    assert_eq!(rows.place_of(stranger), None);
}

#[test]
fn the_names_stay_with_rows_that_lie_in_their_file_and_asking_does_not_read_them_back() {
    let scratch = Scratch::new("filed-rows-ids");
    let mut rows = Rows::new((0..MIN_ROWS).map(said).collect());
    let (first, middle) = (named(&rows, 0), named(&rows, 250));
    rows.file_away(scratch.path()).expect("the rows are filed");
    assert!(rows.is_filed());
    assert_eq!(rows.place_of(middle), Some(250));
    assert_eq!(rows.id_of(7).map(|name| rows.place_of(name)), Some(Some(7)));
    assert!(rows.is_filed(), "a name is asked of the rows without reading them");
    assert_eq!(rows[250], said(250));
    assert!(!rows.is_filed());
    assert_eq!(rows.place_of(first), Some(0), "the rows that were read back are the same rows under the same names");
    rows.insert(0, said(900));
    assert_eq!(rows.place_of(middle), Some(251));
}

#[test]
fn rows_that_were_changed_while_they_lay_in_their_file_keep_their_names_true() {
    let scratch = Scratch::new("filed-rows-ids-changed");
    let mut rows = Rows::new((0..MIN_ROWS).map(said).collect());
    let late = named(&rows, MIN_ROWS - 1);
    rows.file_away(scratch.path()).expect("the rows are filed");
    rows.push(said(MIN_ROWS));
    assert_eq!(rows.place_of(late), Some(MIN_ROWS - 1));
    assert_eq!(rows.len(), MIN_ROWS + 1);
}
