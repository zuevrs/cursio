//! A yes that the host would not take because the plugin was written again after the card was read: the window knows which yes it was the answer to, tells the page to read the card again, and does not
//! take it for the failure of a command. The answer that names a plugin that no yes waits for is nobody's.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

const REFUSED: &str = "plugin `demo` changed since you looked at it, so it was not turned on: look at it again";

fn waiting(id: &str, now: Instant) -> State {
    let mut state = State::default();
    state.turn_on_asked(id, now);
    state
}

#[test]
fn the_refusal_that_names_a_plugin_answers_the_yes_that_waited_for_it_and_ends_the_wait() {
    let now = Instant::now();
    let mut state = waiting("demo", now);
    assert_eq!(state.turn_on_answered(REFUSED, now), Some(NotTurnedOn::Changed("demo".to_string())));
    assert_eq!(state.turn_on_answered(REFUSED, now), None, "one yes has one answer");
}

#[test]
fn a_refusal_is_the_answer_to_the_yes_of_its_own_plugin_and_to_no_other() {
    let now = Instant::now();
    let mut state = waiting("other", now);
    assert_eq!(state.turn_on_answered(REFUSED, now), None, "no yes waits for `demo`");
    state.turn_on_asked("demo", now);
    // A command that was asked of some plugin a moment ago does not take it: the refusal names its plugin.
    state.remember("plug", "go", now);
    assert_eq!(state.turn_on_answered(REFUSED, now), Some(NotTurnedOn::Changed("demo".to_string())));
    assert_eq!(state.asked_lately(), vec![("plug".to_string(), "go".to_string())], "the command still waits for its own answer");
    assert_eq!(state.turning_on.len(), 1, "the yes for the other plugin still waits");
}

#[test]
fn a_host_that_does_not_know_the_plugin_answers_its_yes_and_only_where_it_names_it() {
    let now = Instant::now();
    let mut state = waiting("demo", now);
    for message in ["no plugin is called `other`", "plugin stopped", "refused: nothing was asked", "plugin host timed out"] {
        assert_eq!(state.turn_on_answered(message, now), None, "{message}");
    }
    assert_eq!(state.turn_on_answered("no plugin is called `demo`", now), Some(NotTurnedOn::Gone("demo".to_string())));
    assert!(state.turning_on.is_empty());
}

#[test]
fn a_yes_that_got_no_answer_in_time_is_not_waited_for_and_a_second_yes_on_a_plugin_is_the_same_wait() {
    let now = Instant::now();
    let mut state = waiting("demo", now);
    state.turn_on_asked("demo", now);
    assert_eq!(state.turning_on.len(), 1);
    assert_eq!(state.turn_on_answered(REFUSED, now + ASKED_FOR + Duration::from_secs(1)), None, "the answer came too late to be for it");
    assert!(state.turning_on.is_empty());
}

fn quiet_with_a_tab() -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws
    }
}

/// What the window tells its shell from now on, as the names of the plugins that it says were not turned on.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<String>>> {
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::PluginNotTurnedOn(plugin) = event {
                log.borrow_mut().push(plugin.clone());
            }
        })
        .detach();
    });
    told
}

#[gpui_kit::test]
fn a_refusal_of_a_yes_tells_the_shell_which_card_to_read_again_and_puts_no_message_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    let told = listen(cx, &view);
    view.update(cx, |ws, _| ws.plugin_state.turn_on_asked("demo", Instant::now()));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_problem(REFUSED, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*told.borrow(), vec!["demo".to_string()]);
    let (messages, progress) = view.read_with(cx, |ws, _| (ws.plugin_state.toasts.shown().len(), ws.plugin_progress().cloned()));
    assert_eq!((messages, progress), (0, None), "the card says it, and not a message about a command");
    // The same words again, with no yes waiting for them any more, are nobody's: nothing is told and nothing is said.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_problem(REFUSED, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(*told.borrow(), vec!["demo".to_string()]);
    assert_eq!(view.read_with(cx, |ws, _| ws.plugin_state.toasts.shown().len()), 0, "a late refusal is not the failure of a command either");
}

#[gpui_kit::test]
fn the_press_on_turn_on_is_what_the_window_waits_on_for_the_refusal(cx: &mut TestAppContext) {
    // What the window asked is remembered at the press, before any answer can come: read at once, so that no answer of a server of the test is in the way.
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_do(PluginDo::Enable("demo".to_string()), window, cx))).unwrap();
    let waiting = view.read_with(cx, |ws, _| ws.plugin_state.turning_on.iter().map(|(plugin, _)| plugin.clone()).collect::<Vec<_>>());
    assert_eq!(waiting, vec!["demo".to_string()], "an answer that names the plugin is for this yes");
}

#[gpui_kit::test]
fn the_press_that_names_the_folder_the_card_showed_is_waited_on_for_the_refusal_as_the_other_is(cx: &mut TestAppContext) {
    // The host holds such a yes to the folder that was shown and refuses one that was written again since, in the words that the other is refused in: so this press is remembered, and its refusal answers it.
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.plugin_do(PluginDo::EnableReviewed { id: "demo".to_string(), reviewed: "m1:r1".to_string() }, window, cx))
    })
    .unwrap();
    let waiting = view.read_with(cx, |ws, _| ws.plugin_state.turning_on.iter().map(|(plugin, _)| plugin.clone()).collect::<Vec<_>>());
    assert_eq!(waiting, vec!["demo".to_string()], "an answer that names the plugin is for this yes");
}

#[gpui_kit::test]
fn a_plugin_that_was_taken_away_is_said_so_for_its_own_yes_and_no_command_is_blamed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, quiet_with_a_tab());
    let told = listen(cx, &view);
    view.update(cx, |ws, _| {
        ws.plugin_state.turn_on_asked("demo", Instant::now());
        // A command of another plugin was asked a moment ago, and is the one that an error with no name would have been laid to.
        ws.plugin_state.remember("plug", "go", Instant::now());
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.plugin_problem("no plugin is called `demo`", window, cx))).unwrap();
    cx.run_until_parked();
    let (shown, asked) = view.read_with(cx, |ws, _| (ws.plugin_state.toasts.shown().to_vec(), ws.plugin_state.asked_lately()));
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!((shown[0].plugin.as_str(), shown[0].name.as_str()), ("demo", "demo"), "it is the message of the plugin whose yes it was");
    assert_eq!(shown[0].title, tr_f!("{name} was not turned on", name = "demo"));
    assert_eq!(shown[0].sub.as_deref(), Some(tr!("That plugin is not there any more.")));
    assert!(!shown[0].title.contains("did not run") && !shown[0].sub.as_deref().unwrap_or("").contains("did not run"), "{shown:?}");
    assert_eq!(asked, vec![("plug".to_string(), "go".to_string())], "the command of the other plugin was not given another's failure");
    assert!(told.borrow().is_empty(), "no card is asked for: there is no plugin to read again");
}
