//! `/upgrade` in a Thread (`slash_doors::Door::Upgrade`): the window is asked to run the update that `Update` on the Agents page runs for the Thread's agent, by the key of its card, and nothing is
//! said to the model. An agent whose card has no update line gets one line that says so and names the way to its own screen; an agent that is none of the cards' gets the line that says the
//! command is not there. No agent runs, and nothing is updated: what the window does with the key is `workspace::agent_update_thread_tests`.

use super::menus_and_slash::{one_turn, quiet_notes, slash_window, write_and_send};
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

type Asked = Rc<RefCell<Vec<&'static str>>>;

/// What the Thread asks of the window for an update, in the order it was asked: the key of the card.
fn update_asked(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::UpdateAgent(key) = event {
                kept.borrow_mut().push(*key);
            }
        })
    });
    (asked, listening)
}

/// The conversation of an agent called `who` with one turn in it.
fn thread_of(who: &str) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-upgrade".into()) }];
    said.extend(one_turn());
    said
}

#[gpui_kit::test]
fn upgrade_asks_the_window_to_update_the_agent_of_the_card_and_is_not_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of("Claude Code"));
    let (asked, _listening) = update_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let before = quiet_notes(&terminal, cx);
        write_and_send(&view, "/upgrade", window, cx);
        assert!(said_so().is_empty(), "the word is the window's: it does not reach the model, {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as it is for a message that was sent");
        assert_eq!(quiet_notes(&terminal, cx), before, "the Thread says nothing itself: the window says how the update goes");
    })
    .unwrap();
    let card = crate::vendors::by_name("Claude Code").expect("a card").spec();
    assert!(card.update_line.is_some(), "the card has the line that the page's Update runs");
    assert_eq!(*asked.borrow(), [card.key], "the update of the agent of the card, by its key");
}

#[gpui_kit::test]
fn the_row_of_the_menu_asks_for_the_same_update(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_of("Codex"));
    let (asked, _listening) = update_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/upg", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/upgrade").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        let at = rows.iter().position(|row| row == "/upgrade").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    assert_eq!(*asked.borrow(), ["codex"], "the row asks for what the typed word asks for");
}

#[gpui_kit::test]
fn a_bare_slash_does_not_list_the_update(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, thread_of("Claude Code"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/", window, cx))).unwrap();
    cx.run_until_parked();
    let rows = cx.update(|cx| view.read(cx).offers().expect("the list is open").0);
    assert!(!rows.iter().any(|row| row == "/upgrade"), "a Return too many in a list that is walked must not begin an update: {rows:?}");
}

#[gpui_kit::test]
fn an_agent_whose_card_has_no_update_line_gets_one_line_and_asks_nothing(cx: &mut TestAppContext) {
    // Every card of a build has a line; the tenth card of the tests is the one that has none.
    crate::testkit::vendors::with_tenth(|| {
        let (_guard, handle, terminal, view) = slash_window(cx, thread_of("Tenth Agent"));
        let (asked, _listening) = update_asked(cx, &view);
        let card = crate::vendors::by_name("Tenth Agent").expect("the tenth card is among the cards inside with_tenth").spec();
        assert!(card.update_line.is_none(), "the tenth card has no update line");
        forget_told();
        cx.update_window(handle, |_, window, cx| write_and_send(&view, "/upgrade", window, cx)).unwrap();
        let (notes, way) = cx.update(|cx| (quiet_notes(&terminal, cx), view.read(cx).screen_way(cx)));
        assert_eq!(notes, [crate::chat_offer::no_update_words(card.display_name, way)], "one line that says there is none and names the way to its own screen");
        assert!(asked.borrow().is_empty(), "nothing is asked of the window: there is no line to run");
        assert!(said_so().is_empty(), "{:?}", said_so());
    });
}

#[gpui_kit::test]
fn an_agent_that_is_none_of_the_cards_gets_the_line_that_says_the_command_is_not_there(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, thread_of("Helper"));
    let (asked, _listening) = update_asked(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/upgrade", window, cx)).unwrap();
    let (notes, way) = cx.update(|cx| (quiet_notes(&terminal, cx), view.read(cx).screen_way(cx)));
    assert_eq!(notes, [crate::chat_offer::away_words_by("Helper", "upgrade", false, way)]);
    assert!(asked.borrow().is_empty());
    assert!(said_so().is_empty(), "{:?}", said_so());
}
