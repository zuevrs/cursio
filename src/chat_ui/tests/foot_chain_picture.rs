//! The chain of a narrow Thread in a worktree and its picture alone, as data and with no window (`slots::replanned_with_picture`, `Entry::compact` of the chain in
//! `branch_chip::where_entry`): where the foot line has no room for the chain's fixed word (`Worktree`, in a language whose word for it is long) the chain is planned again as the
//! picture of a branch and the dot, so that the word is whole or not there and the room that the picture does not take goes to the chips after it.

use crate::chat_ui::slots::{self, Item, Slot};

/// The access chip, the chain as wide as its words are, and the chip of the place the Thread runs at.
fn items(chain: f32, place: f32) -> Vec<Item> {
    vec![Item { slot: Slot::Mode, width: 90.0 }, Item { slot: Slot::Where, width: chain }, Item { slot: Slot::Place, width: place }]
}

#[test]
fn a_chain_that_is_cut_is_planned_again_as_its_picture_and_the_chip_after_it_gets_the_room() {
    // 220 wide: the access (90) and a gap leave the chain 126, and its words are 140: it is cut, and the place has no room.
    let items = items(140.0, 70.0);
    let cut = slots::plan_with_bare(220.0, &items, None);
    assert_eq!(cut.chain, Some(220.0 - 90.0 - slots::GAP), "the chain takes all the room that is left and is cut to it: {cut:?}");
    assert!(!cut.shown().contains(&Slot::Place), "and the place is not drawn: {cut:?}");

    let (plan, picture) = slots::replanned_with_picture(cut, 220.0, &items, None, 40.0);
    assert!(picture, "the chain says its picture alone: {plan:?}");
    assert_eq!(plan.chain, None, "and is whole at that: {plan:?}");
    assert_eq!(plan.rows, vec![vec![Slot::Where, Slot::Place, Slot::Mode]], "the room that the picture leaves is the place's: {plan:?}");
}

#[test]
fn a_chain_that_stands_whole_or_has_no_room_at_all_or_whose_picture_does_not_fit_either_is_left_as_it_is() {
    let items = items(140.0, 70.0);
    for (width, picture) in [(300.0, 40.0), (150.0, 40.0), (220.0, 130.0)] {
        let planned = slots::plan_with_bare(width, &items, None);
        let (again, drawn) = slots::replanned_with_picture(slots::plan_with_bare(width, &items, None), width, &items, None, picture);
        assert_eq!((again, drawn), (planned, false), "a foot {width} wide and a picture {picture} wide change nothing");
    }
}
