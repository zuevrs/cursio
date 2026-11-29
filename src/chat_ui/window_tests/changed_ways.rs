//! The two buttons of a changed file's row on the card at the end of a turn (the owner's A959, `P7`; Cursor's): `Open file` and `Copy path`, 24 points each, over the end of the name (MENDED by
//! `pack_thread_blocks_like_cursor_1129`: they stood at the right of the row after the figures, and the figures are at the row's edge now, as Cursor's are). They are in the layout and in the
//! Tab order all the time, and their pictures are drawn while the pointer is on the row, the keyboard is on the row or on one of them, or a copy that was done shows its check. `Open file` shows the file as a press on a path of the Thread does, `Copy path` puts the path from the folder of the agent on the clipboard, and a press on
//! either does not open or shut the diff under the row. There is no `Load Diff`. A window of GPUI's test platform with a stand-in conversation; no agent runs.

use super::edit_and_revert::Boxes;
use super::message_time::{middle, move_to, pass, settle};
use super::*;
use crate::chat::{Detail, How};
use gpui_kit::ElementId;
use std::sync::Arc;

/// A turn that changed `count` files of the folder `/w` (the folder the stand-in agent says it is in), each by a line out and two in; the paths are whole, as an agent says them.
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

/// What GPUI says of the picture of button `name` of the file `at` of the card `ix`: `Some(drawn)`, or none where it has no group to wait for and so keeps its picture.
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, ix: usize, at: usize) -> Option<bool> {
    let picture = ElementId::NamedChild(Arc::new(ElementId::from((name, ix * 1000 + at))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(picture).map(|part| part.visible())).expect("the window is open")
}

fn both(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize, at: usize) -> (Option<bool>, Option<bool>) {
    (picture(cx, handle, "chat-changed-open", ix, at), picture(cx, handle, "chat-changed-copy", ix, at))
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

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

/// What the Thread asked the window to show, in the order it asked.
fn opening(cx: &mut TestAppContext, view: &Entity<ChatView>) -> std::rc::Rc<std::cell::RefCell<Vec<std::path::PathBuf>>> {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::OpenFile(path) = event {
                listening.borrow_mut().push(path.clone());
            }
        })
        .detach()
    });
    asked
}

#[gpui_kit::test]
fn a_changed_files_row_has_two_buttons_of_24_in_the_order_open_then_copy_and_they_come_with_the_pointer_on_that_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, files(3));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let (row, open, copy) = (boxes[&format!("chat-edit-{ix}-0")], boxes[&format!("chat-changed-open-{ix}-0")], boxes[&format!("chat-changed-copy-{ix}-0")]);
    assert!(near(open.2, 24.0) && near(open.3, 24.0) && near(copy.2, 24.0) && near(copy.3, 24.0), "two icon buttons of 24 points: {open:?} {copy:?}");
    assert!(open.0 + open.2 <= copy.0 + 0.5 && near(copy.0 - (open.0 + open.2), 4.0), "Open file first, then Copy path, 4 points between: {open:?} {copy:?}");
    // The pin that the last of them ends at the right edge of the row, after the figures, is deleted (pack_thread_blocks_like_cursor_1129, rule 8): the ways stand over the end of the name now, so that the figures keep the
    // edge, and where they stand is a look. That they are in the row stays.
    assert!(open.0 >= row.0 && copy.0 + copy.2 <= row.0 + row.2 + 0.5, "the two are inside the row: {open:?} {copy:?} in {row:?}");
    assert!(near(open.1 + open.3 / 2.0, row.1 + row.3 / 2.0) && near(copy.1 + copy.3 / 2.0, row.1 + row.3 / 2.0), "on the row's centre line: {open:?} {copy:?} in {row:?}");
    assert!(!boxes.keys().any(|name| name.to_lowercase().contains("load")), "there is no Load Diff: {:?}", names_with(&boxes, "chat-"));

    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!(both(cx, handle, ix, 0), (Some(false), Some(false)), "at rest the pictures are not drawn");

    // The pointer is on the name of the first row, not on a button.
    move_to(cx, handle, row.0 + 60.0, row.1 + row.3 / 2.0);
    settle(cx, handle);
    assert_eq!(both(cx, handle, ix, 0), (Some(true), Some(true)), "with the pointer on the row both are drawn");
    assert_eq!(both(cx, handle, ix, 1), (Some(false), Some(false)), "and only on that row: the next row's wait");

    move_to(cx, handle, 2.0, 2.0);
    settle(cx, handle);
    assert_eq!(both(cx, handle, ix, 0), (Some(false), Some(false)), "the pointer goes and they go");
}

