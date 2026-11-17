//! The buttons of a block of code come with the pointer on the block or the keyboard on them (the owner's A959, `P6`; Cursor's block): the language and the length stay in the head, and `Run`
//! and the copy are in the layout and in the Tab order all the time, but their pictures are drawn only while the pointer is on the block, the keyboard is on one of them, or a copy that was
//! done shows its check (a check in green, for a moment, in place of the copy sign). A block with no language, nothing to run and no length to say has no head at all: it is its lines, and
//! the copy stands in its corner. A window of GPUI's test platform with a stand-in conversation; no agent runs.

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

/// What GPUI says of the word `Run` of block `id`: `Some(drawn)`.
fn run_word(cx: &mut TestAppContext, handle: AnyWindowHandle, id: usize) -> Option<bool> {
    cx.update_window(handle, |_, window, _| window.try_find(("code-run-word", id)).map(|part| part.visible())).expect("the window is open")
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
    assert_eq!(run_word(cx, handle, id), Some(false), "and neither is the word Run");
    assert!(boxes.contains_key(&format!("chat-block-run-{id}")), "but Run keeps its box and its place: it is what the pointer finds and the keyboard reaches");

    // The pointer is on the lines of the block, not on the buttons: they come with the block.
    let (x, y) = middle(boxes[&format!("chat-block-lines-{id}")]);
    move_to(cx, handle, x, y);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(true), "with the pointer on the block the copy sign is drawn");
    assert_eq!(run_word(cx, handle, id), Some(true), "and so is Run");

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
        assert_eq!(run_word(cx, handle, id), Some(true), "and so is the word Run, with the pointer away");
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

#[gpui_kit::test]
fn a_block_that_has_nothing_to_say_in_a_head_is_its_lines_with_the_copy_in_its_corner(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("", "ls\n"));
    let boxes = drawn(cx, handle);
    let (id, copy) = block_of(&boxes);
    let block = boxes[&format!("chat-code-{id}")];
    let (copy_box, lines) = (boxes[&copy], boxes[&format!("chat-block-lines-{id}")]);
    assert!(!boxes.contains_key(&format!("chat-block-length-{id}")) && !boxes.contains_key(&format!("chat-block-run-{id}")), "no length and no Run: {:?}", names_with(&boxes, "chat-block-"));
    assert!(lines.1 - block.1 < 10.0, "the lines begin at the top of the card, with no head of 28 points over them: {lines:?} in {block:?}");
    assert!(copy_box.1 >= block.1 && copy_box.1 + copy_box.3 <= block.1 + 32.0, "the copy is in the top corner: {copy_box:?} in {block:?}");
    assert!(copy_box.0 + copy_box.2 <= block.0 + block.2 + 0.5 && copy_box.0 + copy_box.2 >= block.0 + block.2 - 12.0, "at the right: {copy_box:?} in {block:?}");
    assert!((copy_box.2 - 24.0).abs() < 0.5 && (copy_box.3 - 24.0).abs() < 0.5, "an icon button of 24 points: {copy_box:?}");
    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(false), "at rest its sign is not drawn");
    let (x, y) = middle(lines);
    move_to(cx, handle, x, y);
    settle(cx, handle);
    assert_eq!(copy_picture(cx, handle, id), Some(true), "with the pointer on the block it is");
}

#[gpui_kit::test]
fn a_block_that_has_a_language_keeps_its_head_with_the_copy_at_its_right(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("rust", "fn main() {}\n"));
    let boxes = drawn(cx, handle);
    let (id, copy) = block_of(&boxes);
    let (block, lines, copy_box) = (boxes[&format!("chat-code-{id}")], boxes[&format!("chat-block-lines-{id}")], boxes[&copy]);
    assert!(lines.1 - block.1 >= 28.0, "the head of 28 points is over the lines: {lines:?} in {block:?}");
    assert!(copy_box.1 + copy_box.3 <= block.1 + 29.0, "and the copy is in it, at the right: {copy_box:?} in {block:?}");
}

#[gpui_kit::test]
fn a_long_block_with_no_language_keeps_a_head_for_its_length(cx: &mut TestAppContext) {
    let long: String = (0..30).map(|at| format!("let line_{at} = {at};\n")).collect();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread("", &long));
    let boxes = drawn(cx, handle);
    let (id, _) = block_of(&boxes);
    assert!(boxes.contains_key(&format!("chat-block-length-{id}")), "a long block with no language says its length in a head: {:?}", names_with(&boxes, "chat-block-"));
}
