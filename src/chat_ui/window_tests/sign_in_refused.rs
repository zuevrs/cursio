//! What the card of a sign-in says once the agent's own screen refused the account (`sign_in_refused`, his A1273, 2026-12-06): Gemini CLI's `Log in with Google` ends, for a personal Google account, in Google's
//! refusal on its own screen while the browser says that the sign-in went well, and the card that the person came back to said nothing of why. The screen is a stand-in (`testkit::gemini_screen`: the text of his
//! picture, fed to the emulator of the pane, and read back by `Terminal::screen_text` as it is in the app); no agent runs and the window is told by hand what the engine puts up.

use super::*;
use crate::chat::AskKind;
use crate::chat_ui::Detail;
use crate::testkit::gemini_screen;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// What the window is told of an agent that is not up yet, before the card of its sign-in.
fn not_up(who: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The card that the engine puts up for an agent that is not signed in: the way of Google, which goes to the terminal of the pane, and a key, which does not.
fn asks_to_sign_in(id: u64, who: &str) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: vec![Detail::Output("Authentication required".to_string())],
        offers: vec!["Log in with Google".to_string(), "Gemini API key".to_string()],
        shape: chat::Shape {
            notes: vec!["Log in with your Google account".to_string(), "Use an API key with Gemini Developer API".to_string()],
            ways: vec![chat::WAY_AT_TERMINAL.to_string(), chat::WAY_AUTHENTICATE.to_string()],
            sign_in: true,
            ..chat::Shape::default()
        },
    }
}

/// A Thread of `who` that is not signed in, where the person chose the way that opens the agent's own screen, went through it (it printed `screen` and the person left it) and is back at the card
/// that the engine puts up again. What the card's notes say, and the pane's terminal, for the facts that ask it.
fn back_from_the_screen(cx: &mut TestAppContext, who: &str, screen: Vec<u8>) -> (Vec<String>, bool) {
    let mut said = not_up(who);
    said.push(asks_to_sign_in(51, who));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&[Event::Answered { id: 51, label: Some("Log in with Google".into()), ok: true }, Event::Login { on: true }], cx);
                Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), &screen);
                terminal.hears(&[Event::Login { on: false }], cx);
            });
            // The agent is begun again and asks again, as the engine does when the sign-in left it signed out.
            let mut again = not_up(who);
            again.push(asks_to_sign_in(52, who));
            terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card of the sign-in is up again");
            let mut spec = view.read(cx).ask_spec(&ask, ix, cx);
            view.read(cx).sign_in_opens(&ask, &mut spec, cx);
            view.read(cx).sign_in_refused_notes(&mut spec, cx);
            let refused = crate::vendors::by_name(who).is_some_and(crate::sign_in_refused::is_refused);
            (spec.notes.clone(), refused)
        })
        .unwrap()
}

const GEMINI: &str = "Gemini CLI";

#[gpui_kit::test]
fn the_card_the_person_comes_back_to_tells_what_google_said_and_what_is_left(cx: &mut TestAppContext) {
    let (notes, refused) = back_from_the_screen(cx, GEMINI, gemini_screen::screen());
    assert!(refused, "the screen that the person left carried the refusal of Google, and the window kept it");
    assert_eq!(notes.len(), 3, "the card's own line, what Google said, and what is left: {notes:?}");
    assert_eq!(notes[0], crate::chat_ui::ask_card::SIGN_IN_NOTE);
    // Google's sentence is told as Google's, whole, with its address.
    assert!(notes[1].contains(gemini_screen::REFUSAL), "{notes:?}");
    assert!(notes[1].contains("https://antigravity.google"), "{notes:?}");
    // What still works, as the agent offers it, and the agent that Google names.
    for word in ["Gemini API key", "Vertex AI", "Antigravity"] {
        assert!(notes[2].contains(word), "{word} is named in what is left: {notes:?}");
    }
}

#[gpui_kit::test]
fn a_screen_that_went_well_leaves_the_card_as_it_was(cx: &mut TestAppContext) {
    let (notes, refused) = back_from_the_screen(cx, GEMINI, gemini_screen::bytes_of(&gemini_screen::SIGNED_IN_LINES));
    assert!(!refused, "nothing was refused");
    assert_eq!(notes, [crate::chat_ui::ask_card::SIGN_IN_NOTE], "the card says what it said before: Sign in to use it here");
}

