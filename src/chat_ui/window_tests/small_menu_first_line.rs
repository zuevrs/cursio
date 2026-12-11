//! The small menu of the Thread (a link, a picture, a chip of a file, a row of a call) lights its first line when the keyboard opened it, so that Enter takes a line and the arrow keys
//! go on from it, and lights none when a pointer did: the line is lit by a key that is sent after the first frame that draws the menu, as the menu of a message does (`msg_menu_layer`),
//! because a key goes to the node that has the keyboard in the frame that was drawn and a menu that was just opened is in none.

use super::menus_and_slash::lit_row;
use super::*;
use crate::chat_ui::small_menu::Line;

fn one_turn() -> Vec<Event> {
    vec![
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer, which has words in it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn lines() -> Vec<Line> {
    vec![Line::new("Open", "open", |_, _| {}), Line::new("Copy", "copy", |_, _| {})]
}

/// The small menu is opened right after a key (`by_key`) or after the pointer moved, and drawn: which line is lit, and whether the menu is drawn at all.
fn lit_after_opening(cx: &mut TestAppContext, by_key: bool) -> (bool, Option<usize>) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        if by_key {
            window.press("escape", cx);
        } else {
            let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(300.0), px(300.0)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
        }
        assert_eq!(window.last_input_was_keyboard(), by_key, "the last thing that came to the window was {}", if by_key { "a key" } else { "the pointer" });
        view.update(cx, |view, cx| view.open_small_menu("chat-test-menu", gpui_kit::point(px(80.0), px(80.0)), lines(), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.simulate_next_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| (frames_of(window, cx).contains_key("chat-test-menu-open"), lit_row(window))).unwrap()
}

#[gpui_kit::test]
fn a_small_menu_that_a_key_opens_has_its_first_line_lit(cx: &mut TestAppContext) {
    let (drawn, lit) = lit_after_opening(cx, true);
    assert!(drawn, "the menu is drawn");
    assert_eq!(lit, Some(0), "the first line is lit, so that Enter takes it and the arrow keys go on from it");
}

#[gpui_kit::test]
fn a_small_menu_that_the_pointer_opens_has_no_line_lit_until_the_pointer_is_over_one(cx: &mut TestAppContext) {
    let (drawn, lit) = lit_after_opening(cx, false);
    assert!(drawn, "the menu is drawn");
    assert_eq!(lit, None, "a hand has not touched it: no line is lit");
}
