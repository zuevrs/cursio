//! The pictures of a Thread that the reader has left behind, given back once the list has been still.
//!
//! The cache holds a picture from the frame that first drew it until a later picture pushes it out (`picture_cache`), and it never pushes out the last few, so a reader who went through a Thread
//! of screenshots left the program holding about twelve of them decoded, and the texture of each, while the window stood at rest. Each frame of the Thread says where it begins
//! (`picture_cache::thread_framed`), and every picture that the rows of that frame draw is the Thread's own. A frame lays out the rows in view and the ones round them (`scroller::LIST_OVERDRAW`),
//! so a picture that the last frame did not draw is neither in view nor near it. Nothing is let go of while the list moves, so that a hand that turns back finds what it left: the pictures go
//! once the list has been still for `STILL`. The wait begins at a frame that finds the list moved, so a Thread that is not drawn (a tab behind another) has no clock running for it, and
//! one that is drawn and stands still has none either.

use super::*;

/// How long the list must be still before the pictures that the last frame did not draw are given back: long enough that a reader who stops to read and turns back finds them, and short enough
/// that the memory of a Thread that was read through is not held for the rest of the day.
pub(super) const STILL: Duration = Duration::from_secs(3);

/// Where the list stood when a frame last looked at it: how many times a hand has moved it, and the row at its top. A change in either is the list moving. A row that grows under a reader who
/// stays, or a card that comes, changes neither: the place of the reader has not moved by it.
#[derive(Clone, Copy, PartialEq)]
struct Stand {
    hand: u32,
    top: usize,
}

/// What a Thread knows of the wait for its list to be still.
#[derive(Default)]
pub(super) struct PictureWatch {
    /// Where the list stood at the last frame.
    stand: Option<Stand>,
    /// When a frame found it somewhere else last.
    moved: Option<Instant>,
    /// Whether the list has moved since the pictures were last given back: where it has not, a frame has nothing to wait for.
    unsettled: bool,
    /// The wait.
    wait: Option<gpui_kit::Task<()>>,
}

impl ChatView {
    /// A frame of the Thread begins: if the list is not where the last frame found it, the pictures that the last frame did not draw are given back once it has been still for `STILL`.
    pub(super) fn pictures_framed(&mut self, cx: &mut Context<Self>) {
        let list = self.list.read(cx);
        let stand = Stand { hand: list.hand().0, top: list.logical_scroll_top().item_ix };
        if self.picture_watch.stand != Some(stand) {
            self.picture_watch.stand = Some(stand);
            self.picture_watch.moved = Some(crate::widgets::now());
            self.picture_watch.unsettled = true;
        }
        if !self.picture_watch.unsettled || self.picture_watch.wait.is_some() {
            return;
        }
        self.picture_watch.wait = Some(cx.spawn(async move |this, cx| {
            let mut wait = STILL;
            loop {
                cx.background_executor().timer(wait).await;
                match this.update(cx, |this, cx| this.pictures_still(cx)) {
                    Ok(Some(more)) => wait = more,
                    Ok(None) | Err(_) => return,
                }
            }
        }));
    }

    /// The wait is over. Where the list has been still for `STILL` the pictures go, and the wait is done (none); where it moved lately, how much longer to wait.
    fn pictures_still(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let still = self.picture_watch.moved.map_or(STILL, |moved| crate::widgets::now().saturating_duration_since(moved));
        if still < STILL {
            return Some(STILL - still);
        }
        self.picture_watch.wait = None;
        self.picture_watch.unsettled = false;
        if crate::picture_cache::let_go_of_far(Some(cx.entity_id()), None, cx) > 0 {
            // What was let go of is free memory that the allocator keeps until it is asked.
            cx.background_executor().spawn(async { crate::memory::give_back() }).detach();
        }
        None
    }
}

/// The frames of this Thread end with it: the cache forgets them and holds what the Thread drew under its bound alone.
pub(super) fn forget_when_let_go(cx: &mut Context<ChatView>) {
    let view = cx.entity_id();
    cx.on_release(move |_, cx| crate::picture_cache::thread_closed(view, cx)).detach();
}
