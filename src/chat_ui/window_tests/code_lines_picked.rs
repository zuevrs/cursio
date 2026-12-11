//! A drag inside a block of code selects its lines (`code_pick`): the lines between the press and the pointer are selected, are what the bar over a selection holds, and the window's own selection does not
//! begin with the press; a press that goes nowhere selects nothing, and a press anywhere else lets go of the lines. The Copy pill of the block stays. The mouse is the real input path; no agent runs.

use super::*;
use crate::chat_ui::code_blocks::{CODE_PAD_Y, part_id};

fn a_block() -> Vec<Event> {
    vec![
        Event::User { text: "Show me the four functions.".into(), queued: false, files: Vec::new() },
        Event::Said { text: "```rust\nfn a() {}\nfn b() {}\nfn c() {}\nfn d() {}\n```".into(), fresh: false },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn mouse_down(window: &mut Window, cx: &mut App, x: f32, y: f32, clicks: usize) {
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: clicks, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
}

fn mouse_up(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// The pointer moved to a point with the left button held down, as a hand drags.
fn mouse_drag_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let moved = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
}

/// The middle of the row of line `line` of the block, from the box of its lines: the lines are as high as the box is, less the room over and under them, shared out.
fn middle_of_line(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, id: usize, lines: usize, line: usize) -> (f32, f32) {
    let (x, y, width, height) = boxes[&format!("chat-block-lines-{id}")];
    let pitch = (height - 2.0 * CODE_PAD_Y) / lines as f32;
    (x + width / 2.0, y + CODE_PAD_Y + pitch * (line as f32 + 0.5))
}

#[gpui_kit::test]
fn a_drag_over_the_lines_of_a_block_selects_them_and_the_window_selects_nothing_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_block());
    cx.update_window(handle, |_, window, cx| {
        let id = part_id(1, 0);
        let boxes = drawn_boxes(window, cx);
        let (x, y) = middle_of_line(&boxes, id, 4, 1);
        let (_, y3) = middle_of_line(&boxes, id, 4, 3);
        mouse_down(window, cx, x, y, 1);
        mouse_drag_to(window, cx, x, y3);
        assert_eq!(view.read(cx).code_picked(id), Some(1..=3), "the lines under the pointer are selected while it is down");
        assert_eq!(view.read(cx).code_words(), None, "and the bar waits for the button");
        mouse_up(window, cx, x, y3);
        drawn_boxes(window, cx);
        assert_eq!(view.read(cx).code_words().as_deref(), Some("fn b() {}\nfn c() {}\nfn d() {}"), "the lines as they were written");
        assert!(!gpui_kit::base::TextSelection::has_selection(window, cx), "the window's own selection did not begin with the press");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_that_goes_nowhere_selects_nothing_and_a_press_elsewhere_lets_go_of_the_lines(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_block());
    cx.update_window(handle, |_, window, cx| {
        let id = part_id(1, 0);
        let boxes = drawn_boxes(window, cx);
        let (x, y) = middle_of_line(&boxes, id, 4, 2);
        mouse_down(window, cx, x, y, 1);
        mouse_up(window, cx, x, y);
        assert_eq!(view.read(cx).code_picked(id), None, "a click selects no line");
        // A double press takes the line.
        mouse_down(window, cx, x, y, 2);
        mouse_up(window, cx, x, y);
        assert_eq!(view.read(cx).code_words().as_deref(), Some("fn c() {}"));
        // A press on the question lets go of it.
        let question = boxes["msg-row-0"];
        mouse_down(window, cx, question.0 + question.2 / 2.0, question.1 + question.3 / 2.0, 1);
        mouse_up(window, cx, question.0 + question.2 / 2.0, question.1 + question.3 / 2.0);
        assert_eq!(view.read(cx).code_words(), None, "a press elsewhere lets go of the lines");
    })
    .unwrap();
}
