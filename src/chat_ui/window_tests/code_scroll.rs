//! A line of code that is longer than the pane (`build215_thread_content_polish`, 4.1): the block stays the width of the pane and the line goes on past its
//! edge, and a wheel or a swipe along it moves the lines, as it moves a table. The lines of a block were drawn in a box that gave its child the width of the
//! pane, so a long line was cut at the edge with nothing to move. No agent runs.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::How;

/// An answer that is one block of code of `lines` lines, one of which is `long` letters wide.
fn thread(lines: usize, long: usize) -> Vec<Event> {
    let body: String = (0..lines).map(|at| if at == 1 { format!("let long = \"{}\";\n", "x".repeat(long)) } else { format!("let short_{at} = {at};\n") }).collect();
    vec![
        Event::User { text: "show it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here it is:\n\n```rust\n{body}```\n"), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// The wheel turned along the line, as a swipe of two fingers does: negative goes to the right.
fn wheel_along(window: &mut Window, cx: &mut App, at: (f32, f32), by: f32) {
    let wheel = gpui_kit::PlatformInput::ScrollWheel(gpui_kit::ScrollWheelEvent {
        position: gpui_kit::point(px(at.0), px(at.1)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(by), px(0.0))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
    });
    window.dispatch_event(wheel, cx);
}

/// The block of code that is drawn and the box of its lines.
fn block_and_lines(boxes: &Boxes) -> ((f32, f32, f32, f32), (f32, f32, f32, f32)) {
    let lines = names_with(boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 1, "one block of code: {:?}", names_with(boxes, "chat-"));
    let id = lines[0].trim_start_matches("chat-block-lines-").to_string();
    let block = *boxes.get(&format!("chat-code-{id}")).unwrap_or_else(|| panic!("the block chat-code-{id} is drawn: {:?}", names_with(boxes, "chat-code")));
    (block, boxes[&lines[0]])
}

#[gpui_kit::test]
fn a_line_longer_than_the_pane_goes_on_past_its_edge_and_a_swipe_along_it_moves_the_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(6, 400));
    for width in [860.0f32, 420.0] {
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let (block, lines) = block_and_lines(&boxes);
        let when = format!("at {width}px");
        assert!(block.0 + block.2 <= width + 0.5, "the block is the pane's width at most {when}: {block:?}");
        assert!(lines.2 > block.2 + 100.0, "the lines are as wide as the longest of them, which is wider than the block {when}: lines {lines:?}, block {block:?}");
        let middle = (block.0 + block.2 / 2.0, block.1 + block.3 / 2.0);
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, -150.0)).unwrap();
        let moved = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        let (_, after) = block_and_lines(&moved);
        assert!(after.0 < lines.0 - 100.0, "the swipe moved the lines to the left {when}: {lines:?} then {after:?}");
        // As far as the end of the longest line and no farther, and back again.
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, -100_000.0)).unwrap();
        let end = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        let (block_end, at_end) = block_and_lines(&end);
        assert!(at_end.0 + at_end.2 >= block_end.0 + block_end.2 - 0.5, "the end of the longest line is not scrolled past the block's edge {when}: {at_end:?} in {block_end:?}");
        assert!(at_end.0 + at_end.2 <= block_end.0 + block_end.2 + 1.5, "and the block is not scrolled into empty room {when}: {at_end:?} in {block_end:?}");
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, 100_000.0)).unwrap();
        let back = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        let (_, home) = block_and_lines(&back);
        assert!((home.0 - lines.0).abs() < 1.0, "and back to where it began {when}: {home:?} and {lines:?}");
    }
}

#[gpui_kit::test]
fn a_block_whose_lines_all_fit_has_nothing_to_move(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(4, 20));
    let fits = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    let (block, lines) = block_and_lines(&fits);
    assert!((lines.2 - block.2).abs() < 1.0, "lines that fit are as wide as the block: {lines:?} in {block:?}");
    let middle = (block.0 + block.2 / 2.0, block.1 + block.3 / 2.0);
    cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, -200.0)).unwrap();
    let after = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!((block_and_lines(&after).1.0 - lines.0).abs() < 0.5, "nothing moves where nothing is cut");
}

#[gpui_kit::test]
fn a_line_of_five_thousand_letters_is_still_one_block_of_the_pane_s_width(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(6, 5_000));
    let wide = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 420.0)).unwrap();
    let (block, lines) = block_and_lines(&wide);
    assert!(lines.2 > 5_000.0, "a line of five thousand letters is wider than five thousand points: {lines:?}");
    assert!(block.0 + block.2 <= 420.5 && block.3 < 400.0, "and the block is still the pane's width and a few lines tall: {block:?}");
}
