//! A toast that carries an action (`ui.toast { action: { label, command } }`) has a quiet button in its pill: a press runs that command of the plugin,
//! once, and the toast goes. A toast with none is the pill it always was, and a plugin that says no action is unchanged. The window has no server to
//! answer, so what the press asked for is read from what the window remembers having asked (`State::asked_lately`).

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::TestAppContext;

/// A window with one message up, from the plugin `plug`, with the action or with none. It has a tab: a window with none is the empty window, which
/// has no messages over it.
fn with_toast(action: Option<ToastAction>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.plugin_state.toasts.offer("plug", "Plug", Level::Info, "Saved", Some("3 files"), action, Instant::now()).expect("the message is let in");
        ws
    }
}

#[gpui_kit::test]
fn a_toast_with_an_action_has_a_button_whose_press_runs_the_command_once_and_takes_the_toast_away(cx: &mut TestAppContext) {
    let action = ToastAction { label: "Undo".to_string(), command: "undo".to_string() };
    let (_guard, handle, view) = window(cx, with_toast(Some(action)));
    let names = spots(cx, handle, "plugin-toast");
    assert!(names.contains_key("plugin-toast-0") && names.contains_key("plugin-toast-action-0"), "the pill and its button are drawn: {names:?}");
    click(cx, handle, "plugin-toast", "plugin-toast-action-0");
    assert_eq!(
        view.read_with(cx, |ws, _| ws.plugin_state.asked_lately()),
        [("plug".to_string(), "undo".to_string())],
        "the command was asked of the plugin, once: the pill's own click did not take the press as well"
    );
    assert!(view.read_with(cx, |ws, _| ws.plugin_state.toasts.shown().is_empty()), "and the message went");
    assert!(spots(cx, handle, "plugin-toast").is_empty(), "nothing of it is drawn any more");
}

#[gpui_kit::test]
fn a_toast_with_no_action_is_drawn_as_it_was_and_a_press_on_it_only_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, with_toast(None));
    let names = spots(cx, handle, "plugin-toast");
    assert!(names.contains_key("plugin-toast-0"), "{names:?}");
    assert!(!names.keys().any(|name| name.starts_with("plugin-toast-action")), "no button where there is no action: {names:?}");
    click(cx, handle, "plugin-toast", "plugin-toast-0");
    assert!(view.read_with(cx, |ws, _| ws.plugin_state.toasts.shown().is_empty()), "the press took it away");
    assert!(view.read_with(cx, |ws, _| ws.plugin_state.asked_lately().is_empty()), "and no command was asked of any plugin");
}

#[test]
fn a_message_with_a_button_stays_twice_as_long_and_the_label_is_cut_where_it_is_long() {
    let mut toasts = Toasts::default();
    let t0 = Instant::now();
    let long = "A label that goes on and on and on".to_string();
    let with = toasts.offer("a", "A", Level::Info, "fine", None, Some(ToastAction { label: long.clone(), command: "go".to_string() }), t0).unwrap();
    assert_eq!(toasts.next_due(), Some(t0 + Duration::from_secs(8)), "four seconds, twice");
    let shown = toasts.shown().iter().find(|toast| toast.id == with).unwrap();
    assert_eq!(shown.action.as_ref().map(|action| action.command.as_str()), Some("go"), "the command is kept whole");
    assert!(shown.action.as_ref().is_some_and(|action| action.label.chars().count() <= ACTION_SHOWN && action.label != long), "the label is cut");
    toasts.dismiss(with);
    let error = toasts.offer("b", "B", Level::Error, "bad", None, Some(ToastAction { label: "Retry".to_string(), command: "retry".to_string() }), t0).unwrap();
    // Mended to the new fact: an error is put away by the person and by no timer, with a button or without one (it was six seconds, twice).
    assert_eq!(toasts.next_due(), None, "an error with a button stays too, until it is put away");
    toasts.dismiss(error);
    toasts.offer("c", "C", Level::Info, "plain", None, None, t0).unwrap();
    assert_eq!(toasts.next_due(), Some(t0 + Duration::from_secs(4)), "no button, as before");
}
