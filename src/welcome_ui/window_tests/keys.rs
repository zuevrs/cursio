//! Tab in the welcome: it walks the stops of the welcome and goes round, and never goes on to the window that the welcome covers (a tab and a
//! pane under the scrim, where nothing shows the keyboard and Return would press what it found there).

use super::*;

/// One press of `keys` (Tab or Shift-Tab) as a person's is dispatched, and whether the keyboard is then inside a place that holds Tab.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, held: &gpui_kit::FocusHandle) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke::parse(keys).expect("a keystroke"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        gpui_kit::base::active_focus_trap(window, cx).as_ref() == Some(held)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn tab_in_the_welcome_keeps_the_keyboard_in_the_welcome(cx: &mut TestAppContext) {
    let (home, places) = home_of("tab-held");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places), WIDE);
    let held = cx.update(|cx| view.read(cx).focus.clone());
    cx.update_window(handle, |_, window, cx| {
        window.focus(&held, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for press in 1..=10 {
        assert!(pressed(cx, handle, "tab", &held), "after {press} presses of Tab the keyboard is not held in the welcome");
    }
    for press in 1..=10 {
        assert!(pressed(cx, handle, "shift-tab", &held), "after {press} presses of Shift-Tab the keyboard is not held in the welcome");
    }
    finish(&home);
}
