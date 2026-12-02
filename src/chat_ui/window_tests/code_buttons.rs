//! The buttons of a block of code come with the pointer on the block or the keyboard on them (the owner's A959, `P6`; Cursor's block): `Run` and the copy are two icon buttons in a pill on the block's
//! top edge, in the layout and in the Tab order all the time, but their pictures are drawn only while the pointer is on the block, the keyboard is on one of them, or a copy that was
//! done shows its check (a check in green, for a moment, in place of the copy sign). A bare fence has no head; one that names a language or a file has one row for the name. A window of GPUI's test
//! platform with a stand-in conversation; no agent runs.

use super::edit_and_revert::Boxes;
use super::message_time::{middle, move_to, pass, settle};
use super::*;
use crate::chat::How;
use gpui_kit::ElementId;
use std::sync::Arc;

/// An answer that is one block in `lang` with `body` in it.
fn thread(lang: &str, body: &str) -> Vec<Event> {
    vec![
        Event::User { text: "how do I build it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Run this:\n\n```{lang}\n{body}```\n"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap()
}

/// The id of the one block that is drawn and the row of its answer, as the names of its parts say them.
fn block_of(boxes: &Boxes) -> (usize, String) {
    let lines = names_with(boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 1, "one block of code: {:?}", names_with(boxes, "chat-"));
    let id = lines[0].trim_start_matches("chat-block-lines-").parse().expect("a block is known by a number");
    let copy = names_with(boxes, "chat-code-copy-");
    assert_eq!(copy.len(), 1, "one copy: {copy:?}");
    (id, copy[0].clone())
}

/// What GPUI says of the picture of the copy button of block `id`: `Some(drawn)`, or none where the button has no group to wait for and so keeps its picture.
fn copy_picture(cx: &mut TestAppContext, handle: AnyWindowHandle, id: usize) -> Option<bool> {
    let picture = ElementId::NamedChild(Arc::new(ElementId::from(("code-copy", id))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(picture).map(|part| part.visible())).expect("the window is open")
}

/// What GPUI says of the picture of the Run button of block `id`: `Some(drawn)`.
fn run_word(cx: &mut TestAppContext, handle: AnyWindowHandle, id: usize) -> Option<bool> {
    let picture = ElementId::NamedChild(Arc::new(ElementId::from(("code-run", id))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(picture).map(|part| part.visible())).expect("the window is open")
}

fn drawn_now(shown: Option<bool>) -> bool {
    shown.unwrap_or(true)
}

#[gpui_kit::test]
fn the_copy_and_run_of_a_block_wait_for_the_pointer_on_the_block_and_come_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("sh", "ls\necho all done\n"));
    let boxes = drawn(cx, handle);
    let (id, _) = block_of(&boxes);
    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(false), "at rest the copy sign is not drawn");
    assert_eq!(run_word(cx, handle, id), Some(false), "and neither is the Run sign");
    assert!(boxes.contains_key(&format!("chat-block-run-{id}")), "but Run keeps its box and its place: it is what the pointer finds and the keyboard reaches");

    // The pointer is on the lines of the block, not on the buttons: they come with the block.
    let (x, y) = middle(boxes[&format!("chat-block-lines-{id}")]);
    move_to(cx, handle, x, y);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(true), "with the pointer on the block the copy sign is drawn");
    assert_eq!(run_word(cx, handle, id), Some(true), "and so is the Run sign");

    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!((copy_picture(cx, handle, id), run_word(cx, handle, id)), (Some(false), Some(false)), "the pointer goes and they go");
}

#[gpui_kit::test]
fn the_keyboard_on_the_copy_or_on_run_shows_both_without_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("sh", "ls\necho all done\n"));
    let boxes = drawn(cx, handle);
    let (id, _) = block_of(&boxes);
    move_to(cx, handle, 2.0, 2.0);
    for stop in [format!("code-copy-{id}"), format!("code-run-{id}")] {
        let held = cx.update(|cx| view.read(cx).stop_handle(&stop, cx));
        cx.update_window(handle, |_, window, cx| window.focus(&held, cx)).unwrap();
        settle(cx, handle);
        assert!(drawn_now(copy_picture(cx, handle, id)), "the keyboard is on {stop}: the copy sign is drawn");
        assert!(drawn_now(run_word(cx, handle, id)), "and so is the Run sign, with the pointer away");
        assert_eq!(cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap().as_deref(), Some(stop.as_str()), "{stop} is the stop that has the keyboard");
        cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
        settle(cx, handle);
        assert_eq!((copy_picture(cx, handle, id), run_word(cx, handle, id)), (Some(false), Some(false)), "the keyboard goes and they go");
    }
}

