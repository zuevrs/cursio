//! A Thread that cannot be drawn (`build156_when_things_go_away`, D4): the drawing of the frame, of a row or of the Reload itself panics, the pane is a card with
//! `Reload` and `Open in Terminal` in place of the list and the field, nothing is taken down, and Reload draws the Thread again once it can be drawn. The panics are
//! made by `undrawable::Breaks` (a program that is not broken has none to show); no agent runs.

use super::*;
use crate::chat::Event;
use crate::chat_ui::undrawable::{Breaks, Part};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// One turn that was fine: what a Thread that was used has in its list.
fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello back.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The Thread asked to be drawn again, and the window drawn until it settles.
fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// The window as it is, drawn once more.
fn looked(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Seen {
    cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).expect("the window is open")
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

fn is_card(seen: &Seen) -> bool {
    seen.contains_key("chat-undrawn") && seen.contains_key("chat-undrawn-reload")
}

#[gpui_kit::test]
fn a_frame_that_cannot_be_made_is_a_card_with_reload_and_the_agents_screen_and_reload_draws_the_thread_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn());
    let whole = redrawn(cx, handle, &view);
    assert!(whole.contains_key("chat-field") && whole.contains_key("chat-transcript"), "a Thread that draws has its list and its field: {whole:?}");
    assert!(!whole.keys().any(|name| name.starts_with("chat-undrawn")), "and none of the card: {whole:?}");

    let breaks = Breaks::of(&[Part::Frame]);
    let card = redrawn(cx, handle, &view);
    for name in ["chat", "chat-undrawn", "chat-undrawn-why", "chat-undrawn-reload", "chat-undrawn-terminal"] {
        assert!(card.contains_key(name), "{name} stands where the Thread was: {card:?}");
    }
    assert!(!card.contains_key("chat-field") && !card.contains_key("chat-transcript"), "the list and the field are not drawn under a card: {card:?}");
    assert!(cx.update(|cx| view.read(cx).undrawn.is_some()), "the Thread knows that it could not be drawn");
    let (reload, terminal) = (card["chat-undrawn-reload"], card["chat-undrawn-terminal"]);
    assert!(reload.0 + reload.2 <= terminal.0, "Reload is the first button and Open in Terminal is beside it: {reload:?} {terminal:?}");

    // A drawing that is still broken: Reload tries, and the card is there again. The press did not take anything down.
    press(cx, handle, "chat-undrawn-reload");
    assert!(is_card(&looked(cx, handle)), "Reload on a drawing that still breaks leaves the card");

    // Put right, Reload draws the Thread again.
    drop(breaks);
    press(cx, handle, "chat-undrawn-reload");
    let back = looked(cx, handle);
    assert!(back.contains_key("chat-field") && back.contains_key("chat-transcript"), "Reload gave the list and the field back: {back:?}");
    assert!(!back.keys().any(|name| name.starts_with("chat-undrawn")), "and the card is gone: {back:?}");
    assert!(cx.update(|cx| view.read(cx).undrawn.is_none()));
}

#[gpui_kit::test]
fn a_row_that_cannot_be_made_makes_the_thread_a_card_in_the_next_frame(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn());
    let _breaks = Breaks::of(&[Part::Rows]);
    // The rows panic while the list lays them out: the frame that asked has empty rows, and the card is asked for once the list has let go of its own borrow.
    redrawn(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).undrawn.is_some()), "a row that panics is caught and the Thread knows it");
    let card = looked(cx, handle);
    assert!(is_card(&card), "the next frame is the card: {card:?}");
    assert!(!card.contains_key("chat-field"), "no field under it: {card:?}");
}

#[gpui_kit::test]
fn a_reload_that_breaks_leaves_the_card_with_its_buttons_and_does_not_end_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn());
    let _breaks = Breaks::of(&[Part::Frame, Part::Reload]);
    assert!(is_card(&redrawn(cx, handle, &view)));
    press(cx, handle, "chat-undrawn-reload");
    let after = looked(cx, handle);
    assert!(is_card(&after) && after.contains_key("chat-undrawn-terminal"), "the remaking broke as well and the card stays: {after:?}");
    assert!(cx.update(|cx| view.read(cx).undrawn.is_some()));
}

#[gpui_kit::test]
fn open_in_terminal_on_the_card_asks_the_window_for_the_agents_own_screen(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn());
    let asked = Rc::new(RefCell::new(0_u32));
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::OpenTerminal) {
                *asked.borrow_mut() += 1;
            }
        })
        .detach();
    });
    let _breaks = Breaks::of(&[Part::Frame]);
    assert!(is_card(&redrawn(cx, handle, &view)));
    press(cx, handle, "chat-undrawn-terminal");
    assert_eq!(*asked.borrow(), 1, "the button is the same door as the ended band's and the failed start's");
}
