//! The press on the head of the card at the end of a turn that changed files (b3598; Cursor's `collapseOrExpandAllDiffFiles`): it opens what changed in every file that the card lists, and a press
//! when each of them is open puts them all away. A press on one row still opens or shuts that row alone, and the keyboard does what the pointer does. A window of GPUI's test platform with a
//! stand-in conversation; no agent runs.

use super::edit_and_revert::Boxes;
use super::message_time::{middle, settle};
use super::*;
use crate::chat::{Detail, How};

/// A turn that changed `count` files of the folder `/w`, each by a line out and two in.
fn files(count: usize) -> Vec<Event> {
    let mut said = vec![Event::User { text: "touch them".into(), queued: false, files: Vec::new() }];
    for file in 0..count {
        let path = format!("/w/src/part{file}.rs");
        let details = vec![Detail::File(path.clone()), Detail::Removed("old".into()), Detail::Added("new".into()), Detail::Added("newer".into())];
        said.extend([
            Event::ToolBegan { id: format!("t{file}"), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: format!("t{file}"), title: format!("Edited {path}"), ok: true, details, stopped: false },
        ]);
    }
    said.extend([Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 2 }]);
    said
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1200.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .unwrap()
}

/// The place of the card at the end of the turn among the items, as its name says it.
fn card_at(boxes: &Boxes) -> usize {
    boxes.keys().find_map(|name| name.strip_prefix("chat-turn-edits-")).expect("the card of the turn").parse().expect("a place")
}

/// Which of the first `count` files of the card `ix` have what changed in them under their row, as the last frame drew it.
fn open_ones(count: usize, ix: usize) -> Vec<bool> {
    let boxes = boxes_drawn();
    (0..count).map(|at| boxes.contains_key(&format!("chat-edit-diff-{ix}-{at}"))).collect()
}

/// A press and a let-go at a place of the window, through its real input path.
fn click_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

/// A press on the control that a script knows by `name`, a little left of its middle (the figures and the buttons are at the right end of a head and of a row), and the moment that what it
/// opens or shuts takes.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = middle(boxes_drawn()[name]);
    cx.update_window(handle, |_, window, cx| click_at(window, cx, x - 40.0, y)).unwrap();
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_press_on_the_head_of_the_card_opens_what_changed_in_every_file_and_the_next_press_puts_them_all_away(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(3));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let head = format!("turn-edits-head-{ix}");
    assert!(boxes.contains_key(&head), "the head of the card is a control that a script knows: {:?}", names_with(&boxes, "turn-"));
    assert_eq!(open_ones(3, ix), [false, false, false], "no file shows what changed in it before a press");

    press(cx, handle, &head);
    assert_eq!(open_ones(3, ix), [true, true, true], "a press on the head opens every file of the card");

    press(cx, handle, &head);
    assert_eq!(open_ones(3, ix), [false, false, false], "and the next press, with each of them open, puts them all away");
}

#[gpui_kit::test]
fn with_one_file_open_the_head_opens_the_rest_and_a_row_still_opens_and_shuts_alone(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(3));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let head = format!("turn-edits-head-{ix}");

    press(cx, handle, &format!("chat-edit-{ix}-1"));
    assert_eq!(open_ones(3, ix), [false, true, false], "a press on a row opens that row alone");

    press(cx, handle, &head);
    assert_eq!(open_ones(3, ix), [true, true, true], "the head, with one open and two shut, opens all (it does not shut the one that was open)");

    press(cx, handle, &head);
    assert_eq!(open_ones(3, ix), [false, false, false], "and shuts all when every one is open");

    press(cx, handle, &format!("chat-edit-{ix}-0"));
    assert_eq!(open_ones(3, ix), [true, false, false], "a row still opens alone after the head was pressed");
}

#[gpui_kit::test]
fn a_press_on_a_word_of_the_head_is_that_word_and_no_press_on_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(3));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    // `Keep all` keeps what the turn did and changes no file on the disk; the head's own press, which it must not reach, opens every diff.
    let (x, y) = middle(boxes[&format!("turn-keep-all-{ix}")]);
    cx.update_window(handle, |_, window, cx| click_at(window, cx, x, y)).unwrap();
    settle(cx, handle);
    assert_eq!(open_ones(3, ix), [false, false, false], "a press on `Keep all` is no press on the head: no file opened");
    // The head itself still opens them, as it did.
    press(cx, handle, &format!("turn-edits-head-{ix}"));
    assert_eq!(open_ones(3, ix), [true, true, true], "and a press on the title of the head opens every file");
}

#[gpui_kit::test]
fn the_head_of_a_card_with_more_files_than_it_lists_opens_the_files_that_are_listed(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(8));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let listed = (0..8).filter(|at| boxes.contains_key(&format!("chat-edit-{ix}-{at}"))).count();
    assert!(listed < 8, "the card lists the first rows and a line that says where the rest are, so not all eight are on it: {listed}");

    press(cx, handle, &format!("turn-edits-head-{ix}"));
    assert_eq!(open_ones(listed, ix), vec![true; listed], "every file that is listed shows what changed in it");
    let opened = boxes_drawn().keys().filter(|name| name.starts_with(&format!("chat-edit-diff-{ix}-"))).count();
    assert_eq!(opened, listed, "and no file that is not listed has a diff drawn: {:?}", names_with(&boxes_drawn(), "chat-edit-"));
}

#[gpui_kit::test]
fn the_keyboard_on_the_head_does_what_the_pointer_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(3));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let head = format!("turn-edits-head-{ix}");
    let stop = cx.update(|cx| view.read(cx).stop_handle(&head, cx));
    cx.update_window(handle, |_, window, cx| {
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(head.as_str()), "the keyboard is on the head");
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    settle(cx, handle);
    assert_eq!(open_ones(3, ix), [true, true, true], "Enter on the head opens every file");

    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    settle(cx, handle);
    assert_eq!(open_ones(3, ix), [false, false, false], "and Enter again puts them all away");
}
