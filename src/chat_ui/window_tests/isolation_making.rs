//! The line that hangs under the field while the first message waits for the worktree (`isolation::isolation_making_view`): a spinner, what is being done, and Cancel. It hangs
//! from the foot of the field's block and takes no room of its own, as the starters and the line of the first Task do (`isolation_note.rs`), so in a pane with less room under the
//! block than it needs it ran past the pane's foot, where nothing scrolls, and its Cancel with it (b1474). It gives way as the note does: where the room under the block is less than
//! it needs it is not drawn, nothing else hangs in its place (the field is shut and the starters are not for a Thread that has said its first words), and the field, the row over it
//! and the pane stay as they were; where the pane has the room it is as it was. The window of these tests is the Thread alone (no head over it), so the "pane" is the window.

use super::edit_and_revert::Boxes;
use super::isolation_chip::{a_project, drawn, making, thread_with};
use super::*;

/// The three starters, in the order they are drawn.
const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];

/// The widths that the room is walked at: a phone's, the pane that the Changes panel leaves in an 800 point window (470), a middle pane's and a wide one's.
const WIDTHS: [f32; 4] = [320.0, 470.0, 520.0, 900.0];
/// The heights, from a pane that has hardly the field to one that has all the room there is.
const HEIGHTS: [f32; 15] = [150.0, 180.0, 190.0, 210.0, 240.0, 270.0, 300.0, 330.0, 360.0, 390.0, 420.0, 450.0, 500.0, 600.0, 700.0];
/// What a project's own setup can say while it runs: long enough to wrap in a narrow pane.
const LONG_SETUP: &str = "Running the setup: pnpm install --frozen-lockfile && pnpm run prepare && pnpm run build:schemas";

/// The empty Thread of a Task drawn at every width and height of the walk: the boxes of what is named in it.
fn walk(cx: &mut TestAppContext, isolation: Isolation) -> Vec<(f32, f32, Boxes)> {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(isolation));
    cx.update_window(handle, |_, window, cx| {
        let mut seen = Vec::new();
        for width in WIDTHS {
            for height in HEIGHTS {
                seen.push((width, height, drawn(window, cx, width, height)));
            }
        }
        seen
    })
    .unwrap()
}

fn standing(boxes: &Boxes) -> usize {
    CHIPS.iter().filter(|name| boxes.contains_key(**name)).count()
}

/// Where the line is drawn, and what is wrong with it, in words: it is whole inside the pane (with the air under it that the starters keep) and Cancel is with it or gone with a
/// Cancel that was asked.
fn faults(width: f32, height: f32, boxes: &Boxes, stopping: bool) -> Vec<String> {
    let mut found = Vec::new();
    let line = boxes.get("chat-isolation-making").copied();
    let cancel = boxes.get("chat-isolation-cancel").copied();
    if line.is_none() && cancel.is_some() {
        found.push(format!("{width}x{height}: Cancel is drawn with no line: {cancel:?}"));
    }
    if line.is_some() && cancel.is_none() != stopping {
        found.push(format!("{width}x{height}: the line has {} Cancel, and a Cancel that was {}asked", if cancel.is_some() { "a" } else { "no" }, if stopping { "" } else { "not " }));
    }
    for (name, one) in [("the line", line), ("Cancel", cancel)] {
        let Some(one) = one else { continue };
        if one.0 < -0.5 || one.0 + one.2 > width + 0.5 {
            found.push(format!("{width}x{height}: {name} leaves the pane at its sides: {one:?}"));
        }
        if one.1 + one.3 > height - 8.0 + 1.5 {
            found.push(format!("{width}x{height}: {name} ends at {} under a foot at {height}: {one:?}", one.1 + one.3));
        }
    }
    found
}

fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

