//! Where the settings window opens when no place of its own is kept (`opening_over`, asked by `settings_bounds`) on a display whose task bar is at the top or at the left of it. Windows opens a window at a place
//! that it counts from the corner of what the task bar leaves of the display (`app::Room`), while the bounds of the first window are in the desktop's count, so a place that was worked out in the desktop's count
//! and given as it was put the window the bar's thickness down and to the right of the middle of the first window, and past the display where the first window stood at its edge. The displays are numbers
//! (`testkit::bars`) and the place is worked out by the function that the shell asks: no window is made and nothing is asked of the system. The first window is the one that the place is worked out from whichever window
//! the settings were asked for in: a window of an agent asks the first window to ask the shell (`agent_window::ask_home`).

use super::settings_window::opening_over;
use crate::settings_ui;
use crate::testkit::bars::{BARS, SMALL_IN_THE_CORNER, WELL_INSIDE, alike, first_windows, inside, numbers, on_the_desktop, rect, room_of};

/// What `settings_bounds` asked for before the system's count of places was told apart from the desktop's, as it was written then: the size that the card has in the room the display leaves (`room`, as the desktop
/// counts it; none where no display is known and the first window is the room), in the middle of the first window as the desktop counts it, and all of it in that room, given to the system as it came out.
fn before(first: [f32; 4], room: Option<[f32; 4]>) -> [f32; 4] {
    let (wide, high) = room.map_or((first[2], first[3]), |room| (room[2], room[3]));
    let (across, down) = settings_ui::opening_size(wide, high);
    let (mut x, mut y) = (first[0] + first[2] / 2.0 - across / 2.0, first[1] + first[3] / 2.0 - down / 2.0);
    if let Some(room) = room {
        x = x.clamp(room[0], (room[0] + room[2] - across).max(room[0]));
        y = y.clamp(room[1], (room[1] + room[3] - down).max(room[1]));
    }
    [x, y, across, down]
}

#[test]
fn the_settings_window_opens_in_the_middle_of_the_first_window_and_whole_in_what_the_task_bar_leaves_whichever_edge_the_bar_is_at() {
    for (name, whole, work) in BARS {
        let room = room_of(whole, work, true);
        for (which, (_, first), desktop) in first_windows(whole, work) {
            let there = on_the_desktop(opening_over(first, Some(room)), whole, work);
            assert!(inside(there, work), "{name}, over a window {which} at {desktop:?}: it opens at {there:?} on the desktop, not whole in {work:?}");
            let wanted = before(desktop, Some(work));
            assert!(alike(there, wanted), "{name}, over a window {which} at {desktop:?}: it opens at {there:?}, and the desktop's count puts it at {wanted:?}");
            if which == WELL_INSIDE {
                let (middle, centre) = ([there[0] + there[2] / 2.0, there[1] + there[3] / 2.0, 0.0, 0.0], [desktop[0] + desktop[2] / 2.0, desktop[1] + desktop[3] / 2.0, 0.0, 0.0]);
                assert!(alike(middle, centre), "{name}: a first window that is far from every edge has the settings in the middle of it, and not the bar's thickness from it: {there:?} over {desktop:?}");
            }
        }
    }
}

#[test]
fn the_settings_window_opens_where_it_always_did_where_the_two_counts_are_one_on_a_mac_and_where_no_display_is_known() {
    for (name, whole, work) in BARS {
        let unmoved = whole[0] == work[0] && whole[1] == work[1];
        for (which, (_, first), desktop) in first_windows(whole, work) {
            let opened = |room| numbers(opening_over(first, room));
            if unmoved {
                assert_eq!(opened(Some(room_of(whole, work, true))), before(desktop, Some(work)), "{name}, over a window {which}: nothing is at the top or at the left of the display, so nothing moves");
            }
            assert_eq!(opened(Some(room_of(whole, work, false))), before(desktop, Some(work)), "{name}, over a window {which}: on a Mac");
            assert_eq!(opened(None), before(desktop, None), "{name}, over a window {which}: no display");
        }
    }
}

#[test]
fn the_settings_window_that_was_asked_for_in_the_desktops_count_ends_past_the_display_where_the_bar_is_at_the_top_or_at_the_left() {
    // The test above can fail: what was worked out before, given to the system as it came out, for a small window in the corner of the display (the settings are cut to the room and stand at its edge), is the bar's
    // thickness off the display; and for a window that is far from the edges it is the bar's thickness from the middle of it.
    for (name, whole, work) in BARS {
        let moved = whole[0] != work[0] || whole[1] != work[1];
        for (which, _, desktop) in first_windows(whole, work) {
            let there = on_the_desktop(rect(before(desktop, Some(work))), whole, work);
            if which == SMALL_IN_THE_CORNER {
                assert_ne!(inside(there, work), moved, "{name}, over a window {which}: it was asked for at {there:?} on the desktop, in {work:?}");
            }
            if which == WELL_INSIDE {
                let off = (there[0] + there[2] / 2.0 - (desktop[0] + desktop[2] / 2.0), there[1] + there[3] / 2.0 - (desktop[1] + desktop[3] / 2.0));
                assert_eq!(off != (0.0, 0.0), moved, "{name}, over a window {which}: it was asked for {off:?} from the middle of it");
            }
        }
    }
}
