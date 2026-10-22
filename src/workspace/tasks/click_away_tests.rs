//! A click beside the sheet of a task puts the sheet away and leaves the keyboard in the window, not in the sheet that is gone.
//!
//! The root of a sheet holds the keyboard (`focus_trap` tracks the sheet's handle), and GPUI gives the focus to a tracked element at every
//! mouse down inside it, in a step that comes AFTER the element's own listeners. So the click that put the sheet away first moved the
//! keyboard back into the pane (`keyboard_after_form`) and then that step moved it into the handle of the sheet that was gone: no
//! shortcut worked until the next click on a pane (`tasks_notices_gui.sh`: the palette did not open after a click beside the form).
//! The listener of the click says `prevent_default`, which is how GPUI is told that the focus is already where it belongs.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab, `work`, behind whatever sheet the test opens.
fn scene(cx: &mut TestAppContext) -> Scene {
    let scene = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.project_roots = vec![std::env::temp_dir().join("cursio-task-click-away-no-such-folder").display().to_string()];
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    });
    drawn(cx, scene.1);
    scene
}

/// The window is drawn twice, so that what a click leaves behind is what the next frame meets.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A press and a let-go of the left button at the top left of the window, which is the scrim beside the card of a sheet (the card stands in
/// the middle of the window).
fn click_beside_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(4.0), gpui_kit::px(200.0));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The sheet is put away by the click, and the keyboard is not in the handle that the sheet held.
fn assert_put_away_and_keyboard_not_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, held: &FocusHandle, what: &str) {
    assert!(cx.update(|cx| workspace.read(cx).task.is_none()), "{what}: the click beside the card did not put the sheet away");
    let (focused, inside) = cx.update_window(handle, |_, window, cx| (held.is_focused(window), held.contains_focused(window, cx))).expect("the window is open");
    assert!(!focused && !inside, "{what}: the keyboard went back into the sheet that was put away (focused {focused}, inside {inside}): every shortcut is dead until the next click on a pane");
}

#[gpui_kit::test]
fn a_click_beside_the_sheet_of_a_new_task_leaves_the_keyboard_in_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_new_task(window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let held = cx.update(|cx| match &workspace.read(cx).task {
        Some(Dialog::New(form)) => form.stops.sheet.clone(),
        _ => panic!("the sheet of a new task is not open"),
    });
    click_beside_the_card(cx, handle);
    assert_put_away_and_keyboard_not_in(cx, handle, &workspace, &held, "the sheet of a new task");
}

#[gpui_kit::test]
fn a_click_beside_the_question_of_archiving_leaves_the_keyboard_in_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let held = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
                let standing = Some(Ok((worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), ..Default::default() }, None)));
                let ask = ArchiveTask { here, standing, working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
                let held = ask.focus.clone();
                ws.task = Some(Dialog::Archive(Box::new(ask)));
                window.focus(&held, cx);
                held
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    click_beside_the_card(cx, handle);
    assert_put_away_and_keyboard_not_in(cx, handle, &workspace, &held, "the question of archiving");
}
