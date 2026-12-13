//! A double press on a bare place of a head (`head_press.rs`), in GPUI's test window: the head of the Files and Changes panel fills the window and puts the panel back, and a press on a control
//! of the head, the end of a drag, a first or a third press does not. What the rule counts as a double press is tested as a function there.

use super::panel_window_tests::{Project, files_window};
use super::*;
use crate::config::InterfaceStyle;
use crate::testkit::steps::{send, settle};
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};

/// The left button goes down at `from` and comes up at `to`, as the `count`-th press of a run of presses, and the window draws what that changes.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, from: (f32, f32), to: (f32, f32), count: usize) {
    let at = |(x, y): (f32, f32)| gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    send(
        cx,
        handle,
        vec![
            MouseDownEvent { button: MouseButton::Left, position: at(from), modifiers: Default::default(), click_count: count, first_mouse: false }.to_platform_input(),
            MouseUpEvent { button: MouseButton::Left, position: at(to), modifiers: Default::default(), click_count: count }.to_platform_input(),
        ],
    );
    cx.run_until_parked();
}

/// A double press at one place: the first press of a run, then the second.
fn double_press(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    press(cx, handle, at, at, 1);
    press(cx, handle, at, at, 2);
}

/// Where the control of this name stands (x, y, width, height), after a frame has been drawn.
fn box_of(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> [f32; 4] {
    for _ in 0..6 {
        if let Some(at) = spots(cx, handle, prefix).get(name) {
            return *at;
        }
    }
    panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, prefix));
}

fn middle([x, y, w, h]: [f32; 4]) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

// ---- the panel ---------------------------------------------------------------------------------------------------------

fn fills(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.files.fills)
}

#[gpui_kit::test]
fn a_double_press_on_the_bare_head_of_the_panel_fills_the_window_and_the_next_puts_it_back(cx: &mut TestAppContext) {
    let project = Project::make("head-double-press");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    assert!(!fills(cx, &view), "the panel is a card beside the panes at first");
    let bare = box_of(cx, handle, "files-head", "files-head-bare");
    let at = middle(bare);
    double_press(cx, handle, at);
    assert!(fills(cx, &view), "a double press on the bare head does what the Fill button does");
    settle(cx, handle);
    let bare = box_of(cx, handle, "files-head", "files-head-bare");
    let at = middle(bare);
    double_press(cx, handle, at);
    assert!(!fills(cx, &view), "and the same press while it fills puts the panel back");
}

#[gpui_kit::test]
fn a_first_press_or_a_third_press_on_the_bare_head_of_the_panel_fills_nothing(cx: &mut TestAppContext) {
    let project = Project::make("head-single-press");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    let at = middle(box_of(cx, handle, "files-head", "files-head-bare"));
    press(cx, handle, at, at, 1);
    assert!(!fills(cx, &view), "one press is no double press");
    press(cx, handle, at, at, 3);
    assert!(!fills(cx, &view), "a third press of a run is not another go");
}

#[gpui_kit::test]
fn the_end_of_a_drag_along_the_bare_head_of_the_panel_is_no_double_press(cx: &mut TestAppContext) {
    let project = Project::make("head-drag-press");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    let [x, y, w, h] = box_of(cx, handle, "files-head", "files-head-bare");
    assert!(w > 40.0, "the bare stretch has room to be dragged along: {w}");
    // The second press of a run goes down at one end of the stretch and comes up at the other: the pointer went along the head, which is a drag's end.
    press(cx, handle, (x + w * 0.2, y + h / 2.0), (x + w * 0.2, y + h / 2.0), 1);
    press(cx, handle, (x + w * 0.2, y + h / 2.0), (x + w * 0.8, y + h / 2.0), 2);
    assert!(!fills(cx, &view), "a release away from the press fills nothing");
}

#[gpui_kit::test]
fn a_double_press_on_a_control_of_the_panel_head_is_the_controls_and_never_the_heads(cx: &mut TestAppContext) {
    let project = Project::make("head-controls-press");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    // The tool that shuts the folders, the other page of the switch and the `...`: each is pressed as the second press of a run, which is what the head takes where nothing else stands. None of
    // them fills the window by itself, so a panel that fills it would be the head's press reaching past the control.
    for name in ["files-collapse", "card-changes", "files-more"] {
        let at = middle(box_of(cx, handle, "", name));
        press(cx, handle, at, at, 2);
        assert!(!fills(cx, &view), "a press on {name} reached the head");
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn the_double_press_glides_where_motion_is_wanted_as_the_button_does(cx: &mut TestAppContext) {
    let project = Project::make("head-glide-press");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    let at = middle(box_of(cx, handle, "files-head", "files-head-bare"));
    double_press(cx, handle, at);
    assert!(fills(cx, &view));
    let on = view.read_with(cx, |ws, _| ws.files.fill_glide.is_some());
    assert_eq!(on, crate::design::springs::chrome_moves(), "the glide is begun where the chrome moves, and only there");
}
