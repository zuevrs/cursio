//! The menu of a message gives the keyboard back, whichever way it is closed (`b486`, `fix159` t3; the shape of the window monkey's seed 2092: a menu that
//! closes and leaves the keyboard on nothing that is drawn, so that every key of the window is dead until a click). `close_msg_menu` (`stops.rs`) is what
//! each way ends in: Escape and a press on the layer come to it through the menu's `DismissEvent`, an item through its own click, and a pane that lost the
//! keyboard through the same event. After it a letter that is typed must reach the field of the Thread, or the place that the person took the keyboard to.

use super::*;
use crate::session_index::Words;

/// A conversation of one turn: his message is the item 0 and the answer the item 1 (both have a menu).
fn one_turn() -> Vec<Event> {
    vec![
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer, which has words in it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Escape,
    PressOutside,
    Item,
    DismissedWhenTheKeyboardIsNowhere,
    ClosedByTheWindow,
}

#[derive(Clone, Copy, Debug)]
enum Before {
    TheField,
    Nowhere,
}

/// A press at a place of the window: a press and a let-go of the left button.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
    window.render_frame(cx);
}

/// What the menu does with the keyboard: it is opened with the keyboard `before`, closed `way`, and then a letter is typed.
fn closes_and_gives_the_keyboard_back(cx: &mut TestAppContext, before: Before, way: Way) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(600.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        match before {
            Before::TheField => {
                let focus = view.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
            Before::Nowhere => window.blur(cx),
        }
        window.render_frame(cx);
        view.update(cx, |view, cx| view.open_msg_menu(1, gpui_kit::point(px(80.0), px(80.0)), window, cx));
        window.render_frame(cx);
        assert!(view.read(cx).msg_menu.is_some(), "{before:?}, {way:?}: the menu is open");
        assert!(frames_of(window, cx).contains_key("msg-menu-copy-1"), "{before:?}, {way:?}: and its Copy is drawn");
    })
    .unwrap();
    // The way it is closed: one update each, as a hand does it, and the events that follow run before it is looked at.
    cx.update_window(handle, |_, window, cx| match way {
        Way::Escape => window.press("escape", cx),
        Way::PressOutside => press_at(window, cx, 700.0, 400.0),
        Way::Item => click_named(window, cx, "msg-menu-copy-1"),
        Way::DismissedWhenTheKeyboardIsNowhere => {
            window.blur(cx);
            let popup = view.read(cx).msg_menu.as_ref().expect("open").popup.clone();
            popup.update(cx, |_, cx| cx.emit(gpui_kit::DismissEvent));
        }
        Way::ClosedByTheWindow => view.update(cx, |view, cx| view.close_msg_menu(window, cx)),
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).msg_menu.is_none(), "{before:?}, {way:?}: the menu is closed");
        assert!(!frames_of(window, cx).keys().any(|name| name.starts_with("msg-menu-")), "{before:?}, {way:?}: and nothing of it is drawn");
        assert!(view.read(cx).focus.is_focused(window), "{before:?}, {way:?}: the keyboard is in the field of the Thread, not on nothing (it is on something: {})", window.focused(cx).is_some());
        window.press("z", cx);
        assert_eq!(view.read(cx).draft(cx), "z", "{before:?}, {way:?}: a letter that is typed reaches the field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    closes_and_gives_the_keyboard_back(cx, Before::TheField, Way::Escape);
    closes_and_gives_the_keyboard_back(cx, Before::Nowhere, Way::Escape);
}

#[gpui_kit::test]
fn a_press_outside_the_menu_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    closes_and_gives_the_keyboard_back(cx, Before::TheField, Way::PressOutside);
    closes_and_gives_the_keyboard_back(cx, Before::Nowhere, Way::PressOutside);
}

#[gpui_kit::test]
fn an_item_of_the_menu_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    closes_and_gives_the_keyboard_back(cx, Before::TheField, Way::Item);
    closes_and_gives_the_keyboard_back(cx, Before::Nowhere, Way::Item);
}

#[gpui_kit::test]
fn a_menu_let_go_of_when_the_pane_has_lost_the_keyboard_gives_it_back_to_the_field(cx: &mut TestAppContext) {
    closes_and_gives_the_keyboard_back(cx, Before::TheField, Way::DismissedWhenTheKeyboardIsNowhere);
    closes_and_gives_the_keyboard_back(cx, Before::Nowhere, Way::DismissedWhenTheKeyboardIsNowhere);
}

#[gpui_kit::test]
fn a_menu_that_the_window_closes_gives_the_keyboard_back_to_the_field(cx: &mut TestAppContext) {
    closes_and_gives_the_keyboard_back(cx, Before::TheField, Way::ClosedByTheWindow);
    closes_and_gives_the_keyboard_back(cx, Before::Nowhere, Way::ClosedByTheWindow);
}

// ---- the keyboard was on the stop of a row when the menu opened, and the list moved while the menu was up ----