/// The line, in each of its three sayings (the short words, the long words of a setup, the words of a Cancel that was asked), either stands whole inside the pane or is not
/// drawn; what is not drawn leaves nothing else in its place, and the field, the row and the block are where they are for a Thread that has no line to say.
#[gpui_kit::test]
fn the_line_of_a_worktree_in_the_making_stands_whole_inside_the_pane_with_its_cancel_or_is_not_drawn_and_the_field_stays_where_it_is(cx: &mut TestAppContext) {
    let bare = walk(cx, a_project(true));
    let mut found = Vec::new();
    for (stopping, words) in [(false, ISOLATION_MAKING), (false, LONG_SETUP), (true, STOPPING_GIT)] {
        let with = walk(cx, making(words, stopping));
        for ((width, height, boxes), (_, _, quiet)) in with.iter().zip(&bare) {
            found.extend(faults(*width, *height, boxes, stopping));
            // The starters are for a Thread that has not said anything: while the first message waits for its worktree they are not in the place of a line that gave way.
            if standing(boxes) != 0 {
                found.push(format!("{width}x{height} ({words}): the starters stand while the worktree is made: {:?}", names(boxes)));
            }
            // What hangs takes no room, and what gives way moves nothing: the field and the row are where they are with no line at all.
            for name in ["chat-field", "chat-state-room", "chat-new-folder"] {
                if boxes.get(name) != quiet.get(name) {
                    found.push(format!("{width}x{height} ({words}): {name} moved for the line: {:?} against {:?}", boxes.get(name), quiet.get(name)));
                }
            }
        }
        // A pane with all the room says it, at every width.
        for (width, height, boxes) in &with {
            if *height >= 600.0 && !boxes.contains_key("chat-isolation-making") {
                found.push(format!("{width}x{height} ({words}) has the room for the line: {:?}", names(boxes)));
            }
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// A pane that grows gets the line once and keeps it: the heights that hold it are the tall ones, at every width, and the lowest pane has no room for it.
#[gpui_kit::test]
fn a_pane_that_grows_gets_the_line_of_the_making_once_and_keeps_it(cx: &mut TestAppContext) {
    let with = walk(cx, making(ISOLATION_MAKING, false));
    for width in WIDTHS {
        let flags: Vec<bool> = with.iter().filter(|(w, _, _)| *w == width).map(|(_, _, boxes)| boxes.contains_key("chat-isolation-making")).collect();
        let first = flags.iter().position(|stand| *stand);
        assert!(first.is_some(), "{width} wide: some of the heights hold the line: {flags:?}");
        assert!(flags[first.unwrap()..].iter().all(|stand| *stand), "{width} wide: a taller pane took it back: {flags:?}");
        assert!(!flags[0], "{width} wide: the lowest pane has no room for it: {flags:?}");
    }
}

/// How wide the line is drawn for `isolation` in a pane that has the room for it, and whether Cancel stands with it.
fn line_of(cx: &mut TestAppContext, isolation: Isolation) -> (f32, bool) {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(isolation));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        (boxes.get("chat-isolation-making").map_or(0.0, |line| line.2), boxes.contains_key("chat-isolation-cancel"))
    })
    .unwrap()
}

/// The line says its seconds once the making has gone on for a few (the clock of a start, `wait_ladder::COUNT_AT`), and its Cancel stands from the first frame and stays.
#[gpui_kit::test]
fn the_line_of_a_worktree_in_the_making_says_its_seconds_once_they_are_a_few_and_keeps_its_cancel(cx: &mut TestAppContext) {
    let aged = |secs: u64| Isolation {
        making: Some(IsolationMaking { words: ISOLATION_MAKING.into(), stopping: false, age: Duration::from_secs(secs), halt: None }),
        ..a_project(true)
    };
    let (young, cancel_at_first) = line_of(cx, aged(0));
    let (old, cancel_later) = line_of(cx, aged(75));
    assert!(young > 0.0 && cancel_at_first && cancel_later, "the line and its Cancel stand from the first frame and stay: {young}, {cancel_at_first}, {cancel_later}");
    assert!(old > young, "the seconds are said once the making is old: {young} points wide, then {old}");
}
