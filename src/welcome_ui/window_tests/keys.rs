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

/// The walk of a person's Tab on the first screen, with the names that a script reads (`keyboard FILE`): the first press lands on the switch, Space turns it off, the next lands on the words
/// `Settings, Agents` under it (mended to the new fact: they are a press and a stop of the keyboard), the next on Continue, one more goes round to the switch, Shift-Tab goes back, and Enter
/// presses Continue where the keyboard is on it.
#[cfg(unix)]
#[gpui_kit::test]
fn tab_goes_from_the_switch_to_the_words_under_it_to_continue_and_round_and_shift_tab_goes_back_and_each_stop_has_its_name(cx: &mut TestAppContext) {
    let (home, places) = home_of("tab-walk");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (held, switch, next) = cx.update(|cx| {
        let view = view.read(cx);
        (view.focus.clone(), view.switch_focus.clone(), view.next_focus.clone())
    });
    let (heard, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        window.focus(&held, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    // After a press: the name that the stop has for a script, and which of the two handles has the keyboard.
    let after = |cx: &mut TestAppContext, keys: &str| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
            window.render_frame(cx);
            window.render_frame(cx);
            (crate::controls::stop_here(window), switch.is_focused(window), next.is_focused(window))
        })
        .expect("the window is open")
    };
    let on_the_switch = (Some("welcome-switch".to_string()), true, false);
    let on_the_words = (Some("welcome-agents-link".to_string()), false, false);
    let on_continue = (Some("welcome-next".to_string()), false, true);
    assert_eq!(after(cx, "tab"), on_the_switch, "the first press lands on the switch");
    tap(cx, handle, "space");
    assert!(describe(cx, &view).contains("  switch: off"), "Space turns it off, once: {}", describe(cx, &view));
    assert_eq!(after(cx, "tab"), on_the_words, "the next lands on the words of the page under the switch");
    assert_eq!(after(cx, "tab"), on_continue, "then Continue");
    assert_eq!(after(cx, "tab"), on_the_switch, "one more goes round to the switch");
    assert_eq!(after(cx, "shift-tab"), on_continue, "Shift-Tab goes back, round the other way");
    assert_eq!(after(cx, "shift-tab"), on_the_words);
    assert_eq!(after(cx, "shift-tab"), on_the_switch);
    // Enter presses Continue where the keyboard is on it; the switch is off, so nothing is written.
    assert_eq!(after(cx, "tab"), on_the_words);
    assert_eq!(after(cx, "tab"), on_continue);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    tap(cx, handle, "enter");
    assert_eq!(*heard.borrow(), [Heard::Continued { told: None, note: false }], "Enter on Continue is a press of it");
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

/// A held key repeats, and a repeat is nobody's second press: Space held on the switch turned it over at every repeat and left it wherever the count ended (six turns from On is On), the same fault
/// as a Return held over Start (`folders.rs`). A press is one flip, as the key comes up, whether it was held long or not, and the key going down turns nothing by itself.
#[cfg(unix)]
#[gpui_kit::test]
fn a_space_that_is_held_on_the_switch_flips_it_once_and_a_press_of_it_flips_it_once(cx: &mut TestAppContext) {
    let (home, places) = home_of("space-held");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.switch_focus, cx))).expect("the window is open");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    key_down(cx, handle, "space", false);
    for _ in 0..5 {
        key_down(cx, handle, "space", true);
    }
    key_up(cx, handle, "space");
    assert!(describe(cx, &view).contains("  switch: off"), "one press turned it off and five repeats left it so: {}", describe(cx, &view));
    // A press that is not held is one flip as well (down and up were two, for a person, when the key going down turned it too).
    tap(cx, handle, "space");
    assert!(describe(cx, &view).contains("  switch: on"), "{}", describe(cx, &view));
    tap(cx, handle, "enter");
    assert!(describe(cx, &view).contains("  switch: off"), "Enter turns it as Space does: {}", describe(cx, &view));
    finish(&home);
}
