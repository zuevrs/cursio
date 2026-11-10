//! A call that a model printed as words is a quiet block with one small head, shut, and not paragraphs of angle brackets and bars (`printed_call`,
//! `Block::Call`; as seen on 2026-11-10: a model through omp said `< | DSML | | calls>` and the rest of its call, and nothing ran). It
//! opens to the raw text, as a block of code does, and it never draws outside its row: not when the call is five thousand lines, not when a line of
//! it is longer than the pane.

use super::*;
use crate::chat::How;

/// What he saw, tag by tag, with the call a model meant to make in the middle of it.
const SEEN: &str = "I will send it now.\n\n< | DSML | | calls>\n< | DSML | | invoke name=\"bash\">\n< | DSML | | parameter name=\"command\" string=\"true\">cursio agent prompt 11 \"hello\"</ | DSML | | parameter>\n</ | DSML | | invoke>\n</ | DSML | | calls>\n\nIt is sent.";

fn turn(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "send it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// The blocks of a printed call that are drawn: `chat-call-N`, and not its head or its body (`chat-call-head-N`, `chat-call-body-N`).
fn calls_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    boxes.keys().filter(|name| name.strip_prefix("chat-call-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))).cloned().collect()
}

#[gpui_kit::test]
fn a_call_printed_as_text_is_one_shut_block_with_a_head_and_opens_to_its_own_text(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(SEEN));
    for width in [860.0f32, 410.0] {
        cx.update_window(handle, |_, window, cx| {
            let when = format!("at {width}px");
            let shut = drawn_at(window, cx, width);
            let blocks = calls_of(&shut);
            assert_eq!(blocks.len(), 1, "the call is one block {when}: {:?}", names_with(&shut, "chat-"));
            let (id, block) = (blocks[0].trim_start_matches("chat-call-").to_string(), shut[&blocks[0]]);
            let head = shut.get(&format!("chat-call-head-{id}")).copied().unwrap_or_else(|| panic!("the block has a head {when}: {:?}", names_with(&shut, "chat-call-")));
            assert!(block.3 <= 40.0 && head.3 <= 32.0, "shut, it is its head and no more {when}: block {block:?}, head {head:?}");
            assert!(block.0 >= 0.0 && block.0 + block.2 <= width + 0.01, "inside the pane {when}: {block:?}");
            assert!(!shut.contains_key(&format!("chat-call-body-{id}")), "no text of the call is drawn while it is shut {when}");
            // Pressed, it opens to what the model printed, in a box that is inside the block, and pressed again it is the head that it was.
            click_on(window, cx, &format!("chat-call-head-{id}"));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let open = drawn_again(window, cx);
            let (open_block, body) = (open[&blocks[0]], open.get(&format!("chat-call-body-{id}")).copied().unwrap_or_else(|| panic!("it opens {when}: {:?}", names_with(&open, "chat-call-"))));
            assert!(body.3 >= 4.0 * 16.0 && body.3 < open_block.3, "to the five lines that were printed {when}: block {open_block:?}, body {body:?}");
            assert!(body.0 >= open_block.0 - 0.01 && body.0 + body.2 <= open_block.0 + open_block.2 + 0.01, "inside the block {when}: block {open_block:?}, body {body:?}");
            click_on(window, cx, &format!("chat-call-head-{id}"));
            crate::widgets::advance_clock(std::time::Duration::from_millis(600));
            let shut_again = drawn_again(window, cx);
            assert!(!shut_again.contains_key(&format!("chat-call-body-{id}")) && (shut_again[&blocks[0]].3 - block.3).abs() <= 0.5, "and shut again {when}: {:?}", shut_again.get(&blocks[0]));
        })
        .unwrap();
    }
}

// The worst of it: a call of five thousand lines, each of them wider than the pane, which is opened. What is drawn is what a block of code draws of
// as many lines (the first of them and the way to more), inside its block and inside the pane.
#[gpui_kit::test]
fn a_call_of_five_thousand_lines_with_lines_wider_than_the_pane_stays_inside_its_block(cx: &mut TestAppContext) {
    let wide = "x".repeat(400);
    let lines: Vec<String> = (0..5_000).map(|n| format!("<parameter name=\"p{n}\">{wide}</parameter>")).collect();
    let text = format!("Here it is.\n\n<function_calls>\n<invoke name=\"bash\">\n{}\n</invoke>\n</function_calls>\n\nDone.", lines.join("\n"));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turn(&text));
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 410.0);
        let blocks = calls_of(&shut);
        assert_eq!(blocks.len(), 1, "one block, not a row for each of the lines: {:?}", names_with(&shut, "chat-"));
        let id = blocks[0].trim_start_matches("chat-call-").to_string();
        assert!(shut[&blocks[0]].3 <= 40.0, "shut, it is its head: {:?}", shut[&blocks[0]]);
        click_on(window, cx, &format!("chat-call-head-{id}"));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        let open = drawn_again(window, cx);
        let (block, body) = (open[&blocks[0]], open[&format!("chat-call-body-{id}")]);
        assert!(block.0 + block.2 <= 410.0 + 0.01, "the block is as wide as the pane at most, whatever its longest line: {block:?}");
        assert!(body.0 + body.2 <= block.0 + block.2 + 0.01 && body.3 <= block.3, "and what it opens to is inside it: block {block:?}, body {body:?}");
        assert!(block.3 < 6_000.0, "of the five thousand lines it draws the first of them and not all: {block:?}");
    })
    .unwrap();
}
