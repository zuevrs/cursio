//! How a pane sets and ends the flight of its cursor (`cursor_glide`): what `Cursor::glide` makes of the frames that a pane is drawn in, told here as the facts of a frame and the
//! time it was drawn at, so that no window is drawn and no timer is waited for. The arithmetic of a flight is `glide_tests.rs`; what a window paints is `glide_walk.rs`.
use super::*;
use crate::cursor_kit::glide::{self, Spot};
use std::time::Instant;

/// The facts of a frame of a pane that has the keyboard, in a window that is in front, on its ordinary screen, with the cursor on `cell`.
fn facts(cell: (usize, usize)) -> Facts {
    Facts { cell, asked_blinking: false, hollow: false, keyboard_here: true, in_front: true, own_screen: false, scrolled: 0 }
}

/// A cursor whose pane has the glide turned on.
fn gliding() -> Cursor {
    Cursor { keys: Keys { glide: true, ..Keys::default() }, ..Cursor::default() }
}

/// What one frame says: the cursor was on `from` in the frame before, and is on `facts.cell` now.
fn frame(cursor: &mut Cursor, from: Option<(usize, usize)>, facts: &Facts, now: Instant) -> bool {
    cursor.glide(from, from != Some(facts.cell), facts, now)
}

fn close(a: Spot, b: Spot) -> bool {
    near(a.row, b.row) && near(a.column, b.column)
}

#[test]
fn a_move_along_the_row_sets_a_flight_and_a_cursor_that_came_into_view_sets_none() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    assert!(!frame(&mut cursor, None, &facts((0, 3)), t0), "a cursor that was not drawn before has no place to glide from");
    assert!(!cursor.is_flying() && cursor.glide_at(t0).is_none());
    assert!(frame(&mut cursor, Some((0, 3)), &facts((0, 4)), t0), "a letter typed: a flight");
    assert!(cursor.is_flying());
    let mid = cursor.glide_at(t0 + ms(10)).expect("on its way after 10 ms");
    assert!(mid.column > 3.0 && mid.column < 4.0 && mid.row == 0.0, "{mid:?}");
    assert!(cursor.glide_at(t0 + glide::LONGEST + ms(1)).is_none(), "and none once the time of the flight has gone: the cursor is on its cell");
}

#[test]
fn a_frame_that_is_no_move_keeps_the_flight_and_sets_no_other() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    frame(&mut cursor, Some((0, 3)), &facts((0, 30)), t0);
    let before = cursor.glide_at(t0 + ms(30));
    assert!(!frame(&mut cursor, Some((0, 30)), &facts((0, 30)), t0 + ms(30)), "the cursor did not move in this frame: it is no new flight");
    assert!(cursor.is_flying(), "the one that is on its way goes on");
    assert_eq!(cursor.glide_at(t0 + ms(30)), before);
}

#[test]
fn a_new_target_begins_from_where_the_cursor_is_and_the_old_flight_is_not_finished_first() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    frame(&mut cursor, Some((0, 3)), &facts((0, 40)), t0);
    for after in [5u64, 20, 45, 80] {
        let now = t0 + ms(after);
        let here = cursor.glide_at(now).expect("on its way");
        let from = cursor.flight.expect("a flight").to();
        // The program moves the cursor on, to the left of where it was going.
        assert!(frame(&mut cursor, Some(from), &facts((0, from.1 - 7)), now));
        let there = cursor.glide_at(now).expect("a new flight");
        assert!(close(here, there), "{after} ms: the cursor is where it was seen, {here:?} and not {there:?}");
        let end = cursor.flight.expect("a flight").to();
        assert_eq!(end, (0, from.1 - 7), "the new flight goes to the new cell");
        // The next retarget starts from the new flight, and so on: nothing is queued behind them.
        frame(&mut cursor, Some(end), &facts((0, 40)), now);
    }
    assert!(cursor.flight.expect("a flight").to() == (0, 40));
}

#[test]
fn a_jump_of_more_than_a_few_rows_ends_the_flight_and_shows_none() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    frame(&mut cursor, Some((0, 3)), &facts((0, 20)), t0);
    assert!(cursor.is_flying());
    assert!(!frame(&mut cursor, Some((0, 20)), &facts((glide::MOST_ROWS + 1, 20)), t0 + ms(10)), "past the rows that a flight may cross");
    assert!(!cursor.is_flying() && cursor.glide_at(t0 + ms(10)).is_none(), "the flight is over at once, and the cursor is on its cell");
    assert!(frame(&mut cursor, Some((glide::MOST_ROWS + 1, 20)), &facts((1, 20)), t0 + ms(20)), "a way back that is as many rows is a flight again");
}

