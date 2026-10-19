//! The one rule of the arrow keys (`walk`): the table of what each key does at each place of a list of three, a press and a held key.

use super::*;

#[test]
fn an_arrow_goes_one_place_on_and_comes_round_at_the_ends() {
    // (key, from, to) in a list of three.
    for (key, at, to) in [
        ("down", 0, 1),
        ("right", 1, 2),
        ("up", 2, 1),
        ("left", 1, 0),
        // Round: past the last place the first, and before the first the last.
        ("down", 2, 0),
        ("right", 2, 0),
        ("up", 0, 2),
        ("left", 0, 2),
    ] {
        assert_eq!(walk(key, at, 3, false), Some(to), "{key} from {at}");
    }
}

#[test]
fn a_held_arrow_stops_at_the_end_so_that_nothing_that_is_applied_as_it_walks_is_cycled() {
    for (key, at, to) in [("down", 2, 2), ("right", 2, 2), ("up", 0, 0), ("left", 0, 0)] {
        assert_eq!(walk(key, at, 3, true), Some(to), "held {key} from {at} stays: the key is taken and goes nowhere");
    }
    // Held, it still walks to the end.
    assert_eq!(walk("down", 0, 3, true), Some(1));
    assert_eq!(walk("up", 2, 3, true), Some(1));
}

#[test]
fn home_and_end_go_to_the_ends_and_every_other_key_is_nobodys() {
    assert_eq!(walk("home", 2, 3, false), Some(0));
    assert_eq!(walk("end", 0, 3, false), Some(2));
    assert_eq!(walk("home", 2, 3, true), Some(0));
    for key in ["tab", "enter", "space", "escape", "a", "pageup", "shift-down"] {
        assert_eq!(walk(key, 1, 3, false), None, "{key} is not an arrow of the walk");
    }
}

#[test]
fn a_list_of_none_has_nowhere_to_go_and_a_list_of_one_stays_and_a_place_past_the_end_is_the_last() {
    assert_eq!(walk("down", 0, 0, false), None);
    assert_eq!(walk("home", 0, 0, false), None);
    assert_eq!(walk("down", 0, 1, false), Some(0));
    assert_eq!(walk("up", 0, 1, false), Some(0));
    assert_eq!(walk("down", 9, 3, false), Some(0), "past the end is the last place, and the next of the last is the first");
    assert_eq!(walk("up", 9, 3, false), Some(1));
}
