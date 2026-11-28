//! Tests of a window only: the steps that the window's test files each wrote again for themselves, the same text in dozens of places. Time passes and the window draws
//! (`settle`, `settle_clock`, `wait`), the pointer moves, goes down and comes up (`point_at`, `drag_to`, `press_at`, `release_at`), keys are pressed (`press_keys`), the window
//! is handed its events (`send`) and the workspace is given something to do (`with`), and the program is asked whether it has taken the system's wish for motion (`motion`).

use crate::workspace::Workspace;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, TestAppContext, Window, point};
use std::time::Duration;

/// Time passes for what eases in, and the window draws a frame.
pub fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Time passes for what eases in, and what was asked away from the window comes back; no frame is drawn.
pub fn settle_clock(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Time goes by for the window's clock and for the tooltips' (a pointer that rests).
pub fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Sets the system's wish for motion (`wanted`) and says whether the program has taken it, giving it a moment.
pub fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The pointer moves to (x, y) with the left button held.
pub fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The left button goes down at (x, y).
pub fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The left button comes up at (x, y).
pub fn release_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer moves to (x, y) with no button held, and the window draws what that changes.
pub fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The keys are pressed (`ctrl-p`, `enter`, a word of letters), and the window settles.
pub fn press_keys(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The window is handed the events as the system gives them, and draws a frame.
pub fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, events: Vec<PlatformInput>) {
    cx.update_window(handle, |_, window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Runs `run` on the workspace of the window, with the window.
pub fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// What the clipboard holds as text.
pub fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}
