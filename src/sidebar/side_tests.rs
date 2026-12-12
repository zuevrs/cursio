//! Which edge of the window the list of the vertical tabs stands at (`tabs_side`, build187, b673): what the model answers, with no window in it. `width` does
//! not know a side (the same column at either edge), so what is pinned here is that the side only MOVES the column: how much of the window it takes at each
//! edge (`edges`), where a point is from the edge it stands at (`from_edge`), and who names the tab in front (`front_in_bar`: the Sessions button is no part of it since
//! `build297_sessions_in_the_list`, the sessions are the list's own group at either edge), in the three windows that tell the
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
    // Mended to the new fact (the list is at most a third of a small window, `most_of`): 700 is under `SMALL_WINDOW`, so its list is the third of it and not the
    // column at rest, and what a hand chose there (380, which was held to the half of the window, 350) is held to the same third.
    assert_eq!(width(700.0, true, None), 700.0 / 3.0);
    assert_eq!(width(1440.0, true, None), WIDTH);
    assert_eq!(width(700.0, true, Some(380.0)), 700.0 / 3.0, "never more than a third of a small window, at either edge");
    assert_eq!(width(760.0, true, Some(380.0)), 380.0, "and the half of a window that is not small");
    assert_eq!(width(1440.0, true, Some(300.0)), 300.0, "what its edge was taken to, at either edge");
    assert_eq!(width(1440.0, false, None), 0.0, "the tabs along the top have no list for a side to put anywhere");
}

#[test]
fn the_list_is_at_most_a_third_of_a_small_window_and_never_under_its_least() {
    let mut before = 0.0;
    for window in (WINDOW_LEAST as u32..2000).map(|window| window as f32) {
        let column = width(window, true, None);
        if window < SMALL_WINDOW {
            // A third where a third is not under the column's least (from 600 points), the least under it: the window keeps two thirds of it for its panes.
            assert!(column <= (window / 3.0).max(LEAST) + 0.001, "{window}: {column} is more than a third of a small window");
            assert!(column >= LEAST, "{window}: {column} is under the column's least");
        } else {
            assert_eq!(column, WIDTH.min(window * 0.5), "{window}: a window that is not small has the column it always had");
        }
        assert!(column + 0.001 >= before, "{window}: the column went from {before} to {column} as the window widened");
        before = column;
    }
    // The rule joins the one for a wide window without a step, and what a hand chose in a small window is held to it as well.
    assert!((width(SMALL_WINDOW - 0.01, true, None) - width(SMALL_WINDOW, true, None)).abs() < 0.01);
    for window in [600.0, 640.0, 700.0] {
        assert!(width(window, true, Some(MOST)) <= window / 3.0 + 0.001, "{window}: a wide choice is held to the third");
    }
    // A window that has no column has none whatever its size.
    assert_eq!(width(500.0, false, None), 0.0);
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

// Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): `top_on` told a list at the right from a list at the left because the Sessions button stood in the
// head of the one and, for the other, in the bar (the panel opens at the left). The button is in neither now, the sessions are the list's own group at either edge, so there is
// no side to tell: what is pinned is that the bar names the tab in front, in the three windows, by whether a list is on the screen and whether it has that tab.
#[test]
fn the_bar_names_the_tab_in_front_in_the_three_windows_by_whether_the_list_is_there_and_has_it() {
    for window in WINDOWS {
        let drawn = width(window, true, None) > 0.0;
        assert_eq!(front_in_bar(true, drawn, true), !drawn, "{window}: a list that is there names it, and the bar names it where the list is not");
        assert!(front_in_bar(true, drawn, false), "{window}: a list that leaves it out (the eye) leaves it to the bar");
        assert!(!front_in_bar(false, drawn, true) && !front_in_bar(false, drawn, false), "{window}: the strip has the tabs and the bar names none");
    }
}
