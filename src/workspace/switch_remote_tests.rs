//! What the window says when the screen of an agent on another Computer goes to a Thread (`build221`, question 7).
//!
//! What a person picked on an agent's own screen (the model, how much it thinks, the mode) is read from the agent's files (`vendors::session_picks`), and those files are on
//! the computer the agent runs on: `picks_seen_on_screen` reads them for a pane of this Mac only. A pane over ssh carries back what the Thread had, and the person who typed
//! `/model` on that screen found the Thread at the old one with no word of why. The pane says it once, in the quiet line that a switch already has for what comes after it
//! (`Switching::then_says`), where something may have been picked there (a line was sent into the agent, or it was at a session) and the agent's card has a reader of its
//! files. The panes are stand-ins (`switch_back_tests`); nothing is spawned.

use super::switch_back_tests::{scene, with};
use super::*;
use gpui_kit::TestAppContext;

/// What the pane that took the place of a switched one will say once its form is up.
fn then_says(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].switching.as_ref().and_then(|held| held.then_says.clone())
}

#[gpui_kit::test]
fn a_screen_on_another_computer_says_once_that_what_was_picked_on_it_is_not_carried_to_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 90, Form::Terminal, "remote-screen", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.machine = Some("devbox".to_string());
        ws.switch_form_with(90, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        assert_ne!(thread, 90, "the press switched");
        let said = then_says(ws, thread).expect("the pane says why a pick made over there is not what the Thread has");
        assert!(said.contains("Claude Code") && said.contains("devbox"), "it names the agent and the Computer: {said}");
        assert!(said.contains("model") && said.contains("effort"), "and says what is not carried: {said}");
        assert!(!said.contains("session") && !said.contains("ACP"), "in the words of the window: {said}");
        assert_eq!(said.lines().count(), 1, "one quiet line");
    });
}

#[gpui_kit::test]
fn a_screen_on_this_computer_says_nothing_of_picks_because_they_are_read(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 91, Form::Terminal, "local-screen", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(91, None, false, window, cx);
        let thread = ws.tabs[0].focused;
        assert_ne!(thread, 91);
        // The stand-in's folder (`/tmp/project`) is not on this Mac, and a switch says so (question 4): that line is not what is looked for here, only that nothing is said of the picks.
        let said = then_says(ws, thread);
        assert!(said.as_deref().is_none_or(|words| !words.contains("not read here") && !words.contains("keeps the choices")), "its files are here, and read: nothing is said of the picks: {said:?}");
    });
}

#[gpui_kit::test]
fn a_thread_on_another_computer_that_goes_back_says_nothing_of_the_screen_it_had_not(cx: &mut TestAppContext) {
    // A Thread's switch goes to the screen only where the agent has one there (`Product::has_screen`); the words are for a screen that was used and goes to a Thread.
    let (_guard, handle, workspace) = scene(cx, 92, Form::Chat, "remote-thread", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.machine = Some("devbox".to_string());
        ws.switch_form_with(92, None, false, window, cx);
        let after = ws.tabs[0].focused;
        assert_eq!(then_says(ws, after), None, "a Thread has no picks to be read from a screen: nothing is said");
    });
}
