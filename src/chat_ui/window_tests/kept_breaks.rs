//! A single line break inside an answer is a line break (`t1` of `build97_p3_threads_browser_computers`, his answer A to Q9: a prompt kept its lines and an answer joined them into
//! a space, as Markdown reads a bare line ending). `soft_breaks` says how the words are set; these tests read what a person sees and takes: how high the row of the answer is,
//! what a selection of it holds, what Copy puts on the clipboard (the words as the agent wrote them), and that an answer that is still coming does not move what it drew.

use super::answer_copy::{answered, selected_and_copied};
use super::edit_and_revert::click_named;
use super::follow_and_line::{Boxes, drawn, hear, pass};
use super::*;
use std::time::Duration;

/// How high the row of the answer (the item 1) is when `markdown` has been said, in a window of the usual size.
fn row_height(cx: &mut TestAppContext, markdown: &str) -> f32 {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answered(markdown));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        frames_of(window, cx)["chat-said-1"].3
    })
    .unwrap()
}

/// What one more line of the prose of the Thread adds to a row.
const LINE: f32 = PROSE * PROSE_LINE;

#[gpui_kit::test]
fn the_two_lines_of_a_reply_are_two_lines_on_the_screen_and_the_one_line_of_a_reply_is_still_one(cx: &mut TestAppContext) {
    let one = row_height(cx, "one two");
    let two = row_height(cx, "one\ntwo");
    let three = row_height(cx, "one\ntwo\nthree");
    assert!((two - one - LINE).abs() <= 2.0, "a second line is one line of prose higher: one line {one}, two lines {two}");
    assert!((three - one - 2.0 * LINE).abs() <= 2.0, "and a third is another: three lines {three}");
    // The line end at the end of the words is no line: a reply that ends in one is as high as it was.
    let ended = row_height(cx, "one\ntwo\n");
    assert!((ended - two).abs() <= 1.0, "a line end at the end is no third line: {ended} and {two}");
    // A blank line makes two paragraphs, as it did: a gap and not a line.
    let paragraphs = row_height(cx, "one\n\ntwo");
    assert!(paragraphs > two + 2.0, "two paragraphs have the gap between them and the lines: {paragraphs} against {two}");
}

#[gpui_kit::test]
fn a_selection_of_a_reply_with_two_lines_holds_the_two_lines_and_copy_puts_them_on_the_clipboard(cx: &mut TestAppContext) {
    let (held, copied) = selected_and_copied(cx, "one\ntwo");
    assert_eq!(held, "one\ntwo", "what a person selects is the two lines, and not the one that Markdown joins them into");
    assert_eq!(copied, held, "and Copy puts the same on the clipboard");
}

#[gpui_kit::test]
fn the_words_that_are_put_on_the_clipboard_have_no_sign_of_the_break_that_was_kept(cx: &mut TestAppContext) {
    let (held, _) = selected_and_copied(cx, "First line with `code`\nsecond line\nthird line\n\nNew paragraph\nin two lines");
    assert!(!held.contains("  \n") && !held.contains(" \n"), "no blank before a line end: {held:?}");
    assert!(held.contains("First line with code\nsecond line\nthird line"), "the lines are the lines: {held:?}");
    assert!(held.contains("New paragraph\nin two lines"), "{held:?}");
}

#[gpui_kit::test]
fn copy_of_the_whole_answer_is_the_words_the_agent_wrote(cx: &mut TestAppContext) {
    let words = "one\ntwo\n\n- item\n  goes on\n\nlast\nline";
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, answered(words));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        click_named(window, cx, "msg-copy-1");
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("something was copied");
        assert_eq!(copied, words, "the clipboard has the answer as it was written, with no two blanks put in at a line end");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_an_item_and_of_a_quotation_that_goes_on_is_a_line_and_a_fenced_block_of_code_is_as_high_as_it_was(cx: &mut TestAppContext) {
    let item = row_height(cx, "- one two");
    let item_lines = row_height(cx, "- one\n  two");
    assert!((item_lines - item - LINE).abs() <= 2.0, "the item that goes on over a line is a line higher: {item} and {item_lines}");
    let quote = row_height(cx, "> one two");
    let quote_lines = row_height(cx, "> one\n> two");
    assert!((quote_lines - quote - LINE).abs() <= 2.0, "so is the quotation: {quote} and {quote_lines}");
    let code = row_height(cx, "```\na\nb\n```");
    let same = row_height(cx, "```\na\nb\n```\n");
    assert!((code - same).abs() <= 1.0, "a block of code is the same block: {code} and {same}");
}

/// One frame of a window at 60 Hz: the executor's clock, which the pace of an answer that is being written reads (`reveal`), and the motion clock go on by 17 ms together.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.executor().advance_clock(Duration::from_millis(17));
    cx.run_until_parked();
    pass(17);
    drawn(cx, handle, view)
}

/// How high the answer (the item 1) is when the pace of its words has shown all that it will show of what came: the frames go on until its height has stood still for 20 of them.
fn height_when_shown(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> f32 {
    let (mut last, mut still) = (-1.0, 0);
    for _ in 0..300 {
        let height = frame(cx, handle, view)["chat-said-1"].3;
        still = if (height - last).abs() < 0.01 { still + 1 } else { 0 };
        last = height;
        if still >= 20 {
            break;
        }
    }
    last
}

#[gpui_kit::test]
fn an_answer_that_is_still_coming_has_each_line_that_is_in_view_as_it_will_be_when_the_next_one_has_come(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = vec![Event::User { text: "show me".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    drawn(cx, handle, &view);
    pass(300);
    drawn(cx, handle, &view);
    // The words come by lines, each with its line end (the pace shows a word when a space has come after it, so the end of the words is never half a word).
    let mut heights = Vec::new();
    for (n, more) in ["one\n", "two\n", "three four\n", "\nnext paragraph\nin two lines "].into_iter().enumerate() {
        hear(cx, handle, &terminal, &view, vec![Event::Said { text: more.into(), fresh: n == 0 }]);
        heights.push(height_when_shown(cx, handle, &view));
    }
    let first = heights[0];
    let lines = |at: usize| ((heights[at] - first) / LINE).round() as i32;
    assert_eq!([lines(0), lines(1), lines(2)], [0, 1, 2], "each line that came is a line more: {heights:?}");
    assert!(heights[3] >= heights[2] + BLOCK_GAP + 2.0 * LINE - 2.0, "the next paragraph is a gap and its two lines: {heights:?}");
    for pair in heights.windows(2) {
        assert!(pair[1] >= pair[0] - 0.5, "what is drawn never gets shorter as more of it comes: {heights:?}");
    }
}
