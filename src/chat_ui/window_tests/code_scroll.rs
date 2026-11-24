//! A line of code that is longer than the pane: the block stays the width of the pane and the line goes on past its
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
    let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(at.0), px(at.1)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(by), px(0.0))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(wheel, cx);
}

/// A box as the harness reports it: left, top, width, height.
type Rect = (f32, f32, f32, f32);

/// The block of code that is drawn and the box of its lines.
fn block_and_lines(boxes: &Boxes) -> (Rect, Rect) {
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
        // Mended to the new fact (his A1083a, b4001; rule 8): the one message of this Thread keeps the strip's room at its left, which the words take one frame after the pane is measured (what a
        // frame asks of the next is done between two updates, not inside one), so the pane is drawn once before it is read, as it is in a window that stays open.
        cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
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

// ---- the soft edges over the lines of a block that go on past it ----

/// The soft edge of a block that is drawn, by the side it is on: its number is the block's.
fn edge(boxes: &Boxes, id: &str, side: &str) -> Option<(f32, f32, f32, f32)> {
    boxes.get(&format!("chat-code-fade-{id}-{side}")).copied()
}

/// The number that a block of code is known by, from the box of its lines.
fn the_block(boxes: &Boxes) -> String {
    let lines = names_with(boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 1, "one block of code: {:?}", names_with(boxes, "chat-"));
    lines[0].trim_start_matches("chat-block-lines-").to_string()
}

#[gpui_kit::test]
fn a_line_that_goes_on_has_a_soft_edge_at_the_end_it_goes_on_past_and_one_at_the_other_once_it_was_moved(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(6, 400));
    for width in [860.0f32, 420.0] {
        let when = format!("at {width}px");
        // Mended to the new fact (his A1083a, b4001; rule 8): the pane is drawn once before it is read (see the test above): the one message keeps the strip's room, which the words take a frame later.
        cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let (block, lines) = block_and_lines(&boxes);
        let id = the_block(&boxes);
        assert!(edge(&boxes, &id, "before").is_none(), "nothing stands before the first letter {when}");
        let after = edge(&boxes, &id, "after").unwrap_or_else(|| panic!("the line goes on past the right edge and the block says so in the first frame {when}: {:?}", names_with(&boxes, "chat-code-fade")));
        assert!((after.2 - 24.0).abs() < 0.5, "the edge is 24 points wide {when}: {after:?}");
        assert!(after.0 + after.2 <= block.0 + block.2 + 0.5 && after.0 + after.2 >= block.0 + block.2 - 2.5, "against the right edge of the block {when}: {after:?} in {block:?}");
        assert!((after.1 - lines.1).abs() <= 1.0 && (after.3 - lines.3).abs() <= 1.0, "as tall as the lines and no taller {when}: {after:?} for {lines:?}");
        // Moved along: there is more on both sides.
        let middle = (block.0 + block.2 / 2.0, block.1 + block.3 / 2.0);
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, -150.0)).unwrap();
        let moved = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        let (before, after) = (edge(&moved, &id, "before"), edge(&moved, &id, "after"));
        assert!(before.is_some() && after.is_some(), "in the middle of the line there is more on both sides {when}: {before:?} {after:?}");
        assert!((before.unwrap().0 - block.0).abs() <= 2.5, "the one before is at the left edge {when}: {before:?} in {block:?}");
        // At the far end there is nothing after, and back at the start nothing before.
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, -100_000.0)).unwrap();
        let end = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        assert!(edge(&end, &id, "before").is_some() && edge(&end, &id, "after").is_none(), "at the end of the longest line only the edge before it stays {when}");
        cx.update_window(handle, |_, window, cx| wheel_along(window, cx, middle, 100_000.0)).unwrap();
        let home = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        assert!(edge(&home, &id, "before").is_none() && edge(&home, &id, "after").is_some(), "back at the start only the edge after it stays {when}");
    }
}

#[gpui_kit::test]
fn a_block_whose_lines_all_fit_has_no_soft_edge(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(4, 20));
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    assert_eq!(names_with(&boxes, "chat-block-lines-").len(), 1, "the block is drawn");
    assert!(names_with(&boxes, "chat-code-fade-").is_empty(), "lines that fit are cut nowhere: {:?}", names_with(&boxes, "chat-code-fade-"));
}

#[gpui_kit::test]
fn the_edges_of_a_line_of_five_thousand_letters_and_a_block_of_three_thousand_lines_stay_inside_the_block(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(3_000, 5_000));
    for width in [860.0f32, 420.0, 200.0] {
        let when = format!("at {width}px");
        let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
        let (block, lines) = block_and_lines(&boxes);
        let id = the_block(&boxes);
        let after = edge(&boxes, &id, "after").unwrap_or_else(|| panic!("the edge after is drawn {when}"));
        assert!(after.0 >= block.0 - 0.5 && after.0 + after.2 <= block.0 + block.2 + 0.5, "inside the block, across {when}: {after:?} in {block:?}");
        assert!(after.1 >= block.1 - 0.5 && after.1 + after.3 <= block.1 + block.3 + 0.5, "inside the block, down {when}: {after:?} in {block:?}");
        assert!(after.3 <= lines.3 + 1.0 && after.2 <= 24.5, "no taller than the lines that are drawn (not the three thousand) and no wider than its band {when}: {after:?} for {lines:?}");
    }
}

#[gpui_kit::test]
fn two_blocks_in_one_answer_are_moved_and_edged_each_by_itself(cx: &mut TestAppContext) {
    let block = |name: &str| format!("```rust\nlet a = 1;\nlet {name} = \"{}\";\n```\n\n", "x".repeat(400));
    let events = vec![
        Event::User { text: "two".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("First:\n\n{}Second:\n\n{}Done.", block("one"), block("two")), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    let lines = names_with(&boxes, "chat-block-lines-");
    assert_eq!(lines.len(), 2, "two blocks: {:?}", names_with(&boxes, "chat-"));
    let ids: Vec<String> = lines.iter().map(|name| name.trim_start_matches("chat-block-lines-").to_string()).collect();
    for id in &ids {
        assert!(edge(&boxes, id, "after").is_some() && edge(&boxes, id, "before").is_none(), "each block says that its line goes on: {id}");
    }
    // A swipe over the first moves the first, and the second still stands at its start.
    let first = boxes[&format!("chat-code-{}", ids[0])];
    cx.update_window(handle, |_, window, cx| wheel_along(window, cx, (first.0 + first.2 / 2.0, first.1 + first.3 / 2.0), -150.0)).unwrap();
    let moved = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(edge(&moved, &ids[0], "before").is_some(), "the first block was moved and has its edge before");
    assert!(edge(&moved, &ids[1], "before").is_none(), "the second was not moved and has none");
}
