//! The three buttons as ONE pill at the top right, for a window of Windows that hides them at rest (`chrome_when_list_away = "hover"`, his A979b of 2026-11-17: «светофор с другой
//! стороны и его бы тоже как-то прятать»). The Mac hides the buttons of its corner and brings them as a pill under the pointer (`workspace::chrome_pill`, `sidebar::reveal` is the one
//! rule that says when); a Windows window does the same at the other corner, with the same rule, the same coming and going (120 ms, fading and sliding eight points toward the top edge,
//! `reveal::lift`) and no wait, and the buttons are the three of the caption: minimize, maximize, close, in the order of Windows. A window that is maximized is no exception (his A1159e of
//! 2026-11-28): its top is the same at rest and the pill comes at the same corner, which is the corner of the screen there. A window in full screen has no pill: the bar draws none of the three
//! there (`rules::room`) and they are all the pill holds.
//!
//! The pill is drawn by the workspace (it knows the pointer, the clock and what the window is doing); the shell draws the buttons of a window that does not hide them (`wrap`, which
//! comes before the workspace in the frame). So the workspace says, in each frame it is drawn in, whether it hides the buttons now and how much of the right end of the top row the pill
//! takes (`tell`), the bar and the heads that keep clear of the buttons read it (`caption::room`), and `wrap` reads it when the layout of the frame reaches the buttons (`late.rs`).
//! A window that says nothing in a frame (a page of the shell in the place of the workspace, a window with no tab) has its buttons drawn and its room kept, as before.
//!
//! The buttons in the pill are the buttons of the bar in another place: the same names, the same picture and washes, and the same `window_control_area` each, so that the system moves,
//! minimizes, maximizes (and opens its snap layouts from the maximize button) and closes by them, from here as from the bar.

use super::rules::{BUTTONS_WIDTH, Button};
use super::{Seat, button_of};
use crate::design::{self, Surface as _};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{AnyElement, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Window, div};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// How far the pill stands from the window's right edge, in design points: as far as the pill of a Mac stands from its left edge (`reveal::EDGE`, 10).
pub(crate) const EDGE: f32 = 10.0;

/// The rim round the pill, one point at each side (`Surface::plate`).
const RIM: f32 = 1.0;

/// How wide the pill is: the three buttons, the room of a plate round them at each end, and its rim.
pub(crate) const WIDTH: f32 = BUTTONS_WIDTH + 2.0 * design::rhythm::PLATE_ROOM + 2.0 * RIM;

/// How much of the right end of the top row the pill takes while it is shown: its width and the edge. What stands in the row keeps clear of this much, and of nothing at rest.
pub(crate) const ROOM: f32 = EDGE + WIDTH;

/// What the registry knows of one window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Entry {
    /// How many times the shell has drawn the window.
    frame: u64,
    /// What the workspace said last, and in which frame.
    told: Option<Told>,
}

/// What the workspace of a window said, and in which of its frames.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    frame: u64,
    /// How much of the right end of the top row the pill takes now; none where the buttons are not hidden.
    room: Option<f32>,
}

impl Entry {
    fn next_frame(&mut self) {
        self.frame += 1;
    }

    fn tell(&mut self, room: Option<f32>) {
        self.told = Some(Told { frame: self.frame, room });
    }

    /// What the workspace said in the frame that is drawn now; nothing where it said nothing in it.
    fn taken(&self) -> Option<f32> {
        self.told.filter(|told| told.frame == self.frame).and_then(|told| told.room)
    }
}

thread_local! {
    /// The windows of this thread: a window is one thread's.
    static WINDOWS: RefCell<BTreeMap<u64, Entry>> = const { RefCell::new(BTreeMap::new()) };
}

fn with<R>(window: &Window, then: impl FnOnce(&mut Entry) -> R) -> R {
    WINDOWS.with_borrow_mut(|windows| then(windows.entry(window.window_handle().window_id().as_u64()).or_default()))
}

/// The shell draws the window: one more frame of it. What the workspace says is for the frame it says it in.
pub(super) fn next_frame(window: &Window) {
    with(window, Entry::next_frame);
}

/// The workspace of this window says, in the frame it is drawn in, how much of the right end of the top row the pill takes: `Some(ROOM)` while the pill is shown, `Some(0.0)` where the
/// buttons are hidden and the pill is away, `None` where they are not hidden (the window is narrow, in full screen where there is no pill, or asked to show them always).
pub(crate) fn tell(window: &Window, room: Option<f32>) {
    with(window, |entry| entry.tell(room));
}

/// What the workspace said in this frame: how much of the right end of the top row the pill takes; none where the buttons are drawn as the window's own, or nothing was said.
pub(crate) fn taken(window: &Window) -> Option<f32> {
    with(window, |entry| entry.taken())
}

/// The pill: the three buttons in a capsule at the top right, `top` design points below the window's top edge, as clear as `reveal` says (0 to 1) and raised toward that edge by
/// `reveal::lift` while it is not all in. While `up` it takes the pointer from what is under it (the places that move the window are drawn before it), so that a press on the capsule is
/// not a press on the head under it; one that is going has no hold on what is under it, though a button that can still be seen can still be pressed. A window that is `maximized` has the
/// restore picture on its maximize button, as the bar's would.
pub(crate) fn pill(theme: Theme, active: bool, maximized: bool, top: f32, reveal: f32, up: bool) -> AnyElement {
    let capsule = div()
        .id("chrome-pill-caption")
        .absolute()
        .top(px(top))
        .right(px(EDGE))
        .w(px(WIDTH))
        .plate(&theme)
        .flex()
        .items_center()
        .px(px(design::rhythm::PLATE_ROOM))
        // The same buttons as the bar's, in the state of the window: a maximized window hides them at rest as a window does, so its pill is where its restore button is.
        .children(Button::ALL.into_iter().map(|button| button_of(button, theme, maximized, active, Seat::Pill)));
    let capsule = if up { capsule.occlude() } else { capsule };
    crate::probe::named(
        div()
            .id("chrome-pill")
            .absolute()
            .top(px(crate::sidebar::reveal::lift(reveal)))
            .right_0()
            .opacity(reveal)
            .child(crate::probe::named(capsule, || "chrome-pill-caption".to_string())),
        || "chrome-pill".to_string(),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_workspace_says_in_a_frame_is_the_answer_of_that_frame_and_of_no_later_one() {
        let mut entry = Entry::default();
        assert_eq!(entry.taken(), None, "nobody has said anything: the buttons are drawn");
        entry.tell(Some(0.0));
        assert_eq!(entry.taken(), Some(0.0), "said at rest: hidden, no room kept");
        entry.next_frame();
        assert_eq!(entry.taken(), None, "a frame in which the workspace has said nothing (a page of the shell in its place) draws the buttons, whatever it said in the one before");
        entry.tell(Some(ROOM));
        assert_eq!(entry.taken(), Some(ROOM), "said with the pill shown");
        entry.tell(None);
        assert_eq!(entry.taken(), None, "said that the buttons are not hidden");
    }

}
