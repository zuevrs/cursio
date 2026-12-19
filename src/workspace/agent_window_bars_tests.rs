//! Where a new window opens on a display whose task bar is at the top or at the left of it: the window of an agent that is taken out of a tab (`agent_bounds`, asked by `agent_setup`) and the window of a tab that is
//! torn out (`tear_corner`, asked by `move_pane_to_window_at`). Windows opens a window at a place that it counts from the corner of what the task bar leaves of the display (`app::Room`), while the bounds of a
//! window are in the desktop's count, so a place that was worked out in the desktop's count and given as it was put the window the bar's thickness down and to the right, with its foot and its buttons past the
//! display. The displays are numbers (`testkit::bars`) and the places are worked out by the functions that the windows ask: no window is made and nothing is asked of the system.

use super::agent_window::{agent_bounds, fit_on_display, opening_bounds, tear_corner};
use crate::tabs::tear::window_corner;
use crate::testkit::bars::{AT_AN_EDGE, BARS, WELL_INSIDE, alike, first_windows, inside, numbers, on_the_desktop, rect, room_of};
use gpui_kit::{Bounds, Pixels, WindowBounds, point, px, size};

/// The first window's own word of its place (`Window::window_bounds`) as the desktop would count it: a window that is not full stands where the desktop says, and the place that a full one goes back to is not used.
fn in_the_desktops_count(saved: WindowBounds, desktop: [f32; 4]) -> WindowBounds {
    match saved {
        WindowBounds::Windowed(_) => WindowBounds::Windowed(rect(desktop)),
        kept => kept,
    }
}

/// What the window of an agent was asked for before the system's count of places was told apart from the desktop's, as it was written then: the step from the first window, the width that the panel needs (`wider` more
/// than the step gives) and the display, all in the room that the display has as the desktop counts it (`work`), and given to the system as it came out.
fn before(saved: WindowBounds, now: Bounds<Pixels>, others: usize, wider: f32, work: [f32; 4]) -> Bounds<Pixels> {
    let here = opening_bounds(saved, now, others);
    fit_on_display(Bounds::new(here.origin, size(here.size.width + px(wider), here.size.height)), rect(work))
}

/// The room as `window_corner` takes it, `(left, top, right, bottom)`.
fn edges(work: [f32; 4]) -> (f32, f32, f32, f32) {
    (work[0], work[1], work[0] + work[2], work[1] + work[3])
}

/// Where the pointer is, in the points of the window the tab comes out of: in its strip, over its body, at its far corner, and out past it at the left and at the foot.
const POINTERS: [(f32, f32); 5] = [(500.0, 20.0), (60.0, 14.0), (900.0, 600.0), (2000.0, 1200.0), (-40.0, 1300.0)];

#[test]
fn a_window_of_an_agent_opens_whole_in_what_the_task_bar_leaves_of_the_display_whichever_edge_the_bar_is_at() {
    for (name, whole, work) in BARS {
        let room = room_of(whole, work, true);
        for (which, (saved, now), desktop) in first_windows(whole, work) {
            for others in 0..3 {
                for wider in [0.0, 400.0] {
                    let asked = agent_bounds(saved, now, others, |wide| wide + wider, Some(room));
                    let there = on_the_desktop(asked, whole, work);
                    assert!(inside(there, work), "{name}, from a window {which} at {desktop:?}, {others} open, {wider} wider: it opens at {there:?} on the desktop, not whole in {work:?}");
                    let wanted = numbers(before(in_the_desktops_count(saved, desktop), now, others, wider, work));
                    assert!(alike(there, wanted), "{name}, from a window {which} at {desktop:?}, {others} open, {wider} wider: it opens at {there:?}, and the desktop's count puts it at {wanted:?}");
                }
            }
        }
    }
}

#[test]
fn the_window_of_an_agent_opens_where_it_always_did_where_the_two_counts_are_one_and_for_a_window_that_is_far_from_the_edges() {
    for (name, whole, work) in BARS {
        let unmoved = whole[0] == work[0] && whole[1] == work[1];
        for (which, (saved, now), desktop) in first_windows(whole, work) {
            for others in 0..3 {
                let was = before(saved, now, others, 0.0, work);
                let asked = agent_bounds(saved, now, others, |wide| wide, Some(room_of(whole, work, true)));
                if unmoved {
                    assert_eq!(asked, was, "{name}, from a window {which}, {others} open: nothing is at the top or at the left of the display, so nothing moves");
                }
                if which == WELL_INSIDE {
                    assert_eq!(asked, was, "{name}, {others} open: a window that is far from every edge is where the step puts it, as it was");
                }
                // A Mac counts a place in the one count whatever stands at the top of its screen.
                let kept = in_the_desktops_count(saved, desktop);
                assert_eq!(agent_bounds(kept, now, others, |wide| wide, Some(room_of(whole, work, false))), before(kept, now, others, 0.0, work), "{name}, from a window {which}, {others} open: on a Mac");
                // Where no display is known the window stays where the step puts it.
                assert_eq!(agent_bounds(saved, now, others, |wide| wide, None), opening_bounds(saved, now, others), "{name}, from a window {which}, {others} open: no display");
            }
        }
    }
}

