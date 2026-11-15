//! The keys of the card of the floating rail (`CardView::on_key`): `j` and `k` and the arrows go to the next agent and the one before,
//! Return opens the one on the card in its pane, and a key with a modifier is none of the card's, nor is any key while the reply is being
//! typed (its field takes the keys for text), nor is Return when a reply has been written and the keyboard is back on the card (a reply
//! that was written is sent by the key that sends it, never thrown away by opening the pane). The code was there before and these keys
//! had no test of their own (build99, t3: say which keys exist today with a test and do only the rest); Escape has its own, beside the
//! window's, `escape_on_pill_or_card_closes_card_or_undoes_pending`.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, KeyDownEvent};
use std::{cell::RefCell, rc::Rc};

type Heard = Rc<RefCell<Vec<RailEvent>>>;

/// A window with the card of one agent over a state that holds two, what the card said (each event, in order), the card to give the
/// keyboard to, and the key of the agent on it.
fn card_window(cx: &mut gpui_kit::TestAppContext) -> (AnyWindowHandle, Entity<CardView>, Heard, rail::Key) {
    rail::clear_slot_controls();
    let first = agent(1, Look::Working);
    let second = agent(2, Look::Idle);
    let key = first.key.clone();
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![first.clone(), second],
        card: Some(plain_card(first)),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let heard: Heard = Rc::default();
    let (handle, card) = cx.update(|cx| {
        gpui_kit::init(cx);
        let said = heard.clone();
        cx.subscribe(&state, move |_, event: &RailEvent, _| said.borrow_mut().push(event.clone())).detach();
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| CardView::new(state.clone(), window, cx))
        })
        .expect("the card's window")
    });
    (handle, card, heard, key)
}

/// One key pressed on the card's window, after a frame is drawn, as a hand would.
fn press(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(KeyDownEvent {
                keystroke: crate::testkit::keys::parse(keystroke).expect("a keystroke"),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
    })
    .unwrap();
}

/// The keyboard to the reply (`typing`) or back to the keys that move and answer.
fn give_keyboard(cx: &mut gpui_kit::TestAppContext, handle: AnyWindowHandle, card: &Entity<CardView>, typing: bool) {
    cx.update_window(handle, |_, window, cx| card.update(cx, |card, cx| card.take_keyboard(typing, window, cx))).unwrap();
}

/// Whether the card went to another agent or opened the one it shows: a reply that a key of the field sent is neither.
fn moved(heard: &Heard) -> bool {
    heard.borrow().iter().any(|event| matches!(event, RailEvent::Step(_) | RailEvent::Reveal(_)))
}

#[gpui_kit::test]
fn the_arrows_and_j_and_k_go_between_the_agents_and_return_opens_the_one_on_the_card(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let (handle, _card, heard, key) = card_window(cx);
    for (keystroke, said) in [
        ("down", RailEvent::Step(1)),
        ("j", RailEvent::Step(1)),
        ("up", RailEvent::Step(-1)),
        ("k", RailEvent::Step(-1)),
        ("enter", RailEvent::Reveal(key)),
    ] {
        heard.borrow_mut().clear();
        press(cx, handle, keystroke);
        assert_eq!(heard.borrow().as_slice(), &[said], "{keystroke}");
    }
    // The card holds ONE agent and no group, so Left and Right have nothing to fold there, and a letter that is no key of the card is none.
    for keystroke in ["left", "right", "x"] {
        heard.borrow_mut().clear();
        press(cx, handle, keystroke);
        assert!(!moved(&heard), "{keystroke}: {:?}", heard.borrow());
    }
}

#[gpui_kit::test]
fn a_key_with_a_modifier_or_a_reply_being_typed_is_none_of_the_cards(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let (handle, card, heard, _key) = card_window(cx);

    // The keys of the app (a command's chord) go on to the window: the card does not take them for its own.
    for keystroke in ["cmd-down", "cmd-j", "ctrl-j", "ctrl-k", "alt-up", "alt-enter", "cmd-enter", "ctrl-enter"] {
        press(cx, handle, keystroke);
        assert!(!moved(&heard), "{keystroke}: {:?}", heard.borrow());
    }

    // While the reply is being typed its field takes the keys for text, as a key of the card would be a letter lost from the word.
    give_keyboard(cx, handle, &card, true);
    for keystroke in ["down", "up", "j", "k", "enter"] {
        press(cx, handle, keystroke);
        assert!(!moved(&heard), "{keystroke} while typing: {:?}", heard.borrow());
    }

    // A reply that was written and not sent, the keyboard back on the card: Return does not open the pane over it, the arrows still move.
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| card.update(cx, |card, cx| card.type_text("not sent yet", window, cx))).unwrap();
    give_keyboard(cx, handle, &card, false);
    press(cx, handle, "enter");
    assert!(!moved(&heard), "Return with a reply written opened the pane: {:?}", heard.borrow());
    press(cx, handle, "down");
    assert_eq!(heard.borrow().last(), Some(&RailEvent::Step(1)), "{:?}", heard.borrow());
}
