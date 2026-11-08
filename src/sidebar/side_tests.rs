//! Which edge of the window the list of the vertical tabs stands at (`tabs_side`, build187, b673): what the model answers, with no window in it. `width` does
//! not know a side (the same column at either edge), so what is pinned here is that the side only MOVES the column: how much of the window it takes at each
//! edge (`edges`), where a point is from the edge it stands at (`from_edge`), and where the Sessions button is (`top_on`), in the three windows that tell the
//! story: 410 points (no list: the tabs go along the top), 700 (the list and the least of the panes) and 1440 (room for everything).

use super::*;
use crate::config::TabsSide::{Left, Right};

const WINDOWS: [f32; 3] = [410.0, 700.0, 1440.0];

#[test]
fn the_list_is_as_wide_at_either_edge_and_there_is_none_under_480_points() {
    for window in WINDOWS {
        let column = width(window, true, None);
        for side in [Left, Right] {
            let taken = edges(column, side);
            assert_eq!(taken.list(), column, "{window} {side:?}: the room the list takes is its width, from whichever edge it stands at");
            assert!(taken.left == 0.0 || taken.right == 0.0, "{window} {side:?}: a list stands at one edge, never at both");
        }
    }
    assert_eq!(width(410.0, true, None), 0.0, "under 480 points the tabs go along the top, whichever side the key says");
    assert_eq!(width(700.0, true, None), WIDTH);
    assert_eq!(width(1440.0, true, None), WIDTH);
    assert_eq!(width(700.0, true, Some(380.0)), 350.0, "never more than half of the window, at either edge");
    assert_eq!(width(1440.0, true, Some(300.0)), 300.0, "what its edge was taken to, at either edge");
    assert_eq!(width(1440.0, false, None), 0.0, "the tabs along the top have no list for a side to put anywhere");
}

#[test]
fn a_list_at_the_left_takes_the_left_and_one_at_the_right_takes_the_right() {
    assert_eq!(edges(240.0, Left), Edges { left: 240.0, right: 0.0 });
    assert_eq!(edges(240.0, Right), Edges { left: 0.0, right: 240.0 });
    assert_eq!(edges(0.0, Left), Edges { left: 0.0, right: 0.0 }, "a list that is not there takes no edge");
    assert_eq!(edges(0.0, Right), edges(0.0, Left), "and the side does not matter for it");
    assert_eq!(Edges { left: 12.0, right: 0.0 }.list(), 12.0);
    assert_eq!(Edges { left: 0.0, right: 12.0 }.list(), 12.0);
}

#[test]
fn a_point_is_measured_from_the_edge_the_list_stands_at() {
    for window in WINDOWS {
        assert_eq!(from_edge(Left, window, 0.0), 0.0);
        assert_eq!(from_edge(Left, window, 123.5), 123.5, "at the left it is the pointer's own x: the rules written for a list there read what they read");
        assert_eq!(from_edge(Right, window, window), 0.0, "the window's right edge is the right list's edge");
        assert_eq!(from_edge(Right, window, window - 240.0), 240.0, "the list's inner edge is as far from it as the list is wide");
        // A mirror of a mirror is the point, so a rule that is fed it gives the answer it gave for the left edge.
        for x in [0.0, 5.0, window / 2.0, window - 1.0] {
            assert_eq!(from_edge(Right, window, from_edge(Right, window, x)), x);
        }
    }
}

#[test]
fn only_a_list_at_the_left_has_the_sessions_button_in_its_head() {
    let every = [(true, true, true), (true, true, false), (true, false, true), (true, false, false), (false, true, true), (false, true, false), (false, false, true), (false, false, false)];
    for (vertical, drawn, front_listed) in every {
        // A list at the left answers as `top` always did: the one function that the window asked before there was a side.
        assert_eq!(top_on(Left, vertical, drawn, front_listed), top(vertical, drawn, front_listed), "left: {vertical} {drawn} {front_listed}");
        if !(vertical && drawn) {
            // No list is on the screen (the tabs are along the top, or the list is put away or hides): nothing about the side is in the answer.
            assert_eq!(top_on(Right, vertical, drawn, front_listed), top(vertical, drawn, front_listed), "no list drawn: {vertical} {drawn} {front_listed}");
        }
    }
    // A list at the right on the screen: Sessions opens a panel at the LEFT of the window, so its button stays in the bar after the lights (where a window
    // with the tabs along the top has it); the name of the tab in front is the bar's by the same rule as at the left.
    assert_eq!(top_on(Right, true, true, true), Top { sessions_in_sidebar: false, front_in_bar: false });
    assert_eq!(top_on(Right, true, true, false), Top { sessions_in_sidebar: false, front_in_bar: true });
    assert_eq!(top_on(Left, true, true, true), Top { sessions_in_sidebar: true, front_in_bar: false }, "and at the left it is in the head, as it was");
}
