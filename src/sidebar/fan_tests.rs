//! Which panes the cards of a row stand for, and how the fan opens (`fan`): the rules, not the look.

use super::fan::*;
use super::PaneMark;
use crate::widgets::Face;

fn mark(pane: u32, lead: bool, focused: bool) -> PaneMark {
    PaneMark { pane, face: Face::Initials("X".to_string()), tint: 0x888888.into(), status: None, said: String::new(), focused, lead, colour: true }
}

fn marks(count: u32, lead: Option<u32>, focused: Option<u32>) -> Vec<PaneMark> {
    (0..count).map(|pane| mark(pane, lead == Some(pane), focused == Some(pane))).collect()
}

#[test]
fn opening_the_fan_never_brings_a_card_nearer_to_the_first() {
    for slot in 0..5 {
        let mut before = left(slot, 0.0);
        for part in 1..=10 {
            let now = left(slot, part as f32 / 10.0);
            assert!(now >= before, "slot {slot} at {part}/10");
            before = now;
        }
    }
    assert_eq!(left(0, 0.0), 0.0, "the first card stays where it is");
    assert_eq!(left(0, 1.0), 0.0, "and so when the fan is open");
    assert!(width(3, 1.0) > width(3, 0.0), "an open fan of three is wider than the cards at rest");
    assert_eq!(width(1, 0.0), width(1, 1.0), "a lone card has nothing to spread");
    assert_eq!(width(0, 1.0), 0.0);
}

#[test]
fn the_fan_is_held_to_what_it_can_be() {
    assert_eq!(step(-1.0), step(0.0));
    assert_eq!(step(7.0), step(1.0));
    assert!(step(0.0) < MARK, "at rest the cards lie over one another");
    assert!(step(1.0) > MARK, "open, no card lies over another");
}

#[test]
fn every_pane_has_a_card_while_the_row_has_room_for_them() {
    let all = marks(3, Some(1), Some(0));
    assert_eq!(shown(&all, 3), vec![0, 1, 2]);
    assert_eq!(shown(&all, 5), vec![0, 1, 2]);
    assert_eq!(shown(&[], 3), Vec::<usize>::new());
}

#[test]
fn a_tab_of_more_panes_than_the_room_shows_the_first_ones_in_their_order() {
    let all = marks(5, None, None);
    assert_eq!(shown(&all, 3), vec![0, 1, 2]);
    assert_eq!(shown(&all, 1), vec![0]);
}

#[test]
fn the_pane_that_asks_and_the_pane_that_has_the_keyboard_are_never_behind_the_plus() {
    let asking = marks(5, Some(4), None);
    assert_eq!(shown(&asking, 3), vec![0, 1, 4], "the one that asks takes the last card that nobody needs");
    let both = marks(6, Some(5), Some(4));
    assert_eq!(shown(&both, 3), vec![0, 4, 5], "both of them stand in the row, in the order of the tab");
    let near = marks(5, Some(1), Some(2));
    assert_eq!(shown(&near, 3), vec![0, 1, 2], "panes that stand among the first need no change");
    let shown_every_time = shown(&both, 3);
    assert!(shown_every_time.windows(2).all(|pair| pair[0] < pair[1]), "the order of the tab is kept");
}

#[test]
fn a_row_with_room_for_one_card_still_tells_the_one_that_asks() {
    let all = marks(4, Some(3), Some(0));
    let kept = shown(&all, 1);
    assert_eq!(kept.len(), 1, "one card is all the room there is");
    assert!(kept == vec![0] || kept == vec![3], "and it is one of the two that are needed: {kept:?}");
}

#[test]
fn the_arrow_keys_step_among_the_panes_that_have_a_card_and_stop_at_the_ends() {
    let panes = [10, 11, 12];
    assert_eq!(stepped(&panes, Some(10), true), Some(11));
    assert_eq!(stepped(&panes, Some(11), true), Some(12));
    assert_eq!(stepped(&panes, Some(12), true), Some(12), "the last stays the last");
    assert_eq!(stepped(&panes, Some(12), false), Some(11));
    assert_eq!(stepped(&panes, Some(10), false), Some(10), "the first stays the first");
    assert_eq!(stepped(&panes, None, true), Some(10), "from nowhere it is the first");
    assert_eq!(stepped(&panes, Some(99), false), Some(10), "a pane with no card is nowhere");
    assert_eq!(stepped(&[], Some(1), true), None);
}

#[test]
fn how_many_cards_a_tab_has_follows_tab_icon_count_up_to_what_the_list_holds() {
    crate::mark::stack::set_count(5);
    assert_eq!(cards(0), 0);
    assert_eq!(cards(1), 1);
    assert_eq!(cards(3), 3);
    assert_eq!(cards(5), crate::mark::stack::shown(crate::mark::stack::LIST, 5), "the list holds what its own room says");
    crate::mark::stack::set_count(2);
    assert_eq!(cards(5), 2, "fewer where the file says fewer");
    crate::mark::stack::set_count(3);
}

#[test]
fn the_marks_of_a_list_keep_one_column_that_holds_the_widest_pile_and_is_never_narrower_than_a_card() {
    assert_eq!(common_width([1, 1, 1]), MARK, "tabs of one pane need only a card's room");
    assert_eq!(common_width(Vec::<usize>::new()), MARK, "an empty list keeps the room of one card");
    assert_eq!(common_width([0, 1]), MARK, "a tab that says no pane is a card too");
    assert_eq!(common_width([1, 2, 1]), width(cards(2), 0.0), "a stack widens the column to its pile at rest");
    assert_eq!(common_width([2, 7, 3]), width(cards(7), 0.0), "and the widest of them sets it");
    assert!(common_width([1, 3]) > MARK, "a pile of cards is wider than one card");
}
