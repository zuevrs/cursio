//! Everything that moves with the tab list's edge moves on ONE curve for ONE time (his A1044a-b of 2026-11-21, rule 18: Rex's list is one spring, and the panes, the head's room and the
//! panel at the edge follow it): the panes that give way to the list (`sidebar::sway_offset`), the contents of the list (`sidebar::sidebar_look`), the panel that crosses to the other
//! edge (`tabs_side::crossing_x`) and the corner room of the first head (`one_row::RoomEase`) are each at the share of their way that the table's row for the list has at that moment
//! (`design::motion::SIDEBAR`). The drawer is read where it is drawn, in `sidebar_hide_tests`. No window: the functions that the frame asks.

use super::one_row::{Room, RoomEase};
use super::sidebar::{sidebar_look, sway_offset};
use super::tabs_side::crossing_x;
use crate::design::motion::SIDEBAR;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The share of its way that the list's move has done when `done` of its time is gone: the table's.
fn way(done: f32) -> f32 {
    SIDEBAR.curve.at(done)
}

#[test]
fn the_panes_the_contents_and_the_panel_at_the_edge_are_each_where_the_tables_curve_has_them_at_every_step() {
    for step in 0..=30 {
        let done = step as f32 / 30.0;
        let by = way(done);
        // A list of 240 comes: the panes were 240 to the left of where they end, and what is left of that is what the curve has not done.
        let sway = sway_offset(0.0, 240.0, done);
        assert!((sway + 240.0 * (1.0 - by)).abs() < 1e-3, "the panes at {done}: {sway} for {by} of the way");
        // The panel crosses from the right edge to the left one.
        let at = crossing_x(1100.0, 8.0, done);
        assert!((at - (8.0 + 1092.0 * (1.0 - by))).abs() < 1e-2, "the panel at {done}: {at} for {by} of the way");
        // The contents of the list come as clear and as far in as the same share of the way says.
        let (clear, shift) = sidebar_look(true, done);
        assert!((clear - by).abs() < 1e-5 && (shift + 12.0 * (1.0 - by)).abs() < 1e-4, "the contents at {done}: {clear} clear and {shift} over for {by} of the way");
    }
}

#[test]
fn the_corner_room_of_the_first_head_eases_on_the_lists_curve_for_the_lists_time() {
    let ease = RoomEase::default();
    let (own, whole) = (Room { pane: 14.0, sessions: 8.0 }, Room { pane: 154.0, sessions: 148.0 });
    let t0 = Instant::now();
    // The list is shown and the window is not in one row.
    ease.wear(true, false, whole, own, t0, true);
    // The list goes away and the window comes to one row: the ease begins in this frame, from the room that was drawn, and has done none of its way.
    let (first, on_its_way) = ease.wear(false, true, whole, own, t0, true);
    assert_eq!((first, on_its_way), (own, true));
    for at in [30, 60, 100, 150, 200, 250, 290] {
        let (room, on_its_way) = ease.wear(false, true, whole, own, t0 + ms(at), true);
        let by = way(at as f32 / 300.0);
        assert!(on_its_way, "{at} ms: still on its way");
        assert!((room.pane - (own.pane + (whole.pane - own.pane) * by)).abs() < 1e-3, "{at} ms: the pane's room is {} for {by} of the way", room.pane);
        assert!((room.sessions - (own.sessions + (whole.sessions - own.sessions) * by)).abs() < 1e-3, "{at} ms: the panel's room is {}", room.sessions);
    }
    let (end, on_its_way) = ease.wear(false, true, whole, own, t0 + ms(300), true);
    assert_eq!((end, on_its_way), (whole, false), "the room is the whole one at 300 ms and not before");
}
