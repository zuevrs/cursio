//! How many cards a stack holds (`tab_icon_count`, b3483; Rex Beta's `Tab Icon Count`): the number the person chose, one to five, three until the file says otherwise (the stack has always had three), and no more than the
//! place has room for: five along the top (the strip, the pinned chip and the corner of the overview's card), three in the list at the side. The count is the window's, set as the look of the icons is, and a test has its own for each
//! thread. What a place draws is `stack`'s geometry (`shown`, `more`, `width`, `slots`); the window's own test of the cards that were drawn is `workspace/tab_icon_count_tests.rs`.

use super::stack::*;

#[test]
fn until_it_is_told_a_stack_holds_three_in_both_places_as_it_always_did() {
    assert_eq!(count(), 3);
    assert_eq!(MOST, 3, "the number of the stack that every place had");
    for panes in 0..=9usize {
        for shape in [STRIP, LIST] {
            assert_eq!(shown(shape, panes), panes.min(3), "{panes} panes in {shape:?}");
            assert_eq!(behind(shape, panes), panes.min(3).saturating_sub(1));
            assert_eq!(more(shape, panes), panes.saturating_sub(3));
        }
    }
    assert_eq!(more_words(STRIP, 4).as_deref(), Some("+1"));
    assert_eq!(more_words(LIST, 7).as_deref(), Some("+4"));
    assert_eq!(more_words(STRIP, 3), None, "three panes have a card each");
    assert_eq!(width(STRIP, 3), STRIP.w + 2.0 * STRIP.peek, "three cards are what they were");
    assert_eq!(width(LIST, 5), LIST.w + 2.0 * LIST.peek);
    assert_eq!(slots(STRIP, 9).len(), 3);
}

#[test]
fn the_strip_holds_up_to_five_cards_and_the_list_three_whatever_the_count_says() {
    set_count(5);
    assert_eq!(count(), 5);
    assert_eq!((shown(STRIP, 9), shown(LIST, 9)), (5, 3), "five along the top, and a row of the list has room for three");
    assert_eq!((more(STRIP, 9), more(LIST, 9)), (4, 6));
    assert_eq!((more_words(STRIP, 9).as_deref(), more_words(LIST, 9).as_deref()), (Some("+4"), Some("+6")));
    assert_eq!(more_words(STRIP, 5), None, "five panes have a card each along the top");
    assert_eq!(more_words(LIST, 5).as_deref(), Some("+2"), "and not in the list");
    assert_eq!(width(STRIP, 9), STRIP.w + 4.0 * STRIP.peek);
    assert_eq!(width(LIST, 9), LIST.w + 2.0 * LIST.peek);
    assert_eq!((slots(STRIP, 9).len(), slots(LIST, 9).len()), (5, 3));
    set_count(4);
    assert_eq!((shown(STRIP, 9), shown(LIST, 9)), (4, 3), "four along the top, three in the list");
}

#[test]
fn a_count_of_one_is_the_front_card_alone_and_the_rest_are_the_plus() {
    set_count(1);
    for shape in [STRIP, LIST] {
        assert_eq!((shown(shape, 5), behind(shape, 5), more(shape, 5)), (1, 0, 4), "{shape:?}");
        assert_eq!(more_words(shape, 5).as_deref(), Some("+4"));
        assert_eq!(width(shape, 5), shape.w, "one card is as wide as the front card");
        assert_eq!(slots(shape, 5).len(), 1);
    }
    assert_eq!(more_words(STRIP, 1), None, "a tab of one pane is one card with nothing more");
    assert_eq!(shown(STRIP, 0), 0, "and a tab of no panes has none");
}

#[test]
fn a_count_outside_one_to_five_is_the_nearest_end_of_them() {
    set_count(0);
    assert_eq!(count(), 1);
    set_count(99);
    assert_eq!(count(), 5);
    set_count(3);
    assert_eq!(count(), 3);
}

#[test]
fn the_cards_are_painted_from_the_farthest_behind_to_the_front_one_and_each_is_smaller_than_the_one_before_it() {
    set_count(5);
    let cards = slots(STRIP, 7);
    let depths: Vec<usize> = cards.iter().map(|slot| slot.depth).collect();
    assert_eq!(depths, [4, 3, 2, 1, 0], "the front one is painted last, so that it lies over the rest");
    for pair in cards.windows(2) {
        assert!(pair[0].place.w < pair[1].place.w && pair[0].place.h < pair[1].place.h, "a card behind is smaller: {pair:?}");
        assert!(pair[0].x + pair[0].place.w > pair[1].x + pair[1].place.w, "and its right edge stands further out: {pair:?}");
    }
    assert!(cards.iter().all(|slot| slot.place.w > 0.0 && slot.place.h > 0.0), "no card of five has shrunk to nothing: {cards:?}");
    assert_eq!(cards.last().and_then(|front| front.sliver(STRIP)), None, "the front card is seen whole");
    assert!(cards[0].sliver(STRIP).is_some(), "and a card behind has a sliver to press");
}