/// A Thread of sixty turns: it rests at its end, and a row far from the end is not drawn (the list draws the rows near what is in sight).
fn a_long_thread() -> Vec<Event> {
    let mut events = Vec::new();
    for turn in 0..60 {
        events.push(Event::User { text: format!("Question {turn}: how is part {turn} of the build kept?"), queued: false, files: Vec::new() });
        let by = if turn == 5 { "the zebrafish" } else { "nothing else" };
        events.push(Event::Said { text: format!("Part {turn} is kept by the makefile and by {by}."), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    events
}

/// The keyboard is on the stop of the last answer, the menu of that answer is opened, the list goes to a message far from it when `moves` (the one search
/// does that), and the menu is closed with Escape. Then the window is asked where the keyboard is, and a letter is typed.
fn closes_over_a_row_that_may_be_gone(cx: &mut TestAppContext, moves: bool) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, a_long_thread());
    let name = cx
        .update_window(handle, |_, window, cx| {
            drawn_boxes(window, cx);
            let last = terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
            let name = format!("msg-row-{last}");
            assert!(frames_of(window, cx).contains_key(&name), "the last answer is drawn where the Thread rests, at its end");
            let stop = view.update(cx, |view, cx| view.stop_handle(&name, cx));
            window.focus(&stop, cx);
            window.render_frame(cx);
            assert_eq!(crate::controls::stop_here(window).as_deref(), Some(name.as_str()), "the keyboard is on the stop of that answer");
            view.update(cx, |view, cx| view.open_msg_menu(last, gpui_kit::point(px(80.0), px(80.0)), window, cx));
            window.render_frame(cx);
            assert!(view.read(cx).msg_menu.is_some(), "the menu is open");
            if moves {
                view.update(cx, |view, cx| view.show_hit(Words::parse("zebrafish").unwrap(), 0, cx));
                let after = frames_of(window, cx);
                assert!(!after.contains_key(&name), "the list went to a message far from the answer, and the stop of the answer is not drawn now");
                assert!(view.read(cx).msg_menu.is_some(), "and the menu is still open");
            }
            window.press("escape", cx);
            name
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).msg_menu.is_none(), "moves {moves}: the menu is closed");
        if moves {
            assert!(view.read(cx).focus.is_focused(window), "the stop of the answer is not drawn, so the keyboard is in the field of the Thread and not on nothing");
            window.press("z", cx);
            assert_eq!(view.read(cx).draft(cx), "z", "and a letter that is typed reaches the field");
        } else {
            assert_eq!(crate::controls::stop_here(window).as_deref(), Some(name.as_str()), "the stop is drawn still, so the keyboard goes back to the very stop that it was taken from");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_keyboard_goes_back_to_the_stop_of_the_row_that_it_was_taken_from_when_that_row_is_drawn(cx: &mut TestAppContext) {
    closes_over_a_row_that_may_be_gone(cx, false);
}

#[gpui_kit::test]
fn the_keyboard_goes_to_the_field_when_the_row_that_it_was_taken_from_is_not_drawn_any_more(cx: &mut TestAppContext) {
    closes_over_a_row_that_may_be_gone(cx, true);
}

// ---- the menu that the keyboard opens has its first line lit (`b5890`) ----

/// The keyboard is on the stop of the answer and the menu key is pressed (`ContextMenu`: what Shift-F10 and the Menu key come to), and then the window draws frames as it does: one that has the menu in it, and the
/// one after the keys that the menu was given there.
fn opened_by_the_menu_key(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        let stop = view.update(cx, |view, cx| view.stop_handle("msg-row-1", cx));
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("msg-row-1"), "the keyboard is on the stop of the answer");
        window.dispatch_action(Box::new(crate::actions::ContextMenu), cx);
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
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_menu_that_the_menu_key_opens_has_its_first_line_lit_and_enter_takes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened_by_the_menu_key(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).msg_menu.is_some(), "the menu key opens the menu of the answer");
        assert!(frames_of(window, cx).contains_key("msg-menu-copy-1"), "and its Copy is drawn");
        assert!(super::menus_and_slash::lit_row(window).is_some(), "a line is lit, so that Enter takes one and the arrow keys are not needed first");
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).msg_menu.is_none(), "Enter took the lit line, and the menu is closed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_menu_that_the_pointer_opens_has_no_line_lit_until_the_pointer_is_over_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, one_turn());
    cx.update_window(handle, |_, window, cx| {
        drawn_boxes(window, cx);
        view.update(cx, |view, cx| view.open_msg_menu(1, gpui_kit::point(px(80.0), px(80.0)), window, cx));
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
    cx.update_window(handle, |_, window, cx| {
        assert!(frames_of(window, cx).contains_key("msg-menu-copy-1"), "the menu is drawn");
        assert_eq!(super::menus_and_slash::lit_row(window), None, "a hand has not touched it: no line is lit");
    })
    .unwrap();
}
