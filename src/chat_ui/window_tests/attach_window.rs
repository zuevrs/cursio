//! The `+` of the field offers the windows of other apps where the capture is on (b2604, d): `Attach <app>` takes the window behind Cursio and `Choose another window` lists the others; a
//! press on one puts its picture in the message that is being written here, with its app and its title as the chip beside it, and nothing is sent. What the system is asked is a screen that
//! is not there (`window_capture::StandIn`): macOS is never asked for a leave and no real picture is taken.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::{drawn_again, names_with, slash_window};
use super::mentions_and_drafts::click_on;
use super::message_time::settle;
use super::*;
use crate::chat_ui::attach_window::{eyes_in_test, setting_in_test};
use crate::window_capture::StandIn;
use std::collections::BTreeMap;
use std::sync::Arc;

type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a test says of the file and of the screen is taken back when the test ends, whatever the thread goes on to do.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        setting_in_test(false, false);
        eyes_in_test(None);
    }
}

/// The `+` pressed, and what the window draws then.
fn open_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-attach");
        drawn_again(window, cx)
    })
    .unwrap()
}

fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
}

/// A press on one row of the list, and the capture that it starts is let run to its end.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    settle(cx, handle);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_plus_has_its_three_rows_and_no_window_while_the_capture_is_off(cx: &mut TestAppContext) {
    let _reset = Reset;
    setting_in_test(false, false);
    let (_guard, handle, _terminal, _view) = slash_window(cx, his_thread());
    let open = open_the_list(cx, handle);
    assert!(open.contains_key("chat-attach-files"), "the list is open: {:?}", names_with(&open, "chat-"));
    assert!(!open.keys().any(|name| name.starts_with("chat-attach-window") || name == "chat-attach-choose"), "no window is offered: {:?}", names_with(&open, "chat-attach"));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
}

#[gpui_kit::test]
fn with_the_capture_on_the_window_behind_cursio_is_under_the_three_rows_and_a_press_puts_it_in_the_message_being_written(cx: &mut TestAppContext) {
    let _reset = Reset;
    setting_in_test(true, false);
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let open = open_the_list(cx, handle);
    let (commands, row) = (open["chat-attach-commands"], *open.get("chat-attach-window").unwrap_or_else(|| panic!("the window is offered: {:?}", names_with(&open, "chat-attach"))));
    assert!(commands.1 < row.1, "the row is under the three that the `+` always had: {commands:?} {row:?}");
    crate::chat_ui::ChatView::forget_told();
    press(cx, handle, "chat-attach-window");
    cx.update(|cx| {
        let chat = view.read(cx);
        let attached = chat.attached();
        assert_eq!(attached.len(), 2, "the picture is a card of the message and the window is the chip beside it: {attached:?}");
        assert!(attached[0].starts_with(&*crate::window_capture::directory().to_string_lossy()), "the picture is kept in the folder of the captures: {attached:?}");
        assert_eq!(chat.chips(), ["window: Notes \u{b7} Shopping list"], "called by the app and the title of the window that lies behind Cursio, which is not Cursio's own");
        assert!(chat.draft(cx).trim().is_empty(), "nothing is written for the person: {:?}", chat.draft(cx));
    });
    assert!(crate::chat_ui::ChatView::said_so().is_empty(), "nothing was told to the agent: {:?}", crate::chat_ui::ChatView::said_so());
}

#[gpui_kit::test]
fn choose_another_window_lists_the_others_and_a_press_on_one_takes_that_window(cx: &mut TestAppContext) {
    let _reset = Reset;
    setting_in_test(true, false);
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let open = open_the_list(cx, handle);
    let first = open["chat-attach-window"];
    // The row under it is the submenu: the library draws it with no name of ours, and the pointer over it opens the list of the other windows.
    let mut listed = Drawn::new();
    for below in [26.0, 30.0, 22.0, 34.0, 38.0] {
        cx.update_window(handle, |_, window, cx| {
            move_to(window, cx, first.0 + first.2 / 2.0, first.1 + first.3 / 2.0 + below);
            listed = drawn_again(window, cx);
        })
        .unwrap();
        if listed.contains_key("chat-attach-window-103") {
            break;
        }
    }
    assert!(listed.contains_key("chat-attach-window-103"), "Safari is in the list of the others: {:?}", names_with(&listed, "chat-attach"));
    assert!(!listed.contains_key("chat-attach-window-102"), "the window that the first row has is not listed again: {:?}", names_with(&listed, "chat-attach"));
    press(cx, handle, "chat-attach-window-103");
    cx.update(|cx| {
        let chat = view.read(cx);
        assert_eq!(chat.chips(), ["window: Safari \u{b7} Cursio docs"], "the window that was picked, not the one in front");
        assert_eq!(chat.attached().len(), 2);
    });
}

#[gpui_kit::test]
fn a_screen_that_macos_has_not_let_cursio_record_makes_no_picture_and_the_thread_says_why(cx: &mut TestAppContext) {
    let _reset = Reset;
    setting_in_test(true, false);
    eyes_in_test(Some(Arc::new(StandIn { recording: false, ..StandIn::sample() })));
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    open_the_list(cx, handle);
    press(cx, handle, "chat-attach-window");
    cx.update(|cx| {
        assert!(view.read(cx).attached().is_empty(), "no picture: {:?}", view.read(cx).attached());
        assert!(view.read(cx).chips().is_empty());
        let said: Vec<String> = terminal
            .read(cx)
            .chat()
            .expect("a conversation")
            .items
            .iter()
            .filter_map(|item| match item {
                crate::chat::Item::Note { text, bad: true } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(said.iter().any(|text| text.contains("record the screen")), "the Thread says what to do about it, in a note: {said:?}");
    });
}

#[gpui_kit::test]
fn with_the_words_switched_on_they_are_in_the_file_under_the_chip(cx: &mut TestAppContext) {
    let _reset = Reset;
    setting_in_test(true, true);
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    // The stand-in screen is allowed to read other apps, and the window says three lines.
    eyes_in_test(Some(Arc::new(StandIn { reading: true, words: Some("Milk\nEggs\nBread".to_string()), ..StandIn::sample() })));
    open_the_list(cx, handle);
    press(cx, handle, "chat-attach-window");
    cx.update(|cx| {
        let attached = view.read(cx).attached();
        assert_eq!(attached.len(), 2, "{attached:?}");
        let under = std::fs::read_to_string(&attached[1]).expect("the file under the chip");
        assert!(under.contains("App: Notes") && under.contains("Milk\nEggs\nBread"), "{under}");
    });
}