#[gpui_kit::test]
fn the_keyboard_on_the_row_or_on_one_of_its_buttons_shows_both_without_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(2));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    move_to(cx, handle, 2.0, 2.0);
    for stop in [format!("chat-edit-{ix}-0"), format!("chat-changed-open-{ix}-0"), format!("chat-changed-copy-{ix}-0")] {
        let held = cx.update(|cx| view.read(cx).stop_handle(&stop, cx));
        cx.update_window(handle, |_, window, cx| window.focus(&held, cx)).unwrap();
        settle(cx, handle);
        let (open, copy) = both(cx, handle, ix, 0);
        assert!(open.unwrap_or(true) && copy.unwrap_or(true), "the keyboard is on {stop}: both are drawn, with the pointer away: {open:?} {copy:?}");
        assert_eq!(cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap().as_deref(), Some(stop.as_str()), "{stop} is the stop that has the keyboard");
        assert_eq!(both(cx, handle, ix, 1), (Some(false), Some(false)), "and the next row's wait");
        cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
        settle(cx, handle);
        assert_eq!(both(cx, handle, ix, 0), (Some(false), Some(false)), "the keyboard goes and they go");
    }
}

#[gpui_kit::test]
fn copy_path_puts_the_path_from_the_folder_on_the_clipboard_and_is_a_green_check_for_a_moment(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(2));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let theme = cx.update(|cx| view.read(cx).theme);
    let green = super::super::code_blocks::green(theme);
    let ink = |cx: &mut TestAppContext| {
        crate::controls::forget_pictures();
        settle(cx, handle);
        crate::controls::pictures_drawn().get(&format!("chat-changed-copy-{}", ix * 1000 + 1)).copied().map(|(ink, _)| ink)
    };
    move_to(cx, handle, 2.0, 2.0);
    assert_ne!(ink(cx), Some(green), "not green before a copy");

    let name = format!("chat-changed-copy-{ix}-1");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &name)).unwrap();
    move_to(cx, handle, 2.0, 2.0);
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("src/part1.rs"), "the path from the folder the agent works in (`/w`), as the second row says it");
    assert_eq!(ink(cx), Some(green), "a copy that was done is a check in the green of a change that was made");
    assert!(picture(cx, handle, "chat-changed-copy", ix, 1).unwrap_or(true), "and it stays in sight with the pointer away, for its moment");
    assert!(!boxes_drawn().contains_key(&format!("chat-edit-diff-{ix}-1")), "a press on the button does not open the diff under the row: {:?}", names_with(&boxes_drawn(), "chat-edit-"));

    pass(cx, handle, &view, 2_500);
    assert_ne!(ink(cx), Some(green), "the check goes when its moment is over");
    assert_eq!(picture(cx, handle, "chat-changed-copy", ix, 1), Some(false), "and the picture waits for the pointer again");
}

#[gpui_kit::test]
fn open_file_shows_the_file_as_a_press_on_a_path_does_and_does_not_open_the_diff(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, files(2));
    let boxes = drawn(cx, handle);
    let ix = card_at(&boxes);
    let asked = opening(cx, &view);
    let name = format!("chat-changed-open-{ix}-1");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &name)).unwrap();
    assert_eq!(*asked.borrow(), vec![std::path::PathBuf::from("/w/src/part1.rs")], "the window is asked to show that file, once");
    settle(cx, handle);
    assert!(!boxes_drawn().contains_key(&format!("chat-edit-diff-{ix}-1")), "and the diff under the row stays shut: {:?}", names_with(&boxes_drawn(), "chat-edit-"));

    // A press on the row itself still shows what changed in it.
    let row = boxes[&format!("chat-edit-{ix}-1")];
    let (x, y) = middle(row);
    cx.update_window(handle, |_, window, cx| click_at(window, cx, x - 40.0, y)).unwrap();
    settle(cx, handle);
    assert!(boxes_drawn().contains_key(&format!("chat-edit-diff-{ix}-1")), "a press on the row opens its diff, as it did: {:?}", names_with(&boxes_drawn(), "chat-edit-"));
}
