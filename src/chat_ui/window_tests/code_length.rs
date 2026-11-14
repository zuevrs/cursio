//! The head of a block of code in the Thread: the language on the left, and from twelve lines the length after it (`rust 41 lines`), then the copy sign
//! at the right edge. A short block has the head it had, and a block with no language says its length alone. No agent runs.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::How;

/// An answer that is one block of `lines` short lines in `lang` (the fence has no language where it is empty).
fn thread(lines: usize, lang: &str) -> Vec<Event> {
    let body: String = (0..lines).map(|at| format!("let line_{at} = {at};\n")).collect();
    vec![
        Event::User { text: "show it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here it is:\n\n```{lang}\n{body}```\n"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// A box as left, top, width, height.
type Box4 = (f32, f32, f32, f32);

/// The boxes of the one block that is drawn: its head's length (when it has one), its copy sign and the block.
fn head_of(boxes: &Boxes) -> (Option<Box4>, Box4, Box4) {
    let lines = names_with(boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 1, "one block of code: {:?}", names_with(boxes, "chat-"));
    let id = lines[0].trim_start_matches("chat-block-lines-").to_string();
    let lengths = names_with(boxes, "chat-block-length-");
    assert!(lengths.len() <= 1 && lengths.iter().all(|name| name == &format!("chat-block-length-{id}")), "at most the length of this block: {lengths:?}");
    let copy = names_with(boxes, "chat-code-copy-");
    assert_eq!(copy.len(), 1, "one copy sign: {copy:?}");
    let block = *boxes.get(&format!("chat-code-{id}")).unwrap_or_else(|| panic!("the block is drawn: {:?}", names_with(boxes, "chat-code")));
    (lengths.first().map(|name| boxes[name]), boxes[&copy[0]], block)
}

#[gpui_kit::test]
fn a_block_of_forty_one_lines_says_so_in_its_head_after_the_language_and_before_the_copy_sign(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(41, "rust"));
    for width in [860.0f32, 420.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let (length, copy, block) = head_of(&boxes);
        let length = length.unwrap_or_else(|| panic!("the head says the length at {width}px: {:?}", names_with(&boxes, "chat-block-")));
        let head_top = block.1;
        assert!(length.1 >= head_top && length.1 + length.3 <= head_top + 28.5, "in the head of 28 points at {width}px: {length:?} in the block {block:?}");
        assert!(length.0 >= block.0 + 12.0 - 0.5, "after the 12 points that the head has at its left at {width}px: {length:?}");
        assert!(length.0 + length.2 <= copy.0 + 0.5, "before the copy sign, not over it, at {width}px: {length:?} and {copy:?}");
        assert!(copy.0 + copy.2 <= block.0 + block.2 + 0.5, "and the copy sign is still inside the block at {width}px: {copy:?} in {block:?}");
    }
}

#[gpui_kit::test]
fn a_block_of_twelve_lines_says_its_length(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(12, "rust"));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    assert!(head_of(&boxes).0.is_some(), "twelve lines: the head says the length: {:?}", names_with(&boxes, "chat-block-"));
}

#[gpui_kit::test]
fn a_block_of_eleven_lines_has_the_head_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(11, "rust"));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    assert!(head_of(&boxes).0.is_none(), "eleven lines: nothing is added to the head: {:?}", names_with(&boxes, "chat-block-"));
}

#[gpui_kit::test]
fn a_block_with_no_language_says_its_length_alone_at_the_left_of_its_head(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(30, ""));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    let (length, _copy, block) = head_of(&boxes);
    let length = length.unwrap_or_else(|| panic!("the head says the length: {:?}", names_with(&boxes, "chat-block-")));
    assert!((length.0 - (block.0 + 1.0 + 12.0)).abs() < 1.5, "with no language before it, the length stands where the language would: {length:?} in {block:?}");
}