#[gpui_kit::test]
fn a_failure_of_the_sign_in_that_is_not_googles_refusal_is_told_in_the_agents_own_words(cx: &mut TestAppContext) {
    // The same screen with another line under its menu: the agent's own words of why it failed, as the screen printed them.
    let mut lines: Vec<&str> = gemini_screen::LINES[..15].to_vec();
    lines.extend(["  Failed to sign in. Message: the project is not set", "  (Use Enter to select)"]);
    let (notes, refused) = back_from_the_screen(cx, GEMINI, gemini_screen::bytes_of(&lines));
    assert!(refused, "the screen that the person left said that the sign-in failed, and the window kept it");
    assert_eq!(notes.len(), 3, "the card's own line, what the agent said, and what is left: {notes:?}");
    assert_eq!(notes[0], crate::chat_ui::ask_card::SIGN_IN_NOTE);
    assert!(notes[1].contains("the project is not set") && !notes[1].contains("no longer supported"), "the agent's words and not Google's sentence: {notes:?}");
    for word in ["Gemini API key", "Vertex AI"] {
        assert!(notes[2].contains(word), "{word} is named in what is left: {notes:?}");
    }
    assert!(crate::sign_in_refused::said(crate::vendors::VendorId::Gemini).is_some_and(|said| said == "the project is not set"));
}

#[gpui_kit::test]
fn the_screen_of_another_agent_is_not_read_for_the_refusal_of_this_one(cx: &mut TestAppContext) {
    let (notes, refused) = back_from_the_screen(cx, "Claude Code", gemini_screen::screen());
    assert!(!refused && !crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini), "only Gemini CLI's screen is read for it");
    assert_eq!(notes, [crate::chat_ui::ask_card::SIGN_IN_NOTE]);
}

#[gpui_kit::test]
fn a_thread_of_the_agent_that_comes_up_signed_in_takes_the_refusal_back(cx: &mut TestAppContext) {
    let (_, refused) = back_from_the_screen(cx, GEMINI, gemini_screen::screen());
    assert!(refused);
    // A way that works is gone through (an API key), and the Thread is up: what the screen said is no longer so, and the card of the next sign-in does not say it.
    let mut said = not_up(GEMINI);
    said.push(Event::Hello { who: GEMINI.into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
    let (_guard, _handle, _terminal, _view) = chat_window(cx, true, said);
    assert!(!crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini), "a Thread of the agent came up ready");
}

/// What the engine tells a Thread whose start Google refused (`Engine::account_refused`): Google's sentence, and under it what still works.
fn refusal_as_the_engine_tells_it() -> String {
    format!("no session: {}", crate::firstrun::refused_words(crate::vendors::VendorId::Gemini.spec()).join("\n"))
}

/// Whether a Thread of `who` that ended its start with `words` left the window holding that the account of Gemini CLI was refused.
fn refused_after(cx: &mut TestAppContext, who: &str, words: &str) -> bool {
    let mut said = not_up(who);
    said.push(Event::Note { text: words.to_string(), bad: true });
    said.push(Event::Over);
    let (_guard, _handle, _terminal, _view) = chat_window(cx, true, said);
    crate::sign_in_refused::is_refused(crate::vendors::VendorId::Gemini)
}

#[gpui_kit::test]
fn a_start_that_ended_in_googles_refusal_is_kept_as_the_refusal_of_its_screen_is(cx: &mut TestAppContext) {
    // The person is signed in, so no card that asks to sign in comes to say it: the page of the agent in Settings and the window's memory of the agents that cannot be started learn it from the words
    // that the start ended with.
    assert!(refused_after(cx, GEMINI, &refusal_as_the_engine_tells_it()), "the Thread ended with Google's refusal of the account");
}

#[gpui_kit::test]
fn the_same_words_in_a_thread_of_another_agent_and_other_words_in_gemini_cli_are_no_refusal(cx: &mut TestAppContext) {
    assert!(!refused_after(cx, "Claude Code", &refusal_as_the_engine_tells_it()), "only a Thread of Gemini CLI says what its provider refused");
    assert!(!refused_after(cx, GEMINI, "no session: Internal error (the connection was reset)"), "a start that ended for another reason refused nothing");
}