#[test]
fn none_of_these_glides_and_each_ends_the_flight_that_was_on_its_way() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    type Case<'a> = (&'a str, Box<dyn Fn(&mut Facts)>);
    let cases: [Case<'_>; 4] = [
        ("an outline that stands still (the pane has not the keyboard)", Box::new(|facts| facts.hollow = true)),
        ("the pane has not the keyboard", Box::new(|facts| facts.keyboard_here = false)),
        ("the window is not in front", Box::new(|facts| facts.in_front = false)),
        ("a program's own screen", Box::new(|facts| facts.own_screen = true)),
    ];
    for (what, say) in cases {
        let mut cursor = gliding();
        frame(&mut cursor, Some((0, 3)), &facts((0, 4)), t0);
        assert!(cursor.is_flying(), "{what}: a flight begins on an ordinary frame");
        let mut told = facts((0, 5));
        say(&mut told);
        assert!(!frame(&mut cursor, Some((0, 4)), &told, t0 + ms(10)), "{what}: no flight");
        assert!(!cursor.is_flying(), "{what}: and the one that was on its way is ended");
        assert!(cursor.glide_at(t0 + ms(10)).is_none());
    }
    let mut off = Cursor::default();
    assert!(!frame(&mut off, Some((0, 3)), &facts((0, 4)), t0), "the key is off");
    assert!(!off.is_flying() && off.glide_at(t0).is_none());
}

#[test]
fn a_screen_that_was_redrawn_shows_no_glide_in_its_first_frame_and_the_next_move_glides() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    frame(&mut cursor, None, &facts((0, 3)), t0);
    // The pane is scrolled back by three rows: the cursor is three rows lower on the pane, and that is its text moving.
    let scrolled = Facts { scrolled: 3, ..facts((2, 3)) };
    assert!(!frame(&mut cursor, Some((0, 3)), &scrolled, t0 + ms(10)), "a scroll is no move of the cursor");
    // The pane stays where it is, and the next move is the cursor's own.
    assert!(frame(&mut cursor, Some((2, 3)), &Facts { scrolled: 3, ..facts((2, 4)) }, t0 + ms(20)));
    // The program comes to a screen of its own and leaves it again: the frame of each is a redraw and glides nowhere, and the one after the leaving glides.
    let own = Facts { own_screen: true, ..facts((0, 0)) };
    assert!(!frame(&mut cursor, Some((2, 4)), &own, t0 + ms(30)));
    let back = facts((2, 4));
    assert!(!frame(&mut cursor, Some((0, 0)), &back, t0 + ms(40)), "the frame that the program leaves its screen in");
    assert!(frame(&mut cursor, Some((2, 4)), &facts((2, 5)), t0 + ms(50)));
}

#[test]
fn the_cursor_that_is_not_drawn_the_grid_that_changed_size_and_the_key_turned_off_each_end_the_flight() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    frame(&mut cursor, Some((0, 3)), &facts((0, 30)), t0);
    cursor.idle();
    assert!(!cursor.is_flying(), "a cursor that the program hid");
    frame(&mut cursor, Some((0, 3)), &facts((0, 30)), t0);
    cursor.text_moved();
    assert!(!cursor.is_flying(), "a grid that took another size: its text moved and the cursor with it");
    frame(&mut cursor, Some((0, 3)), &facts((0, 30)), t0);
    cursor.keys.glide = false;
    assert!(cursor.glide_at(t0 + ms(5)).is_none(), "the key turned off takes it from the very next frame that is drawn");
    assert_eq!(cursor.flight_wait(t0 + ms(5)), None);
    assert!(!cursor.is_flying(), "and lets the flight go");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_nothing_glides(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    without_motion(cx, |_| {
        let t0 = Instant::now();
        let mut cursor = gliding();
        assert!(!frame(&mut cursor, Some((0, 3)), &facts((0, 4)), t0), "the system asked for less motion");
        assert!(!cursor.is_flying() && cursor.glide_at(t0).is_none());
    });
}

#[test]
fn a_cursor_at_rest_asks_for_no_frame_and_one_on_a_flight_asks_for_the_step_that_comes() {
    let _guard = crate::probe::lock_window();
    let t0 = Instant::now();
    let mut cursor = gliding();
    assert_eq!(cursor.flight_wait(t0), None, "no flight, no frame");
    frame(&mut cursor, Some((0, 3)), &facts((0, 4)), t0);
    assert_eq!(cursor.flight_wait(t0), Some(FRAME));
    assert_eq!(cursor.flight_wait(t0 + ms(5)), Some(ms(11)), "to the step, which the beginning of the flight fixes");
    assert_eq!(cursor.flight_wait(t0 + glide::LONGEST + ms(1)), None, "and none when its time has gone");
    assert!(!cursor.is_flying(), "a flight that asks for nothing more is let go");
}
