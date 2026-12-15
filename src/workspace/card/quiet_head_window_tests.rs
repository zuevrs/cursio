//! What waits in the head of the Files and Changes panel (`quiet::WAITING`) is brought by the keyboard as it is by the pointer: the keyboard on any stop of the head is the keyboard in the head
//! (`Workspace::head_has_keys`), a head that the keyboard is not in has none, and every stop that the list of the head's stops names is a stop that the head really draws, so that a tool that
//! is renamed or added does not leave the keyboard out.

use super::panel_window_tests::{Project, files_window};
use crate::config::InterfaceStyle;
use crate::workspace::popover_kit::spots;
use crate::workspace::quiet::HEAD_STOPS;
use gpui_kit::{AppContext as _, TestAppContext};

#[gpui_kit::test]
fn the_keyboard_on_any_stop_of_the_head_is_the_keyboard_in_the_head_and_off_the_head_it_is_not(cx: &mut TestAppContext) {
    let project = Project::make("quiet-head");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    // The head is drawn, and each control of it is read by the name that it is drawn under, which is the name of its stop. The stops that the window keeps would prove nothing here: asking whether the
    // keyboard is in the head makes one for every name of the list. The cross is not drawn where the bar's own button is over the head, so it is the one that may be missing.
    let drawn = spots(cx, handle, "");
    for stop in HEAD_STOPS.into_iter().filter(|stop| *stop != "files-close") {
        assert!(drawn.contains_key(stop), "the head draws a control called {stop}: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    let in_head = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).head_has_keys(window, cx)).expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.blur(cx)).expect("the window is open");
    assert!(!in_head(cx), "the keyboard is nowhere in the window: not in the head");
    for stop in HEAD_STOPS {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| ws.card_stop_handle(stop, cx).focus(window, cx));
        })
        .expect("the window is open");
        assert!(in_head(cx), "the keyboard is on {stop}: in the head");
        cx.update_window(handle, |_, window, cx| window.blur(cx)).expect("the window is open");
        assert!(!in_head(cx), "and when it goes it is not");
    }
}
