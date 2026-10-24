//! The presses that reach the buttons of a row of the Sessions panel, through the real input path (the third audit's S3-1: two quick
//! presses on Archive archived two sessions, because the first took its row out and the second landed on the row that slid under it).

use super::session_archive_tests::{mark_of, panel, past, point_at, settle};
use super::*;
use crate::workspace::popover_kit::{click_at, spots};
use gpui_kit::{Entity, TestAppContext};

/// What the ids of the sessions of one test carry, so that no earlier run has marked them. The marks that a press on Archive leaves are saved in
/// the folder that `config::data_dir()` names, which in `cargo test` is `cursio-test-home-<process id>`. Until b138 nothing emptied it: process ids
/// come round, so a process that was given the id of an earlier one read what that one saved. With a fixed id such as `quick-2` already archived,
/// the second press was said to have "archived the next session" (and `session-earlier-1` was not drawn at all) on a build that had not changed.
/// The first use of a process empties the folder now, so a stale mark cannot come from an earlier process; these ids stay, at no cost.
fn this_run() -> u64 {
    session_marks::now_ms()
}

/// The stamp that a press on Archive left (when the rows moved, and where the pointer was), put an hour on: the frames of a build at opt-level 0 take
/// longer than the hold, and what is checked is the rule and not the speed of the machine. Gives where the pointer was.
fn keep_the_hold(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    view.read_with(cx, |ws, _| {
        let card = &ws.files.card;
        let (_, at) = card.rows_moved.get().expect("a press on Archive stamps the moment the rows moved");
        card.rows_moved.set(Some((crate::widgets::now() + Duration::from_secs(3600), at)));
        at
    })
}

#[test]
fn the_buttons_are_held_back_until_the_hand_has_moved_or_rested() {
    let soon = Duration::from_millis(100);
    assert!(session_buttons::held(soon, 0.0), "the second press of a double click, on the same spot");
    assert!(session_buttons::held(soon, 2.0), "a point or two off is the same hand: it does not hold still to the point");
    assert!(!session_buttons::held(soon, 30.0), "a hand that has moved to another button means the press");
    assert!(!session_buttons::held(session_buttons::HOLD, 0.0), "a hand that has rested is meant");
    assert!(session_buttons::held(session_buttons::HOLD - Duration::from_millis(1), 0.0));
}

#[gpui_kit::test]
fn two_quick_presses_on_archive_archive_one_session_and_not_two(cx: &mut TestAppContext) {
    let run = this_run();
    let list = vec![
        past(&format!("quick-{run}-1"), "Fix the loader", 60),
        past(&format!("quick-{run}-2"), "Write the changelog", 120),
        past(&format!("quick-{run}-3"), "Tune the build", 180),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let (x, y) = crate::probe::centre("session-archive-0").expect("the button of the pointed row is drawn");
    let at_rest = calm::title_room(244.0, calm::SLOT, 0.0);

    // The hand presses twice on the one spot, a few milliseconds apart: the first archives the row, and the second lands on the row that
    // slid under the pointer.
    click_at(cx, handle, x, y);
    let stamped = keep_the_hold(cx, &view);
    assert!((stamped.0 - x).abs() < 1.0 && (stamped.1 - y).abs() < 1.0, "the stamp has the spot of the press: {stamped:?} for {x},{y}");
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "the first press archived its row");
    assert!(mark_of(cx, &view, &list[1]).is_none(), "the second press came too soon to be meant, and archived the next session");
    // It was taken and not let through to the row, where a click goes back to the session (after the wait for a second click).
    assert!(view.read_with(cx, |ws, _| ws.files.card.pending.is_none()), "the second press fell through to the row under it");
    // The row that slid under the pointer wears no buttons yet: no cover lies over its title, which has the room that its time leaves it.
    let held = spots(cx, handle, "session-");
    let kept = held["session-title-0"][2];
    assert!((kept - at_rest).abs() < 0.5, "the buttons are held back, so the title has {kept} and not less than the {at_rest} of the row at rest");
    assert!(!held.contains_key("session-cover-0"), "the buttons are held back, so no cover lies over the title");

    // The hand has rested: the buttons are back (the cover lies over the end of the title, which keeps its room: the cover of the
    // build4_left_sidebar took the place of the slot that grew), and the same press is meant.
    crate::widgets::advance_clock(Duration::from_secs(3600) + session_buttons::HOLD + Duration::from_millis(50));
    spots(cx, handle, "session-");
    let back = spots(cx, handle, "session-");
    let (title, cover) = (back["session-title-0"], back["session-cover-0"]);
    let over = title[0] + title[2] - cover[0];
    assert!(over > 19.0, "the buttons are back after the hold: the cover begins at {} and the title ends at {}, it lies over {over}", cover[0], title[0] + title[2]);
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[1]).is_some_and(|mark| mark.hidden), "a press after the hold archives the next one");
    assert!(mark_of(cx, &view, &list[2]).is_none(), "and only that one");
}

#[gpui_kit::test]
fn a_hand_that_has_moved_on_means_its_next_press(cx: &mut TestAppContext) {
    let run = this_run();
    let list = vec![
        past(&format!("moved-{run}-1"), "Fix the loader", 60),
        past(&format!("moved-{run}-2"), "Write the changelog", 120),
        past(&format!("moved-{run}-3"), "Tune the build", 180),
    ];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let (x, y) = crate::probe::centre("session-archive-0").expect("the button of the pointed row is drawn");
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden));
    // Held for good, so that only the hand's own move can let it go.
    keep_the_hold(cx, &view);

    // The pointer goes over the other row and comes back to the button: it was not holding still, so the press is a new one.
    point_at(cx, handle, "session-earlier-1");
    point_at(cx, handle, "session-earlier-0");
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[1]).is_some_and(|mark| mark.hidden), "a press after the hand moved is meant, at once");
}
