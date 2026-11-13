//! The line that the first Task says under its field (`isolation::COPY_NOTE`) in a pane that is low. It hangs from the foot of the field's block and takes no
//! room of its own, as the starters do (`new_room_starters.rs`), so in a pane with less room under the field than its lines need it ran past the pane's foot,
//! where nothing scrolls: the layout hunt found it 6 points outside an 800 x 290 window and over the foot of its card (the pane there is 470 x 190). It gives way as the
//! starters do: where the room under the block is less than its lines need it is not drawn (the starters stand in its place if they have the room), and the field,
//! the row over it and the pane stay as they were; where the pane has the room it is as it was. The window of these tests is the Thread alone (no head over
//! it), so the "pane" is the window and its foot is the window's.

use super::edit_and_revert::Boxes;
use super::isolation_chip::{a_project, drawn, thread_with};
use super::*;

/// The three starters, in the order they are drawn.
const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];

/// The widths that the room is walked at: a phone's, the pane that the Changes panel leaves in an 800 point window (470), a middle pane's and a wide one's.
const WIDTHS: [f32; 4] = [320.0, 470.0, 520.0, 900.0];
/// The heights, from a pane that has hardly the field to one that has all the room there is; 190 is the pane of the window that the hunt found it in.
const HEIGHTS: [f32; 15] = [150.0, 180.0, 190.0, 210.0, 240.0, 270.0, 300.0, 330.0, 360.0, 390.0, 420.0, 450.0, 500.0, 600.0, 700.0];

/// The empty Thread of the first Task (`worktree` chosen) drawn at every width and height of the walk: the boxes of what is named in it. `says_copy` is whether
/// it is the first Task, which has the line to say.
fn walk(cx: &mut TestAppContext, says_copy: bool) -> Vec<(f32, f32, Boxes)> {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(Isolation { says_copy, ..a_project(true) }));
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

fn bottom(one: (f32, f32, f32, f32)) -> f32 {
    one.1 + one.3
}

fn standing(boxes: &Boxes) -> usize {
    CHIPS.iter().filter(|name| boxes.contains_key(**name)).count()
}

/// The names of the Thread's own controls in `boxes`, for a message that says what was drawn.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

#[gpui_kit::test]
fn the_line_of_the_first_task_stands_whole_inside_the_pane_or_is_not_drawn_and_the_field_stays_where_it_is(cx: &mut TestAppContext) {
    let with = walk(cx, true);
    let without = walk(cx, false);
    for ((width, height, boxes), (_, _, bare)) in with.iter().zip(&without) {
        match boxes.get("chat-isolation-note").copied() {
            Some(note) => {
                // Whole inside the pane, with the air under it that the starters keep (the field keeps the same from the foot), and in the place of the starters.
                assert!(note.0 >= -0.5 && note.0 + note.2 <= width + 0.5, "{width}x{height}: the line leaves the pane at its sides: {note:?}");
                assert!(bottom(note) <= height - 8.0 + 1.5, "{width}x{height}: the line ends at {} under a foot at {height}: {note:?}", bottom(note));
                assert_eq!(standing(boxes), 0, "{width}x{height}: the starters stand under the line: {:?}", names(boxes));
            }
            None => {
                // What gave way is gone as it was never there: what hangs in its place is what hangs for a Thread that has no line to say.
                for name in CHIPS {
                    assert_eq!(boxes.get(name), bare.get(name), "{width}x{height}: {name} is not where it is for a Thread with no line to say");
                }
            }
        }
        // The field, the row and the block are where they are with no line at all: what hangs takes no room, and what gives way moves nothing.
        for name in ["chat-field", "chat-state-room", "chat-new-folder", "chat-new-agent"] {
            assert_eq!(boxes.get(name), bare.get(name), "{width}x{height}: {name} moved for the line");
        }
    }
    // A pane with all the room says it, at every width (the line is two lines in a narrow pane and one in a wide one).
    for (width, height, boxes) in &with {
        if *height >= 600.0 {
            assert!(boxes.contains_key("chat-isolation-note"), "{width}x{height} has the room for the line: {:?}", names(boxes));
        }
    }
    // The pane of the 800 x 290 window with the Changes panel open (470 x 190) has no room for it, and nothing leaves it.
    let (_, _, hunt) = with.iter().find(|(width, height, _)| *width == 470.0 && *height == 190.0).expect("the walk has the pane of the hunt");
    assert!(!hunt.contains_key("chat-isolation-note"), "the pane of the hunt has no room for the line: {:?}", names(hunt));
}

#[gpui_kit::test]
fn a_pane_that_grows_gets_the_line_once_and_keeps_it(cx: &mut TestAppContext) {
    let with = walk(cx, true);
    for width in WIDTHS {
        let flags: Vec<bool> = with.iter().filter(|(w, _, _)| *w == width).map(|(_, _, boxes)| boxes.contains_key("chat-isolation-note")).collect();
        let first = flags.iter().position(|stand| *stand);
        assert!(first.is_some(), "{width} wide: some of the heights hold the line: {flags:?}");
        assert!(flags[first.unwrap()..].iter().all(|stand| *stand), "{width} wide: a taller pane took it back: {flags:?}");
        assert!(!flags[0], "{width} wide: the lowest pane has no room for it: {flags:?}");
    }
}

/// The room is asked how many lines the note takes before the note is drawn (`isolation::note_lines`), so what it works out has to be what the layout then draws, at the
/// widths of a narrow pane (three lines), a middle one (two) and a wide one (one), and the line is as high as the room reckons it.
#[gpui_kit::test]
fn the_lines_that_the_room_works_out_for_the_note_are_the_lines_it_is_drawn_in(cx: &mut TestAppContext) {
    use crate::chat_ui::isolation::{note_lines, NOTE_LINE};
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(Isolation { says_copy: true, ..a_project(true) }));
    let mut seen = std::collections::BTreeSet::new();
    for width in [260.0, 320.0, 400.0, 470.0, 520.0, 640.0, 760.0, 900.0] {
        let (note, room) = cx.update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, width, 700.0);
            (boxes.get("chat-isolation-note").copied(), view.read(cx).starters_room())
        }).unwrap();
        let note = note.unwrap_or_else(|| panic!("{width} wide: a pane of 700 points has the line"));
        let room = room.expect("a frame has measured the pane");
        assert!((room.line - note.2).abs() <= 0.5, "{width} wide: the room says the line is {} wide and it is drawn {} wide", room.line, note.2);
        let worked_out = cx.update_window(handle, |_, window, _| note_lines(window, room.line)).unwrap();
        assert_eq!(note.3, worked_out as f32 * NOTE_LINE, "{width} wide: the room works out {worked_out} lines of {NOTE_LINE} and the line is drawn {} high", note.3);
        seen.insert(worked_out);
    }
    assert!(seen.len() >= 2, "the widths of the walk make the line wrap in more than one way, or the test says nothing of the wrap: {seen:?}");
}