#[test]
fn the_window_of_an_agent_that_was_asked_for_in_the_desktops_count_ends_past_the_display_where_the_bar_is_at_the_top_or_at_the_left() {
    // The test above can fail: what was asked for before, given to the system as it came out, for a window at the edge of the display or filling it, is the bar's thickness off it (or the step, where that is less).
    for (name, whole, work) in BARS {
        let moved = whole[0] != work[0] || whole[1] != work[1];
        for (which, (saved, now), _) in first_windows(whole, work) {
            for others in 0..3 {
                let there = on_the_desktop(before(saved, now, others, 0.0, work), whole, work);
                assert_ne!(inside(there, work), moved && AT_AN_EDGE.contains(&which), "{name}, from a window {which}, {others} open: it was asked for at {there:?} on the desktop, in {work:?}");
            }
        }
    }
}

#[test]
fn the_window_of_a_torn_tab_stands_where_the_desktops_count_puts_it_and_whole_in_what_the_task_bar_leaves() {
    for (name, whole, work) in BARS {
        let room = room_of(whole, work, true);
        for (which, (_, now), desktop) in first_windows(whole, work) {
            for (wide, high) in [(1180.0, 760.0), (work[2] - 28.0, work[3] - 28.0)] {
                for pointer in POINTERS {
                    let corner = tear_corner(now, point(px(pointer.0), px(pointer.1)), size(px(wide), px(high)), Some(room));
                    let there = on_the_desktop(Bounds::new(corner, size(px(wide), px(high))), whole, work);
                    assert!(inside(there, work), "{name}, torn from a window {which}, the pointer at {pointer:?}, {wide} x {high}: it opens at {there:?} on the desktop, not whole in {work:?}");
                    let (left, top) = window_corner((desktop[0], desktop[1]), pointer, (wide, high), Some(edges(work)));
                    assert!(alike(there, [left, top, wide, high]), "{name}, torn from a window {which}, the pointer at {pointer:?}, {wide} x {high}: it opens at {there:?}, and the desktop's count puts it at {left}, {top}");
                }
            }
        }
    }
}

#[test]
fn the_window_of_a_torn_tab_stands_where_it_always_did_where_the_two_counts_are_one_on_a_mac_and_where_no_display_is_known() {
    for (name, whole, work) in BARS {
        let unmoved = whole[0] == work[0] && whole[1] == work[1];
        for (which, (_, now), desktop) in first_windows(whole, work) {
            let (wide, high) = (1180.0, 760.0);
            for pointer in POINTERS {
                let at = point(px(pointer.0), px(pointer.1));
                let was = window_corner((desktop[0], desktop[1]), pointer, (wide, high), Some(edges(work)));
                let asked = |room| {
                    let corner = tear_corner(now, at, size(px(wide), px(high)), room);
                    (f32::from(corner.x), f32::from(corner.y))
                };
                if unmoved {
                    assert_eq!(asked(Some(room_of(whole, work, true))), was, "{name}, torn from a window {which}, the pointer at {pointer:?}: nothing is at the top or at the left of the display, so nothing moves");
                }
                assert_eq!(asked(Some(room_of(whole, work, false))), was, "{name}, torn from a window {which}, the pointer at {pointer:?}: on a Mac");
                assert_eq!(asked(None), window_corner((desktop[0], desktop[1]), pointer, (wide, high), None), "{name}, torn from a window {which}, the pointer at {pointer:?}: no display");
            }
        }
    }
}

#[test]
fn the_window_of_a_torn_tab_that_was_asked_for_in_the_desktops_count_ends_past_the_display_where_the_bar_is_at_the_top_or_at_the_left() {
    // The test above can fail: what was worked out before, with the pointer far down and to the right so that the display is what holds the window, is the bar's thickness off the display.
    for (name, whole, work) in BARS {
        let moved = whole[0] != work[0] || whole[1] != work[1];
        for (which, _, desktop) in first_windows(whole, work) {
            let (wide, high) = (1180.0, 760.0);
            let (left, top) = window_corner((desktop[0], desktop[1]), (2000.0, 1200.0), (wide, high), Some(edges(work)));
            let there = on_the_desktop(rect([left, top, wide, high]), whole, work);
            assert_ne!(inside(there, work), moved, "{name}, torn from a window {which}: it was asked for at {there:?} on the desktop, in {work:?}");
        }
    }
}
