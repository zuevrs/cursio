//! The place the Thread runs at and its picture alone, as data and with no window (`slots::replanned_with_place_picture`, `Entry::compact` of the place in
//! `branch_chip::place_entry`): where the foot line has no room for the words of `This Mac` it said nothing at all, and a line in a language whose words for the other chips are longer
//! (Russian, at 900 points with the Files panel open) lost the chip where the English line kept it.

use crate::chat_ui::slots::{self, Item, Slot};

/// The access chip, the chain whole and the chip of the place with its words.
fn items(place: f32) -> Vec<Item> {
    vec![Item { slot: Slot::Mode, width: 90.0 }, Item { slot: Slot::Where, width: 60.0 }, Item { slot: Slot::Place, width: place }]
}

#[test]
fn a_place_that_has_no_room_for_its_words_and_has_for_its_picture_is_planned_as_the_picture() {
    // 190 wide: the access (90), the chain (60) and the gap between them leave about 30: the words (70) do not fit there and a picture of 20 does.
    let items = items(70.0);
    let words = slots::plan_with_bare(190.0, &items, None);
    assert!(!words.shown().contains(&Slot::Place), "the place is not drawn: {words:?}");
    let (plan, picture) = slots::replanned_with_place_picture(words, 190.0, &items, None, 20.0);
    assert!(picture, "the place says its picture alone: {plan:?}");
    assert!(plan.shown().contains(&Slot::Place), "and is in the row: {plan:?}");
    assert_eq!((plan.chain, plan.model, plan.bare, plan.behind.is_empty()), (None, None, false, true), "and nothing else is taken out for it: {plan:?}");
}

#[test]
fn a_place_that_stands_whole_or_whose_picture_does_not_fit_either_or_that_would_push_something_out_is_left_as_it_is() {
    let items = items(70.0);
    // Whole: nothing to do. Far too narrow: the picture does not fit either.
    for (width, picture) in [(300.0, 20.0), (190.0, 90.0)] {
        let planned = slots::plan_with_bare(width, &items, None);
        let again = slots::replanned_with_place_picture(slots::plan_with_bare(width, &items, None), width, &items, None, picture);
        assert_eq!(again, (planned, false), "a foot {width} wide and a picture {picture} wide change nothing");
    }
    // A line with no place in it has none to draw.
    let no_place: Vec<Item> = items.iter().filter(|item| item.slot != Slot::Place).copied().collect();
    let planned = slots::plan_with_bare(190.0, &no_place, None);
    assert_eq!(slots::replanned_with_place_picture(slots::plan_with_bare(190.0, &no_place, None), 190.0, &no_place, None, 20.0), (planned, false));
}
