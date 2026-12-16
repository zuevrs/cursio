//! What the strip holds when a tab is closed by its x while the tabs are as wide as their names (`strip_hold::Slid`): the chip that slides into the closed one's place keeps its width, so the
//! next x is under the pointer, and the hold ends with anything that makes the place another tab's.

use super::strip_hold::{Hold, order_of};

fn order(tabs: &[(u64, bool)]) -> u64 {
    order_of(tabs.iter().copied())
}

#[test]
fn a_close_where_the_tabs_are_as_wide_as_their_names_holds_the_width_of_the_closed_one_in_its_place() {
    let hold = Hold::default();
    assert_eq!(hold.width(None, 4, 7, 900.0), None, "the tabs were drawn at widths of their own");
    let after = order(&[(1, false), (3, false), (4, false)]);
    hold.take_up_slid(Some((1, 148.0)), 3, 7, 900.0, after);
    assert_eq!(hold.slid(3, 7, 900.0, after), Some((1, 148.0)));
    assert_eq!(hold.slid(3, 7, 900.0, after), Some((1, 148.0)), "it stands for every frame until something ends it");
    assert!(hold.held().is_none(), "the one width of a row of equal tabs is not what is held here");
}

#[test]
fn the_tabs_that_share_one_width_hold_that_width_and_no_place() {
    let hold = Hold::default();
    assert_eq!(hold.width(Some(126.0), 5, 7, 900.0), Some(126.0));
    let after = order(&[(1, false), (3, false), (4, false), (5, false)]);
    hold.take_up(4, 7, 900.0);
    hold.take_up_slid(Some((1, 126.0)), 4, 7, 900.0, after);
    assert_eq!(hold.slid(4, 7, 900.0, after), None);
    assert_eq!(hold.held().map(|held| held.width), Some(126.0));
}

#[test]
fn a_close_that_has_no_chip_to_slide_in_holds_no_place() {
    // The last tab, a pinned tab and the chosen ones that go together have no place that one other chip takes (`close_by_mouse` tells them by giving none).
    let hold = Hold::default();
    let after = order(&[(1, false), (3, false)]);
    hold.take_up_slid(None, 2, 7, 900.0, after);
    assert_eq!(hold.slid(2, 7, 900.0, after), None);
    // A hold that was up is let go of by a close that gives none.
    hold.take_up_slid(Some((0, 100.0)), 2, 7, 900.0, after);
    hold.take_up_slid(None, 2, 7, 900.0, after);
    assert_eq!(hold.slid(2, 7, 900.0, after), None);
}

#[test]
fn the_hold_ends_with_anything_that_makes_the_place_another_tabs() {
    let after = order(&[(1, false), (3, false), (4, false)]);
    let cases: [(&str, usize, u64, f32, u64); 5] = [
        ("a tab was opened or closed", 4, 7, 900.0, after),
        ("another tab came to the front", 3, 8, 900.0, after),
        ("the strip's room changed", 3, 7, 760.0, after),
        ("a tab was moved", 3, 7, 900.0, order(&[(3, false), (1, false), (4, false)])),
        ("a tab was pinned", 3, 7, 900.0, order(&[(1, false), (3, true), (4, false)])),
    ];
    for (what, tabs, front, room, order) in cases {
        let hold = Hold::default();
        hold.take_up_slid(Some((1, 148.0)), 3, 7, 900.0, after);
        assert_eq!(hold.slid(tabs, front, room, order), None, "{what}");
        assert_eq!(hold.slid(3, 7, 900.0, after), None, "{what}: and it is let go of for good, not asked again");
    }
}

#[test]
fn a_room_that_differs_by_less_than_a_point_is_the_same_room() {
    let hold = Hold::default();
    let after = order(&[(1, false), (3, false)]);
    hold.take_up_slid(Some((0, 120.0)), 2, 7, 900.0, after);
    assert_eq!(hold.slid(2, 7, 900.4, after), Some((0, 120.0)));
}

#[test]
fn letting_go_ends_both_holds() {
    let hold = Hold::default();
    let after = order(&[(1, false), (3, false)]);
    assert!(!hold.release(), "nothing was held");
    hold.take_up_slid(Some((0, 120.0)), 2, 7, 900.0, after);
    assert!(hold.release());
    assert_eq!(hold.slid(2, 7, 900.0, after), None);
    assert!(!hold.release());
}

#[test]
fn the_number_of_an_order_tells_the_ids_their_places_and_their_pins() {
    let base = order(&[(1, false), (2, false), (3, false)]);
    assert_eq!(base, order(&[(1, false), (2, false), (3, false)]), "the same tabs in the same order are the same number");
    assert_ne!(base, order(&[(2, false), (1, false), (3, false)]), "a move");
    assert_ne!(base, order(&[(1, false), (2, true), (3, false)]), "a pin");
    assert_ne!(base, order(&[(1, false), (2, false), (4, false)]), "another tab");
    assert_ne!(base, order(&[(1, false), (2, false)]), "a tab fewer");
    assert_ne!(order(&[(1, true)]), order(&[(2, false)]), "an id that is one more is not the same as a pin");
}
