//! Tab in the welcome: it walks the stops of the welcome and goes round, and never goes on to the window that the welcome covers (a tab and a
//! pane under the scrim, where nothing shows the keyboard and Return would press what it found there).

#[cfg(unix)]
use super::*;

/// One press of `keys` (Tab or Shift-Tab) as a person's is dispatched, and whether the keyboard is then inside a place that holds Tab.
#[cfg(unix)]
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, held: &gpui_kit::FocusHandle) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
        window.render_frame(cx);
        window.render_frame(cx);
        gpui_kit::base::active_focus_trap(window, cx).as_ref() == Some(held)
    })
    .expect("the window is open")
}

#[cfg(unix)]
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

/// The switch is ONE stop: the library's switch inside the box that takes the keyboard was a stop too, so the first press of Tab went from the
/// switch to the same switch and seemed to do nothing. Both agents are here: where one is not, `Install…` is a stop above the switch and Tab reaches it first.
#[cfg(unix)]
#[gpui_kit::test]
fn the_switch_of_the_welcome_is_one_stop_of_tab_and_not_two(cx: &mut TestAppContext) {
    let (home, places) = home_of("tab-one-switch");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (held, switch) = cx.update(|cx| {
        let view = view.read(cx);
        (view.focus.clone(), view.switch_focus.clone())
    });
    cx.update_window(handle, |_, window, cx| {
        window.focus(&held, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    // After a press: (the box has the keyboard, the box or something inside it has it).
    let after = |cx: &mut TestAppContext, keys: &str| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
            window.render_frame(cx);
            window.render_frame(cx);
            (switch.is_focused(window), switch.contains_focused(window, cx))
        })
        .expect("the window is open")
    };
    assert_eq!(after(cx, "tab"), (true, true), "the first stop of the welcome is the box of the switch");
    assert_eq!(after(cx, "tab"), (false, false), "one press on, the keyboard has left the switch (it was a second stop on the same control)");
    assert_eq!(after(cx, "shift-tab"), (true, true), "Shift-Tab comes back to the one stop");
    finish(&home);
}

/// One key-down of `keys` as a held key sends it: `is_held` is true for every one after the first.
#[cfg(unix)]
fn key_down(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str, is_held: bool) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke, is_held, prefer_character_input: false }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A held key repeats, and a repeat is nobody's second press: Space held on the switch turned it over at every repeat and left it wherever
/// the count ended (six turns from On is On), the same fault as a Return held over Start (`folders.rs`).
#[cfg(unix)]
#[gpui_kit::test]
fn a_space_that_is_held_on_the_switch_flips_it_once_and_not_at_every_repeat(cx: &mut TestAppContext) {
    let (home, places) = home_of("space-held");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.switch_focus, cx))).expect("the window is open");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    key_down(cx, handle, "space", false);
    for _ in 0..5 {
        key_down(cx, handle, "space", true);
    }
    assert!(describe(cx, &view).contains("  switch: off"), "one press turned it off and five repeats left it so: {}", describe(cx, &view));
    finish(&home);
}
