//! b4749: Esc, the way out of the card, puts the adapters of the agents that are here on this computer on it in the background, as Continue does: the first Thread of Claude Code, Codex or pi is as quick after Esc as
//! after Continue. Nothing is fetched by looking at the card, and nothing by a test: the call itself is a no-op there, and `FETCHED` is what the card asked for.

use super::*;

/// What the cards of this thread asked the adapters' fetch for, by the cards' keys.
fn fetched() -> Vec<&'static str> {
    FETCHED.with(|fetched| fetched.borrow().clone())
}

#[gpui_kit::test]
fn escape_puts_the_adapters_of_the_agents_that_are_here_on_the_computer_in_the_background_as_continue_does(cx: &mut TestAppContext) {
    // Claude Code is ready and Codex is only found: both go through an npm adapter. pi says it is signed out and Cursor Agent is not here: neither is given a Thread by Continue. Gemini CLI is ready and
    // goes through no package.
    let rows = vec![ready(Agent::Claude), row(Agent::Codex, true, None), signed_out(Agent::Pi), away(Agent::Cursor), ready(Agent::Gemini)];
    let wanted = vec![Agent::Claude.spec().key, Agent::Codex.spec().key];
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, WIDE);
    assert!(fetched().is_empty(), "nothing is fetched by looking at the card");
    let (heard, _listening) = listen(cx, &view);
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done], "Esc sets nothing up");
    assert_eq!(fetched(), wanted, "Esc fetches what Continue would");
}

#[cfg(unix)]
#[gpui_kit::test]
fn continue_fetches_the_same_adapters_that_escape_does(cx: &mut TestAppContext) {
    let (home, places) = home_of("skip-and-continue");
    let rows = vec![ready(Agent::Claude), row(Agent::Codex, true, None), signed_out(Agent::Pi), away(Agent::Cursor), ready(Agent::Gemini)];
    for agent in [Agent::Claude, Agent::Codex, Agent::Gemini] {
        folder_of(&home, agent);
    }
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    click(cx, handle, &view, "welcome-next");
    assert_eq!(fetched(), [Agent::Claude.spec().key, Agent::Codex.spec().key]);
    finish(&home);
}

#[gpui_kit::test]
fn escape_on_a_card_with_the_switch_off_still_fetches_for_the_switch_is_about_the_folders_of_the_agents_and_not_about_these(cx: &mut TestAppContext) {
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    click(cx, handle, &view, "welcome-switch");
    assert!(describe(cx, &view).contains("  switch: off"), "{}", describe(cx, &view));
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(fetched(), [Agent::Claude.spec().key]);
}
