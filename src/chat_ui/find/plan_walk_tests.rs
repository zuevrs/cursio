//! The walk of the find through the steps of the plan's card over the field (b3571, b3655): after the last row of the Thread that says the words come the steps of the card that say them, and from the
//! last step the walk goes round to the first row; backwards it is the same road the other way. The card says which of its steps are lit as it is drawn (`Find::plan_lights`); with none lit the walk is
//! the Thread's alone, as it was.
use super::*;

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

/// The three rows that the walks below are over.
fn rows() -> Vec<Item> {
    vec![said("a needle"), said("nothing here"), said("one more needle")]
}

/// A find that is open over `rows`, asking for `needle` (the first and the last row say it), with the steps `lit` of the plan's card lit.
fn walking(lit: &[usize]) -> (Find, Vec<Item>) {
    let items = rows();
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    find.plan_lights(lit.to_vec());
    (find, items)
}

/// Where the walk stands: the row of the Thread that is looked at, or the step of the card.
fn at(find: &Find) -> (Option<usize>, Option<usize>) {
    (find.item(), find.on_plan())
}

#[test]
fn the_walk_goes_on_past_the_last_row_into_the_steps_of_the_card_and_round_to_the_first_row() {
    let (mut find, _) = walking(&[1, 3]);
    assert_eq!(at(&find), (Some(0), None), "it begins at the first row");
    let mut seen = Vec::new();
    for _ in 0..5 {
        assert!(find.step(true));
        seen.push(at(&find));
    }
    assert_eq!(seen, [(Some(2), None), (None, Some(1)), (None, Some(3)), (Some(0), None), (Some(2), None)], "the rows, then the steps, then the first row again: {seen:?}");
}

#[test]
fn backwards_it_is_the_same_road_the_other_way() {
    let (mut find, _) = walking(&[1, 3]);
    let mut seen = Vec::new();
    for _ in 0..4 {
        assert!(find.step(false));
        seen.push(at(&find));
    }
    assert_eq!(seen, [(None, Some(3)), (None, Some(1)), (Some(2), None), (Some(0), None)], "from the first row back to the last step, and on through the steps to the rows: {seen:?}");
}

#[test]
fn with_no_step_lit_the_walk_is_the_threads_alone_as_it_was() {
    let (mut find, _) = walking(&[]);
    find.step(true);
    assert_eq!(at(&find), (Some(2), None));
    find.step(true);
    assert_eq!(at(&find), (Some(0), None), "round to the first row");
    find.step(false);
    assert_eq!(at(&find), (Some(2), None), "and back round to the last");
}

#[test]
fn where_no_row_says_the_words_the_first_lit_step_is_the_one_that_is_looked_at_and_the_steps_are_all_there_is() {
    let items = vec![said("nothing"), said("at all")];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "step");
    assert!(!find.step(true), "no row and no step: nowhere to go");
    assert!(find.nothing_found());
    find.plan_lights(vec![2, 4]);
    assert_eq!(at(&find), (None, Some(2)), "the first step that says it is the one that is looked at, as the first row is where there are rows");
    assert!(!find.nothing_found(), "a step says it, so something is found");
    assert_eq!(find.label(), "1 of 2");
    find.step(true);
    assert_eq!(at(&find), (None, Some(4)));
    find.step(true);
    assert_eq!(at(&find), (None, Some(2)), "round, among the steps");
    find.step(false);
    assert_eq!(at(&find), (None, Some(4)));
}

#[test]
fn the_count_says_where_the_walk_is_among_the_rows_and_the_steps_together() {
    let (mut find, _) = walking(&[1, 3]);
    assert_eq!(find.label(), "1 of 4");
    find.step(true);
    assert_eq!(find.label(), "2 of 4");
    find.step(true);
    assert_eq!(find.label(), "3 of 4", "the first step is the third place");
    find.step(true);
    assert_eq!(find.label(), "4 of 4");
    find.step(true);
    assert_eq!(find.label(), "1 of 4", "and round");
    let (rows_only, _) = walking(&[]);
    assert_eq!(rows_only.label(), "1 of 2", "with no step lit the count is the rows' alone");
}

#[test]
fn no_row_is_the_one_that_is_looked_at_while_the_walk_is_on_a_step() {
    let (mut find, _) = walking(&[1]);
    assert_eq!((find.hit(0), find.hit(2)), (Some(Hit::Current), Some(Hit::Other)));
    find.step(true);
    find.step(true);
    assert_eq!(find.on_plan(), Some(1));
    assert_eq!(find.item(), None, "the list has nothing to go to");
    assert_eq!((find.hit(0), find.hit(2)), (Some(Hit::Other), Some(Hit::Other)), "the rows that say it are all lit as the others");
    find.step(true);
    assert_eq!(find.hit(0), Some(Hit::Current), "back on the first row it is the one that is looked at again");
}

#[test]
fn a_conversation_that_grows_leaves_the_walk_on_its_step_and_the_way_back_ends_at_the_last_row() {
    let (mut find, mut items) = walking(&[1]);
    find.step(true);
    find.step(true);
    assert_eq!(at(&find), (None, Some(1)));
    items.push(said("a third needle, late"));
    find.refresh(&items);
    assert_eq!(find.on_plan(), Some(1), "a refresh leaves the walk on the step");
    find.step(false);
    assert_eq!(at(&find), (Some(3), None), "from the first step the way back is to the last row, which is the new one");
}

#[test]
fn a_card_that_stops_lighting_the_step_lets_the_walk_go_and_one_that_still_lights_it_keeps_it() {
    let (mut find, items) = walking(&[1, 3]);
    find.step(true);
    find.step(true);
    assert_eq!(find.on_plan(), Some(1));
    // Words typed on that the step still says leave the walk where it is, as they leave it on a row that still says them.
    find.ask(&items, "needl");
    find.plan_lights(vec![1, 3]);
    assert_eq!(find.on_plan(), Some(1), "the step still says the words");
    find.plan_lights(vec![3]);
    assert_eq!(find.on_plan(), None, "the step is not lit now");
    assert_eq!(find.item(), Some(2), "the walk is on the row it left");
    find.step(true);
    assert_eq!(find.on_plan(), Some(3), "after the last row comes the one step that is lit");
}

#[test]
fn a_shut_bar_walks_nowhere_and_keeps_no_step() {
    let (mut find, _) = walking(&[1, 3]);
    find.step(true);
    find.step(true);
    find.close();
    assert_eq!(find.on_plan(), None);
    find.plan_lights(vec![1]);
    assert!(!find.step(true), "a bar that is shut has nothing to go to, whatever the card says");
    assert_eq!(find.on_plan(), None);
}

#[test]
fn words_that_are_only_blanks_ask_for_nothing_and_no_step_is_a_stop() {
    let items = rows();
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "  ");
    find.plan_lights(vec![1, 2]);
    assert!(!find.step(true), "nothing is asked, so there is nowhere to go");
    assert_eq!((find.on_plan(), find.label()), (None, String::new()));
}
