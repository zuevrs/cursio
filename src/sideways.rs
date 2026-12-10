//! The boxes that go sideways by themselves, which the swipe of the tab list must leave to their own scroll. The swipe begins anywhere over the window now (the place
//! of the fingers was a 28-point band at the edge, or the list's own width, before), and Rex Beta's swipe keeps exactly one guard for that: it does not begin where a scroll
//! view under the pointer has a document wider than its clip view, since the fingers are that view's then (`__fn_0f3d50`, read for his word of 2026-12-09). A block of code in a Thread,
//! the table of a file in the Files panel and the row of the parked panes are the boxes of ours that go sideways: each says so as it is built (`offer`), the window forgets what
//! the last frame offered as it begins the next (`begin_frame`, at the top of `Workspace::render`), and the ear of the swipe asks, when the fingers come down, whether the pointer
//! is over one (`under`). A box with nowhere to go (a short line of code) is not one, and nothing is asked of a scroller that was never laid out.
//!
//! The tables that the library draws in an answer set in Markdown go sideways too, and they are not ours to offer: they say so themselves in the step that moves them (`claimed`), which the library
//! gives a host that puts a pan of its own over its content. The fingers are such a table's while it moves; at its edge, where it moves no more, the swipe may begin.
//!
//! The handles are the window thread's own, as the elements are, and are kept by window so that two windows do not tell each other's.

use gpui_kit::{Pixels, Point, ScrollHandle, Window, WindowId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

thread_local! {
    static SCROLLERS: RefCell<HashMap<WindowId, Vec<ScrollHandle>>> = RefCell::new(HashMap::new());
}

/// A window begins to build its frame: what its last frame offered is let go, and this frame offers its own.
pub fn begin_frame(window: &Window) {
    forget_in(window.window_handle().window_id());
}

/// A box that can go sideways says that it is in the frame that is being built. `scroll` is the handle that it tracks its scroll by, so that where it stands and how far it can go are read
/// from the frame that laid it out, whenever a gesture asks.
pub fn offer(window: &Window, scroll: &ScrollHandle) {
    offer_in(window.window_handle().window_id(), scroll);
}

/// Whether `position` (in the window's own points, as the pointer's events have it) is over a box that goes sideways.
pub fn under(window: &Window, position: Point<Pixels>) -> bool {
    under_in(window.window_handle().window_id(), position)
}

/// How long after a step that moved a table of the library the fingers are still taken to be the table's: a trackpad sends an event every few milliseconds, so a gesture that moves a table
/// leaves a claim that is a few milliseconds old at every step, and the claim of a table that has come to its edge is left behind after this.
const CLAIM_HOLD: Duration = Duration::from_millis(150);

/// Whether a claim that was made `age` ago still holds the fingers.
fn claim_holds(age: Duration) -> bool {
    age < CLAIM_HOLD
}

/// Whether a horizontal strip that the library draws (the table of an answer in Markdown) moved under the fingers a moment ago: the gesture is that strip's then, begun or not.
pub fn claimed() -> bool {
    gpui_kit::base::last_horizontal_scroll_claim().is_some_and(|claim| claim_holds(claim.at().elapsed()))
}

/// Whether a box whose document is `most` points wider than its clip goes sideways at all: half a point of play is a rounding of the layout and not a place to go, as in Rex's own test.
fn goes_sideways(most: Pixels) -> bool {
    f32::from(most) > 0.5
}

fn forget_in(id: WindowId) {
    SCROLLERS.with(|all| all.borrow_mut().entry(id).or_default().clear());
}

/// The most boxes that one window keeps from one frame: a frame draws a few dozen rows of a Thread at most, and a window that is never told that a frame begins (one that holds a Thread and
/// is not a `Workspace`) must not let the list grow for as long as it is drawn.
const MOST: usize = 512;

fn offer_in(id: WindowId, scroll: &ScrollHandle) {
    SCROLLERS.with(|all| {
        let mut all = all.borrow_mut();
        let list = all.entry(id).or_default();
        if list.len() >= MOST {
            list.remove(0);
        }
        list.push(scroll.clone());
    });
}

fn under_in(id: WindowId, position: Point<Pixels>) -> bool {
    SCROLLERS.with(|all| {
        all.borrow().get(&id).is_some_and(|list| list.iter().any(|scroll| goes_sideways(scroll.max_offset().x) && scroll.bounds().contains(&position)))
    })
}

/// How many boxes a window has offered in the frame that is being built (a test asks).
#[cfg(test)]
fn offered_in(id: WindowId) -> usize {
    SCROLLERS.with(|all| all.borrow().get(&id).map_or(0, Vec::len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px};

    #[test]
    fn a_step_of_a_table_that_moved_a_moment_ago_holds_the_fingers_and_an_old_one_does_not() {
        assert!(claim_holds(Duration::from_millis(0)));
        assert!(claim_holds(Duration::from_millis(16)), "an event of a trackpad is a few milliseconds after the last");
        assert!(!claim_holds(Duration::from_millis(150)), "a table that has come to its edge makes no more claims, and its last is left behind");
        assert!(!claim_holds(Duration::from_secs(3)));
    }

    #[test]
    fn half_a_point_of_play_is_no_room_to_go_and_a_point_is() {
        assert!(!goes_sideways(px(0.0)));
        assert!(!goes_sideways(px(0.5)), "Rex's test is that the document is wider than the clip by more than half a point");
        assert!(goes_sideways(px(0.6)));
        assert!(goes_sideways(px(900.0)));
    }

    #[test]
    fn a_box_that_was_never_laid_out_is_nowhere_and_a_new_frame_forgets_what_the_last_offered() {
        let (one, two) = (WindowId::from(11), WindowId::from(12));
        forget_in(one);
        forget_in(two);
        offer_in(one, &ScrollHandle::new());
        offer_in(one, &ScrollHandle::new());
        assert_eq!(offered_in(one), 2);
        assert_eq!(offered_in(two), 0, "a window is told only of its own");
        assert!(!under_in(one, point(px(0.0), px(0.0))), "a handle that has no bounds and no room to go holds no place");
        assert!(!under_in(two, point(px(0.0), px(0.0))));
        forget_in(one);
        assert_eq!(offered_in(one), 0, "the next frame begins with none");
    }

    #[test]
    fn a_window_that_never_begins_a_frame_keeps_the_newest_boxes_and_no_more_than_the_most() {
        let id = WindowId::from(13);
        forget_in(id);
        for _ in 0..MOST + 40 {
            offer_in(id, &ScrollHandle::new());
        }
        assert_eq!(offered_in(id), MOST, "it does not grow for as long as the window is drawn");
        forget_in(id);
        assert_eq!(offered_in(id), 0);
    }
}
