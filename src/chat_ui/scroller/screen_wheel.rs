//! A mouse wheel that Windows is set to turn "one screen at a time" over the list of a Thread. The system's number of lines for a notch is then `WHEEL_PAGESCROLL`, which is `u32::MAX`, and the backend of the
//! window hands it on as the lines of the event (`wheel::screens`): four billion lines of 26 points for each notch. The glide of a wheel (`wheel_glide`) holds a move within the room that the list has, so one
//! notch took the list the whole way to its end, or to its start, in a tenth of a second and a half, and where motion is not wanted the band under the glide moved it there at once.
//!
//! A notch of such a wheel is a screen of the list, as the page keys take it (`page_key`): a move of a page on `wheel::page_spring` that the next notch goes on from (the screens add up, and a part of a notch of a
//! wheel with a finer step is a part of a screen), and a notch the other way turns it from where the rows are. Where motion is not wanted the page is given at once, as a page key gives it. The event is the
//! list's wherever it has room or not: it is never left to a handler under the glide, which would be asked for the four billion lines.

use super::*;
use gpui_kit::EntityId;

impl MessageScrollerState {
    /// The list takes `screens` pages towards the end of the Thread at `now` (towards its start when it is less than nothing), as a move that one on its way goes on from. A list that was never
    /// drawn has no page to go by, and one with no room that way has nothing to take: neither moves.
    fn turn_screens(&mut self, screens: f32, now: Instant) {
        let page = self.page();
        if page > 0.0 && self.wheel.tick_with(wheel::page_spring(), screens * page, self.room(), now) && !crate::widgets::moves() {
            // Where motion is not wanted the page is all given at once, as a page key gives it.
            self.wheel_frame(now);
        }
    }
}

/// Whether `event` is the turn of a wheel that is set to one screen at a time (`wheel::screens`): the list is moved by the screens that it says, the event is stopped so that nothing under this takes it
/// for lines, and the view is asked for a frame. False for every other event, which is the glide's or the band's as it was.
pub(super) fn take(state: &Entity<MessageScrollerState>, event: &ScrollEvent, view: EntityId, cx: &mut App) -> bool {
    let Some(screens) = crate::wheel::screens(event.delta) else {
        return false;
    };
    let now = crate::widgets::now();
    // The screens are positive towards the start of the Thread, and the list's own distances are positive towards its end.
    state.update(cx, |state, _| state.turn_screens(-screens, now));
    cx.stop_propagation();
    cx.notify(view);
    true
}
