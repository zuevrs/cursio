//! The row of an agent whose list is still being read (`running_reading_row`) is a loading row (b3707; Cursor draws a grey bar where the title of an agent that has none yet goes):
//! a bar stands in the row where the words stood, while the question is out, and goes with the row when the agent has answered. What the bar looks like (its height, its corner,
//! its grey) is the look's and is pinned by nothing here.

use super::super::running_group::SLOW;
use super::super::running_group::stand::{self, Stand};
use super::session_archive_tests::{panel, settle};
use super::*;
use crate::sessions::{Product, Reading};
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The frames that put the questions, and the answers that need no time at all.
fn heard(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    settle(cx, handle);
    cx.run_until_parked();
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_row_of_an_agent_that_has_not_answered_has_a_bar_where_its_words_stood_and_the_bar_goes_when_it_answers(cx: &mut TestAppContext) {
    let slow = Stand::new(Duration::from_secs(4), Reading::Said(Vec::new()));
    let _readers = stand::install(vec![
        (Product::Claude, sessions::Way::Files, Stand::new(Duration::ZERO, Reading::Absent)),
        (Product::Codex, sessions::Way::Files, Stand::new(Duration::ZERO, Reading::Absent)),
        (Product::Cursor, sessions::Way::Command, slow),
    ]);
    let (_guard, handle, _view) = panel(cx, 244.0, Vec::new());
    heard(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-bar-").is_empty(), "an agent that has been asked for less than {SLOW:?} has no row and so no bar");
    cx.executor().advance_clock(SLOW + Duration::from_millis(10));
    cx.run_until_parked();
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "sessions-running-reading-"), ["sessions-running-reading-0"], "its row is there");
    assert_eq!(drawn(cx, handle, "sessions-running-bar-"), ["sessions-running-bar-0"], "and it has one bar, the one of that row");
    let held = spots(cx, handle, "sessions-running-");
    let (row, bar) = (held["sessions-running-reading-0"], held["sessions-running-bar-0"]);
    assert!(bar[0] >= row[0] && bar[0] + bar[2] <= row[0] + row[2], "the bar is inside the row across: {bar:?} in {row:?}");
    assert!(bar[1] >= row[1] && bar[1] + bar[3] <= row[1] + row[3], "and along: {bar:?} in {row:?}");
    assert!(bar[3] < row[3], "a bar is a line under the height of the row that it stands in: {bar:?} in {row:?}");
    // The agent answers: its own rows take the place of the row that waited, and the bar goes with it.
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-running-reading-").is_empty(), "the row is gone when the agent has answered");
    assert!(drawn(cx, handle, "sessions-running-bar-").is_empty(), "and a bar that stood for the words is gone with it");
}
