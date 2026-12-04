//! The face of a button or a chip while the left button is down on it (b3417). Cursor draws a pressed control at .98 of its size, so the fill of the press is two per cent smaller than the control, a
//! fraction of a point on each side. GPUI lays every box on the device pixel (`taffy.rs`: lengths and edges are rounded in device pixels), so a face that a style makes 0.24 points smaller on a
//! side is the box it was: nothing is seen. This paints the fill by hand instead: a quad that is drawn in from the control's box by the fraction of a point, which the renderer draws smooth, as a
//! scaled control is drawn on the web. Only the fill is drawn smaller; the picture and the words of the control keep their size, which a half pixel does not show.
//!
//! The press is told as the window tells it for a control of its own: the left button goes down on the box with no handler before it having kept it from the control (`prevent_default`), and it is
//! over when any button comes up. The fill is painted over what lies under it (the fill of the pointer) and under what the control holds, so the control says it first and adds its children after.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{AnyElement, DispatchPhase, ElementId, HitboxBehavior, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent, Styled, canvas, fill};

use crate::scale::px;

/// A pressed face that was painted, for a test: the box of the control, what was painted of it, its colour and its corners.
#[cfg(all(test, feature = "offscreen"))]
pub(super) type Painted = (gpui_kit::Bounds<gpui_kit::Pixels>, gpui_kit::Bounds<gpui_kit::Pixels>, Hsla, gpui_kit::Corners<gpui_kit::Pixels>);

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    /// What was painted on this thread since it was last taken, for a test.
    static PAINTED: std::cell::RefCell<Vec<Painted>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The pressed faces painted since the last call, in the order they were painted (a test reads what a frame drew).
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn take_painted() -> Vec<Painted> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

/// The child that lies over the whole box of a control and, while the button is down on the box, paints `colour` in a face that is `pad + squash` points in from the box: `pad` is what
/// the control does not draw of its box, across and down (a small button is drawn smaller than it is found), `squash` is the points that the press takes (`controls::press_inset`), with the corners of `corner`.
/// It has a hitbox over the whole box, so that it is told where the pointer is, and it draws nothing while the button is up.
pub(super) fn pressed_face(pad: (f32, f32), squash: f32, corner: crate::design::Corner, colour: Hsla) -> AnyElement {
    canvas(
        move |bounds, window, cx| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let down = window.use_keyed_state(ElementId::Name("press-face".into()), cx, |_, _| Rc::new(Cell::new(false))).read(cx).clone();
            (hitbox, down)
        },
        move |bounds, (hitbox, down), window, _| {
            window.on_mouse_event({
                let (hitbox, down) = (hitbox.clone(), down.clone());
                move |event: &MouseDownEvent, phase, window, _| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hitbox.is_hovered(window) && !window.default_prevented() {
                        down.set(true);
                        window.refresh();
                    }
                }
            });
            window.on_mouse_event({
                let down = down.clone();
                move |_: &MouseUpEvent, phase, window, _| {
                    if phase == DispatchPhase::Capture && down.get() {
                        down.set(false);
                        window.refresh();
                    }
                }
            });
            if down.get() {
                let (side_in, top_in) = (px(pad.0 + squash), px(pad.1 + squash));
                let drawn = gpui_kit::Bounds { origin: bounds.origin + gpui_kit::point(side_in, top_in), size: gpui_kit::size(bounds.size.width - side_in * 2.0, bounds.size.height - top_in * 2.0) };
                // A capsule is `Corner::CAPSULE`, which a painted quad does not clamp as a box does: half of the smaller side is the most.
                let most = drawn.size.width.min(drawn.size.height) / 2.0;
                let corners = gpui_kit::Corners::all(px(corner.points()).min(most));
                let quad = fill(drawn, colour).corner_radii(corners);
                window.paint_quad(quad);
                #[cfg(all(test, feature = "offscreen"))]
                PAINTED.with(|painted| painted.borrow_mut().push((bounds, drawn, colour, corners)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}
