//! Where the pointer was when a button of it last went down in each window, until it moves. GPUI builds the tooltip of a control half a second after the pointer came onto it. It takes back one
//! that is up when the control is pressed, but not one that is on its way, so a click that came within that half second was followed by the card of the control it had just used. A tooltip
//! asks `unmoved_since_press` when it is first drawn and says nothing while the pointer is where the press was, as the tooltip of a control that opens a list does (`TipGate`); it comes
//! when the pointer has been away and rests on the control again.

use super::{Pointer, pointer};
use gpui_kit::base::{Root, RootPlugin};
use gpui_kit::{App, Context, Global, IntoElement, MouseDownEvent, MouseMoveEvent, Render, Styled as _, Window, WindowId, canvas};
use std::collections::HashMap;

/// The place of the last press of each window, for as long as the pointer has not moved from it.
#[derive(Default)]
struct Pressed(HashMap<WindowId, Pointer>);

impl Global for Pressed {}

fn at(position: gpui_kit::Point<gpui_kit::Pixels>) -> Pointer {
    (f32::from(position.x), f32::from(position.y))
}

/// What each window carries on its root: it sees every press and every move before what is under the pointer does (so also one over a card that holds the mouse), and takes nothing from it.
struct PressWatch;

impl Render for PressWatch {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            |_, _, window, _| {
                window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
                    if phase.capture() {
                        cx.default_global::<Pressed>().0.insert(window.window_handle().window_id(), at(event.position));
                    }
                });
                window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
                    if phase.capture() {
                        let id = window.window_handle().window_id();
                        let pressed = &mut cx.default_global::<Pressed>().0;
                        if pressed.get(&id).is_some_and(|pressed_at| *pressed_at != at(event.position)) {
                            pressed.remove(&id);
                        }
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

impl RootPlugin for PressWatch {}

/// Makes each window that opens from now on write down where it is pressed, and let that go when the window closes (a press that nothing has moved from since is kept until then, and the
/// table would hold one for every window that was closed with the pointer where its last press was).
pub(crate) fn watch(cx: &mut App) {
    Root::register_plugin::<PressWatch>(cx, |_, _| PressWatch);
    // Every window that opens asks for this, so the table is made, and the end of a window watched, the first time only.
    if !cx.has_global::<Pressed>() {
        cx.set_global(Pressed::default());
        cx.on_window_closed(|cx, window| {
            cx.default_global::<Pressed>().0.remove(&window);
        })
        .detach();
    }
}

/// Whether the pointer of this window is where it was when a button last went down in it, and has not moved since.
pub(crate) fn unmoved_since_press(window: &Window, cx: &App) -> bool {
    cx.try_global::<Pressed>().and_then(|pressed| pressed.0.get(&window.window_handle().window_id())) == Some(&pointer(window))
}

/// Whether a press is written down for the window `window` now: what a test reads of the table, which no place of a window asks.
#[cfg(test)]
pub(super) fn holds(window: WindowId, cx: &App) -> bool {
    cx.try_global::<Pressed>().is_some_and(|pressed| pressed.0.contains_key(&window))
}
