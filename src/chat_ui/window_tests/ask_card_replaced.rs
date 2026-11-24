//! A card is of an ask by what the ask IS (b4023). The draft of the card (what is picked in it, what is written) belongs to the card it was made on; a card that the program replaces with a
//! new ask of the same number (the program was run again and counts from 1), at the same place of a set, is a card of its own, and starts from nothing: a pick of the one that went is no
//! pick of the one that stands there now.

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;

/// The first question of a set of two, as the program tells it under the number 31, with the words of `title`.
fn of_a_set(title: &str) -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: title.into(),
        details: vec![],
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape { free: Some("Other".into()), kept: true, step: Some((0, 2)), ..chat::Shape::default() },
    }
}

/// The words of the ask that waits, as the conversation holds it.
fn asked_title(terminal: &Entity<Terminal>, cx: &App) -> Option<String> {
    terminal.read(cx).chat().and_then(|log| log.asked().map(|ask| ask.title.clone()))
}

#[gpui_kit::test]
fn a_card_that_a_new_ask_of_its_number_replaces_has_none_of_the_picks_of_the_card_that_went(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, of_a_set("Which screenshot?"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).ask.draft.picks, [1], "the row is picked on the card");
    })
    .unwrap();

    // The program that was run again asks something else under the same number and at the same place: the card that waited is the new one.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[of_a_set("Which log?")], cx));
        assert_eq!(asked_title(&terminal, cx).as_deref(), Some("Which log?"), "the new ask took the place of the old one");
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        drawn_at(window, cx, 900.0);
        let draft = view.read(cx).ask.draft.clone();
        assert!(draft.picks.is_empty(), "nothing is picked on the new card: {draft:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_is_told_again_in_its_own_words_keeps_its_picks(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, of_a_set("Which screenshot?"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        drawn_at(window, cx, 900.0);
        terminal.update(cx, |terminal, cx| terminal.hears(&[of_a_set("Which screenshot?")], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).ask.draft.picks, [1], "the same ask told again is the same card");
    })
    .unwrap();
}
