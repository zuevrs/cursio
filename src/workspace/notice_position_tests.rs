//! Where the line that says what the window did stands (`notifications.position`, b3506; Rex Beta lets a person say where the notices of its window appear): at the foot of the
//! middle of the panes until the file says another of six places, and then where the words say, always over the panes. What is pinned is where in the panes the line stands
//! (which half, which side), never how far from an edge.

use super::sidebar_hide_tests::{edit, open_with, settle};
use super::strip_bottom_tests::{frames, panes_span, spot};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The width of the window of these tests.
const WIDTH: f32 = 1000.0;
/// How far the rounding of a layout to whole points may move an edge.
const ROUNDING: f32 = 0.6;
/// What the line says: the same words each time, so that the box of the line is the same wherever it stands.
const WORDS: &str = "Worktree removed";

/// The place the file says, taken as the window takes it when the shell has saved the pick of the row of Settings.
fn put(cx: &mut TestAppContext, workspace: &Entity<Workspace>, handle: AnyWindowHandle, word: &str) {
    let said = Config::parse(&format!("[notifications]\nposition = \"{word}\"\n")).expect("the file is well made");
    edit(cx, workspace, |ws, cx| {
        let config = Config { notifications: said.notifications.clone(), ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    // A line goes by itself once its time is up, and `settle` moves the clock: it is said again, so that there is a line to measure where the word puts it.
    edit(cx, workspace, |ws, cx| ws.tell(WORDS.to_string(), cx));
    frames(cx, handle);
}

fn middle(line: [f32; 4]) -> f32 {
    line[0] + line[2] / 2.0
}

#[gpui_kit::test]
fn the_line_stands_at_the_foot_of_the_middle_until_a_place_is_said_and_then_where_the_words_say(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = open_with(cx, WIDTH, 2, |_| {});
    edit(cx, &workspace, |ws, cx| ws.tell(WORDS.to_string(), cx));
    frames(cx, handle);
    let (top, bottom) = panes_span(cx, &workspace);
    let first = spot(cx, handle, "window-notice");
    assert!(first[1] + first[3] / 2.0 > (top + bottom) / 2.0, "the foot of the panes until a place is said: {first:?} over {top}..{bottom}");
    // Each word, each time from the one before it: the line goes to the place that the word names and not to a place relative to where it was.
    let places = [("top_right", true, 1), ("bottom_left", false, -1), ("top_center", true, 0), ("bottom_right", false, 1), ("top_left", true, -1), ("bottom_center", false, 0)];
    for (word, up, side) in places {
        put(cx, &workspace, handle, word);
        let now = spot(cx, handle, "window-notice");
        let (top, bottom) = panes_span(cx, &workspace);
        // At the foot the line has always stood a little over the strip that the panes leave under them, so it is the middle of the line that has to be over the panes.
        let height = now[1] + now[3] / 2.0;
        assert!(height >= top && height <= bottom, "{word}: the middle of the line is over the panes: {now:?} over {top}..{bottom}");
        assert!(now[0] >= 0.0 && now[0] + now[2] <= WIDTH, "{word}: and inside the window: {now:?}");
        let half = (top + bottom) / 2.0;
        if up {
            assert!(now[1] + now[3] / 2.0 < half, "{word}: in the upper half of the panes: {now:?} over {top}..{bottom}");
        } else {
            assert!(now[1] + now[3] / 2.0 > half, "{word}: in the lower half of the panes: {now:?} over {top}..{bottom}");
        }
        match side {
            0 => assert!((middle(now) - middle(first)).abs() <= ROUNDING, "{word}: in the middle, where the line always stood: {now:?} and {first:?}"),
            -1 => assert!(middle(now) < middle(first) - ROUNDING, "{word}: on the left of the middle: {now:?} and {first:?}"),
            _ => assert!(middle(now) > middle(first) + ROUNDING, "{word}: on the right of the middle: {now:?} and {first:?}"),
        }
    }
    // The last word is the place it always had: the line is where it was drawn first.
    let again = spot(cx, handle, "window-notice");
    assert!(again.iter().zip(first).all(|(now, was)| (now - was).abs() <= ROUNDING), "bottom_center is the place that the line had before there was a word: {again:?} and {first:?}");
}
