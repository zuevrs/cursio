//! A whole screen is asked about in two presses (`ChatView::screen_strip`): the first `Start showing` of the card that warned the person asks the controller for a picture of the screen and gives
//! nothing, the card shows the picture when the controller hands it back, and the press that follows names that picture. The controller is the test's own and the picture is a made-up one: no
//! screen is looked at and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::screen::attended_ui as share;
use std::collections::BTreeMap;
use std::sync::Arc;

type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

/// A made-up picture of a screen: a PNG of 16 by 10 pixels with a band along its top, and nobody's screen.
const MADE_UP: [u8; 84] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x0a, 0x08, 0x02, 0x00, 0x00, 0x00, 0x32, 0xdc, 0x49, 0xcb,
    0x00, 0x00, 0x00, 0x1b, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xd0, 0x88, 0x5a, 0x40, 0x12, 0x62, 0x20, 0x59, 0xc3, 0xb3, 0x67, 0xaf, 0x49, 0x42, 0xa3, 0x1a, 0x68, 0xa2, 0x01, 0x00, 0x83, 0xe2,
    0x7f, 0xd0, 0x21, 0x9c, 0xa1, 0x26, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

pub(super) fn made_up_picture(id: &str) -> share::Picture {
    share::Picture { id: id.to_string(), width: 16, height: 10, png: Arc::new(MADE_UP.to_vec()) }
}

/// A control pressed, and what the window draws once the share has answered.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, control: &str) -> Drawn {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, control)).unwrap();
    cx.run_until_parked();
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap()
}

/// The person chooses the one screen that the controller lists, presses Start showing on the card that warned them, and the controller hands the picture of the screen back to the card.
fn shown_the_picture(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        drawn_again(window, cx)
    })
    .unwrap();
    pressed(cx, handle, "chat-screen-display-1");
    pressed(cx, handle, "chat-screen-go");
    share::with(|ui| ui.apply(share::Event::Pictured(made_up_picture("p1.0000"))));
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap()
}

#[gpui_kit::test]
fn the_first_start_showing_on_a_whole_screen_asks_for_its_picture_and_the_press_after_it_names_it(cx: &mut TestAppContext) {
    let held = Connected::with_displays(vec![share::Scope::Display { id: 1, name: "Built-in Display".into() }]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        drawn_again(window, cx)
    })
    .unwrap();
    let warned = pressed(cx, handle, "chat-screen-display-1");
    assert!(warned.contains_key("chat-screen-go") && !warned.contains_key("chat-screen-picture"), "the card warns first and has no picture yet: {:?}", names_with(&warned, "chat-screen"));

    // The first press asks for the picture and gives nothing.
    let waiting = pressed(cx, handle, "chat-screen-go");
    let asked = held.asked();
    assert!(
        matches!(asked.as_slice(), [share::Request::Grant { scope: share::Scope::Display { id: 1, .. }, picture: None, .. }]),
        "the controller was asked once, for the screen, with no picture named: {asked:?}"
    );
    assert!(matches!(step(), share::Step::Starting(_)) && !waiting.contains_key("chat-screen-picture"), "it waits for the picture: {:?}", step());

    // The picture comes back to the card that asked, and it is the card that asks again.
    share::with(|ui| ui.apply(share::Event::Pictured(made_up_picture("p1.0000"))));
    redraw(cx);
    let shown = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    for name in ["chat-screen-picture", "chat-screen-go", "chat-screen-cancel"] {
        assert!(shown.contains_key(name), "{name} is on the card: {:?}", names_with(&shown, "chat-screen"));
    }
    assert_eq!(held.asked().len(), 1, "a picture on the card asks nothing more of the controller");

    // The press that follows is the yes, and it names the picture that was shown.
    pressed(cx, handle, "chat-screen-go");
    let asked = held.asked();
    assert!(
        matches!(asked.as_slice(), [_, share::Request::Grant { scope: share::Scope::Display { id: 1, .. }, picture: Some(named), .. }] if named == "p1.0000"),
        "the second press names the picture: {asked:?}"
    );
}

#[gpui_kit::test]
fn cancel_on_the_card_that_shows_the_picture_asks_the_controller_to_take_it_back(cx: &mut TestAppContext) {
    let held = Connected::with_displays(vec![share::Scope::Display { id: 1, name: "Built-in Display".into() }]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    crate::picture_cache::start_over();
    shown_the_picture(cx, handle);
    assert_eq!(crate::picture_cache::noted().len(), 1, "the card drew the picture of the screen, and it is noted as drawn");
    pressed(cx, handle, "chat-screen-cancel");

    assert_eq!(step(), share::Step::Idle, "the card is gone");
    let asked = held.asked();
    assert!(matches!(asked.as_slice(), [_, share::Request::Stop(share::EndWhy::Person)]), "what was shown goes back with the card: {asked:?}");
    let after = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(!after.keys().any(|name| name.starts_with("chat-screen-card") || name == "chat-screen-picture"), "nothing of it is left: {:?}", names_with(&after, "chat-screen"));
    assert!(crate::picture_cache::noted().is_empty(), "and what was made of the picture of the screen is given back with the card, not kept for a later day");
}

#[gpui_kit::test]
fn the_picture_of_the_screen_is_let_go_of_once_the_yes_is_made_and_the_share_starts(cx: &mut TestAppContext) {
    let _held = Connected::with_displays(vec![share::Scope::Display { id: 1, name: "Built-in Display".into() }]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    crate::picture_cache::start_over();
    shown_the_picture(cx, handle);
    assert_eq!(crate::picture_cache::noted().len(), 1, "the card drew the picture of the screen, and it is noted as drawn");

    // The yes is made: the card that showed the picture no longer does, and the share goes on without a card.
    pressed(cx, handle, "chat-screen-go");
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
    assert!(matches!(step(), share::Step::Live(_)), "the share goes on: {:?}", step());
    assert!(crate::picture_cache::noted().is_empty(), "nothing of the picture of the screen is kept once the share has started");
}
