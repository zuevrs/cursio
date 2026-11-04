//! The shut row of a command that is at work shows the last lines of what it has printed under its line (`fix186` t3, b765; Cursor's row shows five lines or two
//! thousand characters), and the row of one that is over, or that has printed nothing yet, is one line.

use super::*;
use crate::chat::{Detail, Event};

fn printed(count: usize) -> Vec<Detail> {
    (1..=count).map(|n| Detail::Output(format!("   Compiling crate{n} v1.0.{n}"))).collect()
}

/// What a window shows of a command: a call that began, and what the engine has told of what it printed (`told` lines), and when `over` it ended too.
/// Returns the height of the box of the preview, and none where there is no box.
fn tail_height(cx: &mut TestAppContext, told: usize, over: bool) -> Option<f32> {
    let mut said = vec![
        Event::User { text: "build it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "c1".into(), title: "cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    if told > 0 {
        said.push(Event::Output { id: "c1".into(), lines: printed(told) });
    }
    if over {
        said.push(Event::ToolEnded { id: "c1".into(), title: "cargo build".into(), ok: true, details: printed(told.max(1)), stopped: false });
    }
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_boxes(window, cx);
            boxes.iter().find(|(name, _)| name.starts_with("chat-tail-")).map(|(_, found)| found.3)
        })
        .unwrap()
}

#[gpui_kit::test]
fn a_command_at_work_shows_the_last_five_lines_it_printed_under_its_shut_row(cx: &mut TestAppContext) {
    let (three, five, eight) = (tail_height(cx, 3, false), tail_height(cx, 5, false), tail_height(cx, 8, false));
    let (three, five, eight) = (three.expect("three lines are shown"), five.expect("five lines are shown"), eight.expect("eight were told, some are shown"));
    // A line of the well is the code size at the well's line height: two lines more are two lines taller, and there is no sixth.
    let line = 14.0 * 1.45;
    assert!((five - three - 2.0 * line).abs() <= 2.0, "five lines are two lines taller than three: {three} {five}");
    assert!((eight - five).abs() <= 0.5, "the sixth line and the ones after it are not shown: {five} {eight}");
}

#[gpui_kit::test]
fn a_command_that_has_printed_nothing_yet_or_is_over_has_no_preview(cx: &mut TestAppContext) {
    assert_eq!(tail_height(cx, 0, false), None, "a command that has printed nothing is one line");
    assert_eq!(tail_height(cx, 8, true), None, "a command that is over is one line, what it printed is behind its press");
}
