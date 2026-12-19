//! The room that a display has for a window that is made new on it (`Room`): counted the way a saved place is (`config::placement_screens`), with the place of a window that stands on the desktop moved into that
//! count; a Mac, and a Windows display whose task bar is at the foot or at the right, are not moved. The places are worked out from numbers (`testkit::bars`): no window and no display is asked.

use crate::config::placement_screens;
use crate::testkit::bars::{BARS, alike, inside, numbers, on_the_desktop, rect, room_of};

#[test]
fn the_room_of_a_display_is_counted_the_way_a_saved_place_is_and_a_macs_is_what_is_left_of_it() {
    for (name, whole, work) in BARS {
        let screen = placement_screens(&[((whole[0], whole[1], whole[2], whole[3]), (work[0], work[1], work[2], work[3]))], true)[0];
        assert_eq!(numbers(room_of(whole, work, true).counted()), [screen.0, screen.1, screen.2, screen.3], "{name}: the screen that a saved place is put on");
        assert_eq!(numbers(room_of(whole, work, false).counted()), work, "{name}: a Mac counts a place against what the display leaves");
    }
}

#[test]
fn a_window_that_stands_on_the_desktop_is_moved_into_the_count_of_the_room_and_the_system_puts_it_back_where_it_stood() {
    let (wide, high) = (900.0, 600.0);
    for (name, whole, work) in BARS {
        let room = room_of(whole, work, true);
        // Flush against each corner of what the bar leaves, and well inside it.
        for (x, y) in [(work[0], work[1]), (work[0] + work[2] - wide, work[1]), (work[0], work[1] + work[3] - high), (work[0] + work[2] - wide, work[1] + work[3] - high), (work[0] + 300.0, work[1] + 200.0)] {
            let window = [x, y, wide, high];
            let counted = room.count(rect(window));
            assert!(inside(numbers(counted), numbers(room.counted())), "{name}: {window:?} is inside what the display has once it is counted, as it is inside it on the desktop");
            assert!(alike(on_the_desktop(counted, whole, work), window), "{name}: {window:?} stands where it stood once the system has counted it so");
            assert_eq!(numbers(counted)[2..], window[2..], "{name}: with the size it had");
        }
    }
}

#[test]
fn a_mac_and_a_display_with_its_task_bar_at_the_foot_or_at_the_right_move_no_place() {
    for (name, whole, work) in BARS {
        let moved = work[0] != whole[0] || work[1] != whole[1];
        let window = rect([work[0] + 123.0, work[1] + 45.0, 800.0, 500.0]);
        assert_eq!(room_of(whole, work, false).count(window), window, "{name}: a Mac");
        assert_eq!(room_of(whole, work, true).count(window) != window, moved, "{name}: only what the bar takes at the top and at the left moves a place");
        if !moved {
            assert_eq!(room_of(whole, work, true).counted(), rect(work), "{name}: and what the display has is where the desktop counts it");
        }
    }
}
