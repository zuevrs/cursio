//! Where a key that steps a list goes (b3576, b3589): the place after the one that is on, round to the first after the last, passing over the places that are never stepped into, and
//! nowhere where there is no other place. What the keys ask of the agent, and that a list with nothing to step leaves the key alone, is in `window_tests/key_steps.rs`.

use crate::chat_ui::key_steps::after;

#[test]
fn the_next_place_is_the_one_after_and_the_last_goes_round_to_the_first() {
    let none = |_: usize| false;
    assert_eq!(after(4, Some(0), none), Some(1));
    assert_eq!(after(4, Some(2), none), Some(3));
    assert_eq!(after(4, Some(3), none), Some(0), "after the last comes the first");
    assert_eq!(after(2, Some(1), none), Some(0));
}

#[test]
fn where_no_place_is_on_it_is_the_first_that_is_not_passed() {
    assert_eq!(after(3, None, |_| false), Some(0));
    assert_eq!(after(3, None, |place| place == 0), Some(1));
}

#[test]
fn a_place_that_is_passed_is_never_stepped_into_and_one_that_is_on_is_stepped_away_from() {
    let third = |place: usize| place == 2;
    assert_eq!(after(4, Some(1), third), Some(3), "from the one before it, the key goes over it");
    assert_eq!(after(4, Some(2), third), Some(3), "from it, put there by hand, the key goes to the one that follows");
    assert_eq!(after(4, Some(3), third), Some(0));
    assert_eq!(after(3, Some(1), |place| place != 1), None, "all the others are passed over: nowhere to go");
}

#[test]
fn a_list_of_one_or_none_has_nowhere_to_go() {
    assert_eq!(after(1, Some(0), |_| false), None);
    assert_eq!(after(1, None, |_| false), Some(0), "one that is not on is a place to go to");
    assert_eq!(after(0, None, |_| false), None);
    assert_eq!(after(0, Some(0), |_| false), None);
}
