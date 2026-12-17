//! A choice of several, which the card of the rail does not draw (`ChatView::rail_offers`: the ticks are sent together, in the Thread). A press that still comes for one of its rows is
//! given nothing: the agent is told nothing, the ticks that the person made in the Thread's own card stay as they were, and what the Thread sends afterwards is those ticks, in one answer,
//! once. The old card of the rail lost the tick and the agent got the empty list. The Thread is a real one over a session of this process; no agent runs, and what the Thread tells
//! the agent is read from `said_so`.

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;
use crate::workspace::notify_actions::Declined;

/// The number of the ask of `parts`.
const ASK: u64 = 57;

/// Three offers to tick as many of as the person likes, and a row for words of their own.
fn parts() -> Event {
    Event::Ask {
        id: ASK,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: vec![],
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: chat::Shape { multi: true, free: Some("Other (type your own)".into()), ..chat::Shape::default() },
    }
}

/// The offers that are ticked in the card of the Thread now.
fn ticked(view: &Entity<ChatView>, cx: &App) -> Vec<usize> {
    view.read(cx).ask.draft.picks.clone()
}

#[gpui_kit::test]
fn a_press_from_the_rail_on_a_choice_of_several_tells_the_agent_nothing_and_moves_no_tick(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        assert_eq!(view.read(cx).rail_offers(ASK, cx), None, "the rail has no rows of it to press");
        // Two of the three are ticked in the card of the Thread.
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        assert_eq!(ticked(&view, cx), vec![0, 2]);
        // A press that comes for a row of it all the same (a card of the rail that was drawn before, a script) is given nothing, whichever row it is for and whatever the row said.
        for (at, label) in [(0, "ALPHA"), (1, "BRAVO"), (2, "CHARLIE"), (3, "Other (type your own)"), (1, "ALPHA")] {
            let said = view.update(cx, |view, cx| view.answer_from_rail(ASK, at, label, cx));
            assert_eq!(said, Err(Declined::Changed), "the press for {label:?} at {at}");
        }
        assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
        assert_eq!(ticked(&view, cx), vec![0, 2], "the ticks are the person's, as they were");
        assert!(!view.read(cx).ask.draft.sent, "and the card was not shut");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_thread_sends_after_a_press_from_the_rail_was_declined_is_the_ticks_exactly_and_goes_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts());
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        assert_eq!(view.update(cx, |view, cx| view.answer_from_rail(ASK, 1, "BRAVO", cx)), Err(Declined::Changed));
        // `Continue` in the Thread, twice: the second is no answer.
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(
            matches!(said_so().as_slice(), [chat::Input::Pick { ask: ASK, chosen, text: None }] if chosen == &[0, 2]),
            "the two ticks, in one answer, and not the empty list: {:?}",
            said_so()
        );
        // A press from the rail after that is a press on a card whose answer went: it is refused as answered, and sends nothing.
        assert_eq!(view.update(cx, |view, cx| view.answer_from_rail(ASK, 2, "CHARLIE", cx)), Err(Declined::Answered));
        assert_eq!(said_so().len(), 1, "one answer, and no other: {:?}", said_so());
    })
    .unwrap();
}