#[gpui_kit::test]
fn a_copy_that_was_done_is_a_green_check_for_a_moment_and_the_text_is_on_the_clipboard(cx: &mut TestAppContext) {
    let body = "ls\necho all done\n";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("sh", body));
    let boxes = drawn(cx, handle);
    let (id, copy) = block_of(&boxes);
    let theme = cx.update(|cx| view.read(cx).theme);
    move_to(cx, handle, 2.0, 2.0);
    crate::controls::forget_pictures();
    settle(cx, handle);
    let up = crate::controls::pictures_drawn();
    let (ink, _) = up.get(&format!("code-copy-{id}")).copied().unwrap_or_else(|| panic!("the copy is an icon button: {:?}", up.keys().collect::<Vec<_>>()));
    assert_ne!(ink, super::super::code_blocks::green(theme), "the copy sign is not green before a copy");

    cx.update_window(handle, |_, window, cx| click_on(window, cx, &copy)).unwrap();
    move_to(cx, handle, 2.0, 2.0);
    crate::controls::forget_pictures();
    settle(cx, handle);
    let done = crate::controls::pictures_drawn();
    let (ink, _) = done.get(&format!("code-copy-{id}")).copied().expect("the button is drawn");
    assert_eq!(ink, super::super::code_blocks::green(theme), "a copy that was done is a check in the green of a change that was made");
    assert!(drawn_now(copy_picture(cx, handle, id)), "and it stays in sight with the pointer away, for its moment");
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(body.trim_end()), "the block is on the clipboard, as it is written (the parser drops the last line break)");

    pass(cx, handle, &view, 2_500);
    crate::controls::forget_pictures();
    settle(cx, handle);
    let after = crate::controls::pictures_drawn();
    let (ink, _) = after.get(&format!("code-copy-{id}")).copied().expect("the button is drawn");
    assert_ne!(ink, super::super::code_blocks::green(theme), "the check goes when its moment is over");
    assert_eq!(copy_picture(cx, handle, id), Some(false), "and the copy sign waits for the pointer again");
}

/// A block of any fence has the copy that waits for the pointer on the block and no length in a head (the numbers say how long it is). A bare fence has no head at all, so the first line of the
/// code is at the top of the card; one that names a language or a file has the one row for the name (`chat-code-name-ID`) over its lines and no more than that.
fn has_the_copy_that_waits(cx: &mut TestAppContext, lang: &str, body: &str, named: bool) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(lang, body));
    let boxes = drawn(cx, handle);
    let (id, _) = block_of(&boxes);
    let (block, lines) = (boxes[&format!("chat-code-{id}")], boxes[&format!("chat-block-lines-{id}")]);
    assert!(!boxes.contains_key(&format!("chat-block-length-{id}")), "no length in a head: {:?}", names_with(&boxes, "chat-block-"));
    let name = boxes.get(&format!("chat-code-name-{id}")).copied();
    assert_eq!(name.is_some(), named, "the row for the name is there for a fence that names something, and for no other: {:?}", names_with(&boxes, "chat-code-"));
    match name {
        // The lines begin under the row, which is the top of the card to the edge and its own height (no second row, no length).
        Some(name) => assert!(lines.1 - (name.1 + name.3) < 10.0, "the lines begin under the row of the name and nothing else: {lines:?} under {name:?}"),
        None => assert!(lines.1 - block.1 < 10.0, "the lines begin at the top of the card, with no head over them: {lines:?} in {block:?}"),
    }
    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(false), "at rest its sign is not drawn");
    let (x, y) = middle(lines);
    move_to(cx, handle, x, y);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(true), "with the pointer on the block it is");
}

#[gpui_kit::test]
fn a_block_with_no_language_has_no_head_and_its_copy_waits_for_the_pointer(cx: &mut TestAppContext) {
    has_the_copy_that_waits(cx, "", "ls\n", false);
}

#[gpui_kit::test]
fn a_block_with_a_language_has_one_row_for_the_name_and_its_copy_waits_for_the_pointer(cx: &mut TestAppContext) {
    has_the_copy_that_waits(cx, "rust", "fn main() {}\n", true);
}

#[gpui_kit::test]
fn a_block_that_names_a_file_has_its_address_for_the_name(cx: &mut TestAppContext) {
    has_the_copy_that_waits(cx, "file:///work/project/README.md", "# Project\n", true);
}

/// Twelve lines are long enough for two figures in the gutter and short enough to stand whole in the window, so that the pill on the top edge is in sight (a block that is taller than the window
/// is scrolled with its top edge out of it, and a picture out of the window is not drawn).
#[gpui_kit::test]
fn a_long_block_has_no_head_for_its_length_and_its_copy_waits_for_the_pointer(cx: &mut TestAppContext) {
    let long: String = (0..12).map(|at| format!("let line_{at} = {at};\n")).collect();
    has_the_copy_that_waits(cx, "", &long, false);
}
