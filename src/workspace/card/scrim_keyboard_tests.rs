//! A layer that takes the keyboard when it opens gives it back to the window when it goes, by whichever way it goes: no shortcut is dead after
//! it. The fault that these guard against is the one of the sheets of a task and of the Usage card that stood over the foot of the Sessions panel until
//! `build280_subscriptions_place` (`tasks/click_away_tests.rs`): a press beside a window-sized layer that tracks a focus handle puts the layer away (the keyboard goes to the pane)
//! and then GPUI, which gives the focus to a tracked element after the element's own listeners have run, gives it to the handle of the layer that
//! is gone, and every shortcut is dead until the next click on a pane. Three doors had not been measured, and each is read as a person uses it:
//!
//! * the menu that marks a pane (`rail_menus.rs`, the tests below) IS such a layer: a press anywhere else puts it away. It is safe because the
//!   window's own frame (`Workspace::render`) gives the keyboard back to the pane when `mark_focus` holds it and no menu is open, and not because
//!   the press says `prevent_default`. Without that line of `render` the first test below fails with the keyboard in the menu's handle, and
//!   `window.prevent_default()` in the two press listeners of the menu would keep it as well;
//! * the sheet in which a pull request is made (`scrim_keyboard_ship_tests.rs`) is not such a layer: no press beside it puts it away;
//! * the change and the file that are looked at, also beside a Thread (`scrim_keyboard_peek_tests.rs`), are not either: they have no listener of
//!   a press at all.
//!
//! Each test opens the layer, presses where a person would, reads where the keyboard is, and presses a shortcut of the window (`⌥⌘S`: with the
//! keyboard in a handle that is not in the window, nothing happens). The helpers are shared by the three files.

use super::panel_foot_tests::Scaled;
use super::scene_tests::{press, scene};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, FocusHandle, MouseButton, TestAppContext};

/// The window is drawn twice, so that what a press leaves behind is what the next frame meets.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A press and a let-go of `button` at a point of the window, then the frames after it.
pub(super) fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, button: MouseButton, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Where the keyboard is, as these tests read it.
#[derive(Debug)]
pub(super) struct Where {
    /// One of the handles that the layer holds, or something in it, has the keyboard.
    pub(super) in_layer: bool,
    /// The pane in front has the keyboard.
    pub(super) in_pane: bool,
    /// The stop of the Tab key that has it, by its name (`controls::stop_here`), when it is on one.
    pub(super) stop: Option<String>,
}

pub(super) fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, held: &[FocusHandle]) -> Where {
    cx.update_window(handle, |_, window, cx| Where {
        in_layer: held.iter().any(|held| held.is_focused(window) || held.contains_focused(window, cx)),
        in_pane: workspace.read(cx).focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window)),
        stop: controls::stop_here(window),
    })
    .expect("the window is open")
}

/// The keyboard is in the window and not in the handle of a layer that is gone: the key that opens the Sessions puts the keyboard in their filter, and Escape puts them away
/// again, so that the next round of a test begins as this one did.
pub(super) fn assert_shortcuts_work(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, what: &str) {
    press(cx, handle, "cmd-alt-s");
    let in_the_filter = cx
        .update_window(handle, |_, window, cx| workspace.read(cx).files.card.filter_field().is_some_and(|field| field.read(cx).focus.is_focused(window)))
        .expect("the window is open");
    assert!(in_the_filter, "{what}: a shortcut of the window did nothing, the keyboard is not in the window: {:?}", at(cx, handle, workspace, &[]));
    press(cx, handle, "escape");
}

/// The keyboard goes back to the pane, as the next round of a test begins.
pub(super) fn back_to_the_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// A layer as these tests see it: whether it stands, and every focus handle that it holds (the keyboard goes to one of them when it opens).
pub(super) struct Layer {
    pub(super) held: Vec<FocusHandle>,
    pub(super) stands: fn(&Workspace) -> bool,
}

