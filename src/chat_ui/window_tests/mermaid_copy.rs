//! The right-click menu of a diagram in a Thread has a line, `Copy Mermaid source`, that puts the diagram's source on the clipboard; the menu of a
//! press that was not on a diagram has no such line, also right after one that was; and the copy button that the card has always had is still in its
//! head. (What `take_press` hands over is `tests/mermaid_copy.rs`.)

use super::*;
use crate::chat::How;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};

// The diagram as a picture of its own: `Expand` and the line that copies it as an image, read in their own file.
mod as_a_picture;

const DIAGRAM: &str = "graph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]";

fn thread() -> Vec<Event> {
    vec![
        Event::User { text: "draw the flow".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here is the flow:\n\n```mermaid\n{DIAGRAM}\n```\n\nThat is all of it."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "and in words?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It starts, asks whether it is done, ships when it is and goes round again when it is not.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A press and a let-go of this button at a point of the window, and a frame after them.
fn press(window: &mut Window, cx: &mut App, button: MouseButton, (x, y): (f32, f32)) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }), cx);
    window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers: Modifiers::none(), click_count: 1 }), cx);
    window.render_frame(cx);
}

/// The place that a name is drawn at, from the frame before.
fn at(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, name: &str) -> (f32, f32) {
    let (x, y, w, h) = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual") || name.starts_with("msg-")).collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

/// The number of the card of the diagram, read off its picture.
fn card_of(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> usize {
    boxes.keys().find_map(|name| name.strip_prefix("chat-visual-picture-")?.parse().ok()).expect("the diagram is drawn as a picture")
}

fn menu_lines(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with("msg-menu-")).cloned().collect()
}

#[gpui_kit::test]
fn a_right_click_on_a_diagram_has_the_line_that_copies_its_source_and_the_press_on_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let id = card_of(&boxes);
        assert!(boxes.contains_key(&format!("chat-visual-copy-{id}")), "the card has its copy button: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        press(window, cx, MouseButton::Right, at(&boxes, &format!("chat-visual-picture-{id}")));
        let boxes = frames_of(window, cx);
        assert!(view.read(cx).msg_menu.is_some(), "the press opens the message's menu");
        let line = boxes.keys().find(|name| name.starts_with("msg-menu-diagram-source-")).cloned().unwrap_or_else(|| panic!("the menu has the line: {:?}", menu_lines(&boxes)));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        press(window, cx, MouseButton::Left, at(&boxes, &line));
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).expect("something was copied");
        assert_eq!(copied.trim_end(), DIAGRAM, "the clipboard has the source, as it was written");
        assert!(view.read(cx).msg_menu.is_none(), "the line shut the menu");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_right_click_elsewhere_has_no_such_line_also_right_after_one_on_the_diagram(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let id = card_of(&boxes);
        // On the second answer, which has no diagram: the menu is the message's own.
        let answers: Vec<usize> = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse().ok()).collect();
        let (diagram_at, plain_at) = (*answers.iter().min().expect("an answer"), *answers.iter().max().expect("an answer"));
        assert_ne!(diagram_at, plain_at, "both answers are drawn: {answers:?}");
        press(window, cx, MouseButton::Right, at(&boxes, &format!("chat-said-{plain_at}")));
        let after = frames_of(window, cx);
        assert!(view.read(cx).msg_menu.is_some(), "a message that has actions has its menu");
        assert!(!after.keys().any(|name| name.starts_with("msg-menu-diagram-source-")), "no diagram, no line: {:?}", menu_lines(&after));
        view.update(cx, |view, cx| view.close_msg_menu(window, cx));
        // On the diagram, and then, with the menu shut, on the words of the answer that holds it: the line is the first press's and not the second's.
        let boxes = frames_of(window, cx);
        press(window, cx, MouseButton::Right, at(&boxes, &format!("chat-visual-picture-{id}")));
        assert!(frames_of(window, cx).keys().any(|name| name.starts_with("msg-menu-diagram-source-")));
        view.update(cx, |view, cx| view.close_msg_menu(window, cx));
        let boxes = frames_of(window, cx);
        let (x, y, ..) = boxes[&format!("chat-said-{diagram_at}")];
        press(window, cx, MouseButton::Right, (x + 24.0, y + 6.0));
        let after = frames_of(window, cx);
        assert!(view.read(cx).msg_menu.is_some(), "the words of the answer have the message's menu");
        assert!(!after.keys().any(|name| name.starts_with("msg-menu-diagram-source-")), "a press on the words has no line for the diagram: {:?}", menu_lines(&after));
    })
    .unwrap();
}
