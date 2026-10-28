//! The card of the tool programs that a folder's own files name (`acp::folder_tools`, `ask_card::folder_tools`): the program asks it once in
//! the Thread, before the agent begins, as a question of two offers, `Allow` and `Not now`, that say the two ways of a permission. It is
//! drawn as a permission is: the question and its quiet line, the sunken block of what would run, and the two buttons, with no row to pick
//! from. Each button answers by its own offer, and a key that is not a deliberate press allows nothing.

use super::*;
use crate::chat_ui::ask_card::Act;

/// What the program asks: two programs, each as it would run, and the two ways.
fn programs_ask() -> Event {
    Event::Ask {
        id: 4,
        what: AskKind::Question,
        title: "This folder starts 2 tool programs for the agent: db, files.\n\nThe agent starts them with your rights.".into(),
        details: vec![
            Detail::Output("db: /opt/db/server --port 4000 (environment: TOKEN)".into()),
            Detail::Output("files: /opt/files/server".into()),
        ],
        offers: vec!["Allow".into(), "Not now".into()],
        shape: chat::Shape { ways: vec!["allow_once".into(), "reject_once".into()], ..chat::Shape::default() },
    }
}

/// A window whose Thread is waiting for the word of the person on the folder's programs, the card up and the field holding the keyboard.
/// `look` is what is done in it. The window lets go of the lock that the window tests share when this returns, so a test that wants two
/// windows asks twice (a guard kept to the end of the test would be waited for by the second window for ever).
fn on_card<R>(cx: &mut TestAppContext, look: impl FnOnce(&mut Window, &mut App, &Entity<ChatView>) -> R) -> R {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![programs_ask()]);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| look(window, cx, &view)).unwrap()
}

/// What was told to the program as the answer of card 4.
fn answers() -> Vec<Option<usize>> {
    said_so()
        .iter()
        .filter_map(|said| match said {
            chat::Input::Answer { ask: 4, choice } => Some(*choice),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_card_is_a_permissions_two_buttons_over_the_block_of_what_would_run_and_has_no_row(cx: &mut TestAppContext) {
    on_card(cx, |window, cx, _view| {
        for width in [900.0, 410.0] {
            let boxes = drawn_at(window, cx, width);
            let when = format!("at {width} points");
            let names = names_with(&boxes, "chat-ask-4");
            let card = *boxes.get("chat-ask-4").unwrap_or_else(|| panic!("the card is drawn {when}: {names:?}"));
            for name in ["chat-ask-4-0", "chat-ask-4-1", "chat-ask-4-code"] {
                assert!(boxes.contains_key(name), "{name} is drawn {when}: {names:?}");
            }
            for name in ["chat-ask-4-skip", "chat-ask-4-send", "chat-ask-4-2", "chat-ask-session-4"] {
                assert!(!boxes.contains_key(name), "{name} is not drawn {when}: a permission's buttons, no rows, no Always: {names:?}");
            }
            let (not_now, allow, code) = (boxes["chat-ask-4-1"], boxes["chat-ask-4-0"], boxes["chat-ask-4-code"]);
            assert!(allow.0 > not_now.0, "Allow is the last, the primary button, at the right of Not now {when}: {allow:?} {not_now:?}");
            for (name, at) in [("Not now", not_now), ("Allow", allow)] {
                assert!(at.0 >= card.0 - 0.5 && at.0 + at.2 <= card.0 + card.2 + 0.5, "{name} is inside the card {when}: {at:?} in {card:?}");
                assert!(at.1 >= code.1 + code.3 - 0.5, "{name} is under the block of what would run {when}: {at:?} under {code:?}");
            }
        }
    });
}

#[gpui_kit::test]
fn allow_tells_the_first_offer_and_not_now_and_a_let_go_tell_the_second(cx: &mut TestAppContext) {
    on_card(cx, |window, cx, view| {
        assert!(said_so().is_empty(), "nothing is told before a press");
        view.update(cx, |view, cx| view.ask_act(Act::Allow, window, cx));
        assert_eq!(answers(), [Some(0)], "Allow is the offer `Allow`: {:?}", said_so());
    });
    for (name, act) in [("Not now", Act::Reject), ("a let go of", Act::Skip)] {
        on_card(cx, |window, cx, view| {
            view.update(cx, |view, cx| view.ask_act(act, window, cx));
            assert_eq!(answers(), [Some(1)], "{name} is the offer `Not now`, so the agent begins with Cursio's own tools: {:?}", said_so());
        });
    }
}

#[gpui_kit::test]
fn a_press_on_the_button_answers_by_its_own_offer(cx: &mut TestAppContext) {
    for (button, offer) in [("chat-ask-4-1", 1), ("chat-ask-4-0", 0)] {
        on_card(cx, |window, cx, _view| {
            let _ = drawn_at(window, cx, 900.0);
            click_on(window, cx, button);
            assert_eq!(answers(), [Some(offer)], "{button}: {:?}", said_so());
        });
    }
}

#[gpui_kit::test]
fn a_key_that_is_no_deliberate_press_allows_nothing(cx: &mut TestAppContext) {
    on_card(cx, |window, cx, _view| {
        // The Enter that was meant for the field, a digit and a letter that name a row of any other card: none of them is the press of a button.
        for key in ["enter", "space", "1", "2", "a", "y"] {
            window.press(key, cx);
        }
        assert!(answers().is_empty(), "no key allowed the programs: {:?}", said_so());
    });
}
