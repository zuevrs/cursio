//! What the tests of the popovers that hang from the bar share: a window of GPUI's test platform with one view in it, the controls it
//! drew (by the names that the scripts know them by), and clicks that go through the real input path. The controls of a window are
//! known to one registry for the whole process, so these tests take turns (`WINDOW_LOCK`) and only read the names of their own.

use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, InputEvent as _, Render, TestAppContext, Window, WindowOptions};
use std::collections::BTreeMap;

pub(super) static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) fn theme() -> Theme {
    Theme::new(Appearance::Dark)
}

/// A window with the view that `make` builds in it, and the lock that keeps the other tests out of the registry while it is open.
pub(super) fn window<V: Render + 'static>(
    cx: &mut TestAppContext,
    make: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (std::sync::MutexGuard<'static, ()>, AnyWindowHandle, Entity<V>) {
    let guard = WINDOW_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
    });
    (guard, handle, view)
}

/// A frame is drawn twice (what is drawn now is what is left of the names that start with `prefix`), and the controls with such a name
/// are read: where each is, as its left and top edge, its width and its height.
pub(super) fn spots(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_named(prefix);
        window.render_frame(cx);
    })
    .expect("the window is open");
    crate::probe::all()
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            if !name.starts_with(prefix) {
                return None;
            }
            let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
            Some((name.to_string(), <[f32; 4]>::try_from(at).ok()?))
        })
        .collect()
}

/// The names of the controls that a frame drew, of those that start with `prefix`.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    spots(cx, handle, prefix).into_keys().collect()
}

/// A click on the middle of the control of this name, as the mouse would make it. Another test that clears the whole registry between
/// two frames can take a name away: the frame is drawn again a few times before it is said that the control is not there.
pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
    let mut at = None;
    for _ in 0..6 {
        spots(cx, handle, prefix);
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, prefix)));
    click_at(cx, handle, x, y);
}

/// A click on this point of the window, in points.
pub(super) fn click_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    // What was asked of git (or of the stand-in for it) away from the window comes back.
    cx.run_until_parked();
}
