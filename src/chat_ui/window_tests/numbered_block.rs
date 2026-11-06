//! A numbered result that skips lines is one block (`build155_thread_holds_from_tern`, C5; Tern 0.9.9 scrolled each stretch of lines between two
//! skips on its own). Here Cursio is drawn at 410 points with such a result twice: as the card of a read, whose lines are one well that a line
//! fills and none passes (the card is a place that cuts a long line, it does not scroll), and as a fenced block of code in an answer, which is ONE
//! scroller for all its lines, `... 20 lines left out ...` among them. A line that is longer than the pane widens neither: the block is as wide
//! as the pane and no more, and there is one block of it, not one for each stretch. This is the way they were built and what was seen at 410;
//! the test keeps it so.

use super::*;
use crate::acp::Detail;
use crate::chat::How;

/// Lines `from` to `to` of a file as a tool prints them, numbered, with a very long one among them.
fn numbered(from: usize, to: usize) -> Vec<Detail> {
    (from..=to)
        .map(|n| Detail::Output(if n == from + 1 { format!("{n}\tlet long = \"{}\";", "x".repeat(300)) } else { format!("{n}\tline {n} of the file") }))
        .collect()
}

/// The same lines as the text of a fenced block, with the gap between the two stretches told in a line of its own.
fn as_text(parts: &[(usize, usize)]) -> String {
    let stretches: Vec<String> = parts
        .iter()
        .map(|(from, to)| numbered(*from, *to).into_iter().map(|line| if let Detail::Output(text) = line { text } else { String::new() }).collect::<Vec<_>>().join("\n"))
        .collect();
    format!("The result:\n\n```text\n{}\n```\n", stretches.join("\n... 20 lines left out ...\n"))
}

fn result_twice() -> Vec<Event> {
    let mut details = numbered(10, 14);
    details.push(Detail::Left(20));
    details.extend(numbered(35, 38));
    vec![
        Event::User { text: "read it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "read".into(), title: "Read src/main.rs (lines 10-38)".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "read".into(), title: "Read src/main.rs (lines 10-38)".into(), ok: true, details, stopped: false },
        Event::Said { text: as_text(&[(10, 14), (35, 38)]), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The names of the blocks of code that are drawn: `chat-code-N`, and not the buttons of a block (`chat-code-copy-N`, `-more-`, `-less-`).
fn blocks_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    boxes.keys().filter(|name| name.strip_prefix("chat-code-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))).cloned().collect()
}

#[gpui_kit::test]
fn numbered_results_scroll_as_one_block(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, result_twice());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        let wide = drawn_at(window, cx, 900.0);
        let narrow = drawn_at(window, cx, 410.0);
        for (width, boxes) in [(900.0f32, &wide), (410.0, &narrow)] {
            let body = boxes.get("chat-tool-body-1").unwrap_or_else(|| panic!("the card of the read is open at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
            assert!(body.0 + body.2 <= width + 0.01, "at {width} the card holds its long line: {body:?}");
            let blocks = blocks_of(boxes);
            assert_eq!(blocks.len(), 1, "the lines of the answer, the gap among them, are one block of code and not one for each stretch: {blocks:?}");
            let block = boxes[&blocks[0]];
            assert!(block.0 + block.2 <= width + 0.01, "at {width} the block is the pane's width at most, whatever its longest line: {block:?}");
        }
        // Both follow the pane and not the line: a line of three hundred letters is far wider than 900.
        let (body_wide, body_narrow) = (wide["chat-tool-body-1"].2, narrow["chat-tool-body-1"].2);
        assert!(body_wide > body_narrow + 100.0, "the card is as wide as the pane: {body_wide} then {body_narrow}");
        let (block_wide, block_narrow) = (wide[&blocks_of(&wide)[0]].2, narrow[&blocks_of(&narrow)[0]].2);
        assert!(block_wide > block_narrow + 100.0, "so is the block: {block_wide} then {block_narrow}");
    })
    .unwrap();
}
