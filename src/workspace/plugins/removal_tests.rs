//! A removal that did not go through is said on the card of its plugin on the page of the plugins as well as in a message of the window: the plugin that
//! the window waits on is the one that an error with no name answers, and an error that names another plugin, or could be a command's, is not its.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

const DENIED: &str = "plugin host could not remove `demo`: cannot remove /p/demo: permission denied";

fn waiting(id: &str) -> State {
    State { removing: Some(id.to_string()), ..State::default() }
}

#[test]
fn an_error_that_names_the_plugin_answers_its_removal_and_ends_the_wait() {
    let mut state = waiting("demo");
    let (plugin, why) = state.removal_answered(DENIED, Instant::now()).expect("it names its plugin");
    assert_eq!(plugin, "demo");
    assert!(why.starts_with("Cannot remove") && why.contains("permission denied"), "{why}");
    assert_eq!(state.removing, None, "the removal is answered");
    // It names its plugin, so it is the answer where no wait was kept as well.
    assert_eq!(State::default().removal_answered(DENIED, Instant::now()).map(|(plugin, _)| plugin), Some("demo".to_string()));
}

#[test]
fn an_error_with_no_name_answers_the_removal_that_waits_unless_a_command_waits_too() {
    let now = Instant::now();
    for message in ["plugin host timed out", "plugin host is not running"] {
        let mut state = waiting("demo");
        let (plugin, why) = state.removal_answered(message, now).expect(message);
        assert_eq!((plugin.as_str(), why.as_str()), ("demo", capital(message).as_str()));
        assert_eq!(state.removing, None);
        // A command that was asked a moment ago could be the one that this error is for.
        let mut busy = waiting("demo");
        busy.remember("plug", "go", now);
        assert_eq!(busy.removal_answered(message, now), None, "{message}");
        assert_eq!(busy.removing.as_deref(), Some("demo"), "the wait stands");
        // Where no removal waits there is nothing that it answers.
        assert_eq!(State::default().removal_answered(message, now), None);
    }
}

#[test]
fn an_error_for_another_plugin_or_another_kind_of_ask_is_not_the_removals() {
    let now = Instant::now();
    let mut state = waiting("demo");
    for message in ["no plugin is called `other`", "refused: nothing was asked", "plugin stopped", "timeout: the plugin did not answer in time"] {
        assert_eq!(state.removal_answered(message, now), None, "{message}");
    }
    assert_eq!(state.removing.as_deref(), Some("demo"));
    // The host that does not know the plugin that waits is told in the words that the window has for it.
    let (_, why) = state.removal_answered("no plugin is called `demo`", now).expect("the plugin that waits");
    assert_eq!(why, tr!("That plugin is not there any more."));
    assert_eq!(state.removing, None);
}

fn quiet_with_a_tab() -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    }
}

#[gpui_kit::test]
fn a_removal_that_failed_is_told_to_the_page_as_well_as_to_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    view.update(cx, |ws, _| ws.plugin_state.removing = Some("demo".to_string()));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_problem(DENIED, window, cx))).unwrap();
    let (said, messages, waiting) = view.read_with(cx, |ws, _| (ws.plugin_progress().cloned(), ws.plugin_state.toasts.shown().len(), ws.plugin_state.removing.clone()));
    let why = capital("cannot remove /p/demo: permission denied");
    assert_eq!(said, Some(PluginProgressState { what: format!("{REMOVE_PROGRESS}demo"), text: removal_stayed(&why), done: true, error: true }));
    assert_eq!(messages, 1, "the window says it, as it did");
    assert_eq!(waiting, None);
}

#[gpui_kit::test]
fn a_session_that_cannot_remove_says_so_to_the_page_too_and_waits_for_nothing(cx: &mut TestAppContext) {
    // The window has no server that reads the request, as a session that an older Cursio started has none. Said outright: the greeting of the private server and the close of the
    // test race each other, and a greeting that came first would have the window send the request and wait for an answer.
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    view.read_with(cx, |ws, _| ws.session.set_reads_for_test(&[]));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_do(PluginDo::Remove("demo".to_string()), window, cx))).unwrap();
    let (said, messages, waiting) = view.read_with(cx, |ws, _| (ws.plugin_progress().cloned(), ws.plugin_state.toasts.shown().len(), ws.plugin_state.removing.clone()));
    let said = said.expect("the page is told");
    assert!(said.what == format!("{REMOVE_PROGRESS}demo") && said.done && said.error, "{said:?}");
    assert!(said.text.chars().count() > removal_stayed("").chars().count() + 20, "the card says what to do about it: {}", said.text);
    assert_eq!(messages, 1, "and the window says it once");
    assert_eq!(waiting, None, "no request went, so none is waited for");
}
