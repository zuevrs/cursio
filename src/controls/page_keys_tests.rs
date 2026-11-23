//! The one rule of the page keys (`walk_page`), beside the one rule of the arrows (`walk`): the table of what each key does at each place of a list of twenty-five, and the places where it must stop.

use super::*;

#[test]
fn a_page_goes_ten_places_on_or_back() {
    for (key, at, to) in [("pagedown", 0, 10), ("pagedown", 3, 13), ("pagedown", 10, 20), ("pageup", 20, 10), ("pageup", 14, 4)] {
        assert_eq!(walk_page(key, at, 25, PAGE), Some(to), "{key} from {at}");
    }
}

#[test]
fn a_page_stops_at_the_ends_and_never_comes_round_as_the_arrows_do() {
    assert_eq!(walk_page("pagedown", 20, 25, PAGE), Some(24), "the last page ends at the last place");
    assert_eq!(walk_page("pagedown", 24, 25, PAGE), Some(24), "and a page past it stays there");
    assert_eq!(walk_page("pageup", 4, 25, PAGE), Some(0));
    assert_eq!(walk_page("pageup", 0, 25, PAGE), Some(0), "a page before the first stays on the first");
    assert_eq!(walk("down", 24, 25, false), Some(0), "the arrow of the same place does come round: the two rules are not one");
}

#[test]
fn a_page_is_the_size_the_list_says_and_every_key_but_a_page_is_nobodys() {
    assert_eq!(walk_page("pagedown", 0, 25, 8), Some(8), "the one search shows eight rows and pages by them");
    assert_eq!(walk_page("pageup", 20, 25, 8), Some(12));
    for key in ["up", "down", "home", "end", "tab", "enter", "space", "escape", "a"] {
        assert_eq!(walk_page(key, 3, 25, PAGE), None, "{key} is not a page key");
    }
}

#[test]
fn a_list_of_none_has_nowhere_to_go_and_a_place_past_the_end_is_the_last() {
    assert_eq!(walk_page("pagedown", 0, 0, PAGE), None);
    assert_eq!(walk_page("pageup", 0, 0, PAGE), None);
    assert_eq!(walk_page("pagedown", 0, 1, PAGE), Some(0), "a list of one stays");
    assert_eq!(walk_page("pageup", 99, 25, PAGE), Some(14), "past the end is the last place: a page back from 24");
}
