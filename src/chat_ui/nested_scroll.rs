//! A box that scrolls its own lines inside the list of a Thread (the card of a command, opened, with more lines than `rich::SHELL_MOST`), and
//! where the wheel goes over it.
//!
//! The list of a Thread (`MessageScroller`) is a kit scroll area. Since gpui-kit 0.8 such an area owns the vertical wheel over it: it claims the
//! event in the capture phase, moves itself and stops the event, and it does so at its ends too (`gpui-base` `scroll_bounce.rs`), so GPUI's
//! own listener of a box inside it, which runs in the bubble phase, never hears a wheel while the Thread has anywhere to scroll. Kit 0.7.3
//! gave the same event to a mask that moved the list only where the list could move, and let it through at the end of the list that the wheel
//! is turned to, so a reader who was at the end of the Thread (where a Thread that follows its tail stands) could read the lines of the box.
//! `listen` gives that back and nothing more: the Thread still takes the wheel wherever it can move, the box takes it at the Thread's end, and a
//! box that is at its own end hands the event to the list.
//!
//! The box listens in the capture phase too. It is registered while its row paints, which is after the list has claimed the wheel and before the
//! list acts, so it is the one that is asked first; it moves its own `ScrollHandle` and stops the event, and then the list does nothing.

use super::*;
// GPUI's own `px`, not the interface's scaled one (`crate::scale::px`, which `super::*` brings): the wheel and the box's offset are in real points.
use gpui_kit::{HitboxBehavior, ListOffset, ScrollEvent, ScrollHandle, canvas, px};
use std::cell::RefCell;
use std::collections::HashMap;

/// Where the boxes of one Thread are scrolled to, by the item that each is a card of: a box keeps its place across frames, and while its card
/// is shut and opened again.
#[derive(Default)]
pub(super) struct Boxes {
    handles: RefCell<HashMap<usize, ScrollHandle>>,
}

impl Boxes {
    /// The scroll handle of the box of the item `ix`, made the first time it is asked for.
    pub(super) fn handle(&self, ix: usize) -> ScrollHandle {
        self.handles.borrow_mut().entry(ix).or_default().clone()
    }
}

impl ChatView {
    /// Whether the list of the Thread could move for a wheel that goes `towards_end` (down the Thread) or back towards its start: it cannot at
    /// the end that the wheel is turned to, and a Thread that is shorter than its pane has no way to move at all.
    pub(super) fn list_moves(&self, towards_end: bool, cx: &App) -> bool {
        let list = self.list.read(cx);
        if towards_end {
            list.is_scrolled_up()
        } else {
            let top = list.logical_scroll_top();
            top != ListOffset::default() && (top.item_ix > 0 || top.offset_in_item > px(0.5))
        }
    }
}

/// Where the box is scrolled to when it takes a wheel event of `dy` (and `dx`) points, and none when it does not: a sideways event is the
/// one of a code block or a table, the list takes the event while it can still move (`list_moves`), and a box with nothing more to show that
/// way gives it to the list as well. `offset` is the box's offset (0 at its top, down to `-most`).
pub(super) fn taken(dy: f32, dx: f32, list_moves: bool, offset: f32, most: f32) -> Option<f32> {
    if dy == 0.0 || dx.abs() > dy.abs() || list_moves || most <= 0.0 {
        return None;
    }
    let now = offset.clamp(-most, 0.0);
    let next = (now + dy).clamp(-most, 0.0);
    (next != now).then_some(next)
}

/// The box `inner`, which scrolls by `handle`, with the ear that gives it the wheel at the end of its Thread. The ear is a layer of the box's own
/// size beside it, and not a child, which would slide away with the lines; it is inert where something in front of the box (a menu, a sheet)
/// hides it, as the kit's own areas are.
pub(super) fn listen(inner: AnyElement, handle: ScrollHandle, view: WeakEntity<ChatView>, name: String) -> AnyElement {
    let ear = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let at = window.current_view();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height());
                let list_moves = view.read_with(cx, |this, cx| this.list_moves(delta.y < px(0.0), cx)).unwrap_or(true);
                let offset = handle.offset();
                let most = f32::from(handle.max_offset().y);
                let Some(next) = taken(f32::from(delta.y), f32::from(delta.x), list_moves, f32::from(offset.y), most) else {
                    return;
                };
                handle.set_offset(gpui_kit::point(offset.x, px(next)));
                cx.notify(at);
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    named(div().relative().w_full().child(inner).child(ear), move || name).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::taken;

    #[test]
    fn a_box_takes_the_wheel_only_where_the_list_of_the_thread_cannot_move_and_it_can() {
        // At the end of the Thread (the list cannot move), a wheel that goes down moves a box that has lines below.
        assert_eq!(taken(-30.0, 0.0, false, 0.0, 100.0), Some(-30.0));
        // It does not go past the box's own end, and what is left is not taken at all.
        assert_eq!(taken(-300.0, 0.0, false, -80.0, 100.0), Some(-100.0));
        assert_eq!(taken(-30.0, 0.0, false, -100.0, 100.0), None);
        // Back up the box, and not past its top.
        assert_eq!(taken(30.0, 0.0, false, -50.0, 100.0), Some(-20.0));
        assert_eq!(taken(30.0, 0.0, false, 0.0, 100.0), None);
        // While the list can move it takes the wheel, as it did.
        assert_eq!(taken(-30.0, 0.0, true, 0.0, 100.0), None);
        // A sideways swipe is for the code block under the pointer, and a box with nothing to scroll has nothing to take.
        assert_eq!(taken(-3.0, 40.0, false, 0.0, 100.0), None);
        assert_eq!(taken(-30.0, 0.0, false, 0.0, 0.0), None);
        assert_eq!(taken(0.0, 0.0, false, -10.0, 100.0), None);
    }

    #[test]
    fn an_offset_that_the_div_has_not_clamped_yet_is_read_clamped() {
        // The div clamps its offset at its next paint; an event that arrives before it must not read room that is not there.
        assert_eq!(taken(-10.0, 0.0, false, -140.0, 100.0), None);
        assert_eq!(taken(10.0, 0.0, false, 30.0, 100.0), None);
    }
}