impl Layer {
    pub(super) fn stands(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
        cx.update(|cx| (self.stands)(workspace.read(cx)))
    }

    /// It has the keyboard now, as it does just after it opens.
    pub(super) fn has_the_keyboard(&self, cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, what: &str) {
        let here = at(cx, handle, workspace, &self.held);
        assert!(self.stands(cx, workspace) && here.in_layer, "{what} does not stand with the keyboard in it: {here:?}");
    }

    /// It is gone, and the keyboard is in the pane and in none of its handles.
    pub(super) fn is_gone(&self, cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, what: &str) {
        assert!(!self.stands(cx, workspace), "{what} does not put it away");
        let here = at(cx, handle, workspace, &self.held);
        assert!(!here.in_layer, "{what} left the keyboard in the layer that was put away: every shortcut is dead until the next click on a pane: {here:?}");
        assert!(here.in_pane, "{what} did not give the keyboard back to the pane: {here:?}");
        assert_shortcuts_work(cx, handle, workspace, what);
    }
}

// ---- the menu that marks a pane ---------------------------------------------------------------------

/// The Sessions card put away. The scene opens with it up (`seed_panel` asks for it), and it is a layer over the whole window that shuts at a press (his A1089a: the panel at the left,
/// which let a press through to whatever stood beside it, is gone): a press meant for the menu of marks would meet the card first and never reach the menu.
fn put_the_sessions_card_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.hide_sessions(window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The menu that marks pane 1, opened where its mark is (`open_mark_menu`) with the Sessions card away: its name field has the keyboard.
fn open_the_mark_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Layer {
    put_the_sessions_card_away(cx, handle, workspace);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_mark_menu(1, 100.0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let held = cx.update(|cx| {
        let ws = workspace.read(cx);
        let menu = ws.mark_menu.as_ref().expect("the menu of marks is open");
        vec![ws.mark_focus.clone(), menu.name.read(cx).focus.clone()]
    });
    let layer = Layer { held, stands: |ws| ws.mark_menu.is_some() };
    layer.has_the_keyboard(cx, handle, workspace, "the menu of marks");
    layer
}

#[gpui_kit::test]
fn a_press_beside_the_mark_menu_puts_it_away_and_the_keyboard_is_in_the_pane_and_not_in_the_menu(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    for (what, button) in [("a click", MouseButton::Left), ("a right click", MouseButton::Right)] {
        let menu = open_the_mark_menu(cx, handle, &workspace);
        // The middle of the window: the layer, beside the card, which hangs from the bar at the left.
        press_at(cx, handle, button, 900.0, 600.0);
        menu.is_gone(cx, handle, &workspace, &format!("{what} beside the menu of marks"));
        back_to_the_pane(cx, handle, &workspace);
    }
}

#[gpui_kit::test]
fn esc_and_enter_put_the_mark_menu_away_and_the_keyboard_is_in_the_pane_and_not_in_the_menu(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    for key in ["escape", "enter"] {
        let menu = open_the_mark_menu(cx, handle, &workspace);
        press(cx, handle, key);
        menu.is_gone(cx, handle, &workspace, &format!("{key} in the name of the menu of marks"));
        back_to_the_pane(cx, handle, &workspace);
    }
}

#[gpui_kit::test]
fn a_press_on_the_card_of_the_mark_menu_does_not_put_it_away(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let menu = open_the_mark_menu(cx, handle, &workspace);
    // The name field is on the card: what is inside is not "anywhere else", and the keyboard stays in the menu, in its field.
    click(cx, handle, "mark-", "mark-name");
    menu.has_the_keyboard(cx, handle, &workspace, "the menu of marks after a press on its card");
    // It is put away from where it has the keyboard, as it always was.
    press(cx, handle, "escape");
    menu.is_gone(cx, handle, &workspace, "Esc after a press on the card of the menu of marks");
}
