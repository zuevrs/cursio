//! Tab in the Usage card while it is open (`usage_card::layer`). The scrim under the card holds the one focus handle that there is, and nothing
//! inside the card is a stop of the Tab key, so the window root's Tab (`focus_next`) had nothing of the card's to go to: it took the keyboard
//! out of the card to the first stop of the window behind the scrim, and the card, which puts itself away when the keyboard leaves it, went
//! with it. The scrim's key context, `UsageCard`, has Tab and Shift-Tab unbound in `app::bind_keys`, as the quick-entry bar and the card of
//! a permission have. These tests bind the real keys (`bind_keys`) and press them through the window's own dispatch, in the window itself
//! (the workspace is the root of it): the card is opened by a click on the foot and by the keys that a person has. How the card is put away
//! is `usage_card_away_tests`, which reads the same fixtures.

use super::panel_foot_tests::{Scaled, seed_panel, told};
use super::usage_card_tests::settle;
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window, its guard, the workspace in it, and what the foot was told (held for as long as the test runs).
pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, usage_foot::TestTold);

/// The window itself, with the real keys bound, one tab, and the Sessions panel open at the left, whose foot says what Claude told of its
/// limits. The window is the active one, as a person's is: a keyboard that leaves a card is heard only by a window that has it.
pub(super) fn scene(cx: &mut TestAppContext) -> Scene {
    let told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        seed_panel(&mut ws, 6);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(spots(cx, handle, "card-").contains_key("card-usage"), "the foot is not in the window's panel");
    (guard, handle, workspace, told)
}

/// Where the keyboard is, as these tests read it.
#[derive(Debug)]
pub(super) struct Keyboard {
    /// The card stands.
    pub(super) open: bool,
    /// The handle of the card's scrim, or something in it, has the keyboard.
    pub(super) in_card: bool,
    /// The pane that is in front has the keyboard.
    pub(super) in_pane: bool,
    /// The stop of the Tab key that has it, by its name (`controls::stop_here`), when it is on one.
    pub(super) stop: Option<String>,
}

pub(super) fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Keyboard {
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        Keyboard {
            open: ws.files.card.usage_open(),
            in_card: ws.files.card.usage.focus.as_ref().is_some_and(|held| held.is_focused(window) || held.contains_focused(window, cx)),
            in_pane: ws.focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window)),
            stop: controls::stop_here(window),
        }
    })
    .expect("the window is open")
}

/// A key as a person presses it, through the window's own dispatch (the bindings first, then the listeners), and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The card, opened by a click on the foot, as a person with a mouse does it.
pub(super) fn open_by_a_click(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    click(cx, handle, "card-usage", "card-usage");
    settle(cx, handle);
    let at = keyboard(cx, handle, workspace);
    assert!(at.open && at.in_card, "a click on the foot does not open the card with the keyboard in it: {at:?}");
}

/// Where the keyboard is after each of `presses` presses of `keys`.
fn walked(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, keys: &str, presses: usize) -> Vec<Keyboard> {
    (0..presses)
        .map(|_| {
            press(cx, handle, keys);
            keyboard(cx, handle, workspace)
        })
        .collect()
}

#[gpui_kit::test]
fn tab_and_shift_tab_with_the_card_opened_by_a_click_leave_the_keyboard_in_it_and_the_card_open(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    open_by_a_click(cx, handle, &workspace);
    for keys in ["tab", "shift-tab"] {
        let walk = walked(cx, handle, &workspace, keys, 6);
        assert!(walk.iter().all(|at| at.open && at.in_card), "{keys} took the keyboard out of the card, to the stops behind it: {walk:?}");
        assert!(walk.iter().all(|at| at.stop.is_none()), "{keys} reached a stop of the window behind the card: {walk:?}");
    }
    // The keys of the card are still the card's: Esc puts it away.
    press(cx, handle, "escape");
    assert!(!keyboard(cx, handle, &workspace).open, "Esc no longer puts the card away after Tab");
}

#[gpui_kit::test]
fn the_card_that_the_keys_of_a_person_open_keeps_tab_as_well(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    // The way to the foot with no mouse: `⌥⌘S` puts the keyboard in the Sessions panel, Tab goes on to the foot (a stop of the Tab key since
    // the foot was made), Enter presses it.
    press(cx, handle, "cmd-alt-s");
    let mut walk = vec![keyboard(cx, handle, &workspace)];
    for _ in 0..12 {
        if walk.last().is_some_and(|at| at.stop.as_deref() == Some("card-usage")) {
            break;
        }
        walk.extend(walked(cx, handle, &workspace, "tab", 1));
    }
    assert!(walk.last().is_some_and(|at| at.stop.as_deref() == Some("card-usage")), "Tab never came to the foot of the Usage: {walk:?}");
    press(cx, handle, "enter");
    let at = keyboard(cx, handle, &workspace);
    assert!(at.open && at.in_card, "Enter on the foot does not open the card with the keyboard in it: {at:?}");
    for keys in ["tab", "shift-tab"] {
        let walk = walked(cx, handle, &workspace, keys, 4);
        assert!(walk.iter().all(|at| at.open && at.in_card), "{keys} took the keyboard out of the card that Enter opened: {walk:?}");
    }
    press(cx, handle, "escape");
    let at = keyboard(cx, handle, &workspace);
    assert!(!at.open && !at.in_card && at.in_pane, "Esc does not put the card away and the keyboard back in the pane: {at:?}");
}
