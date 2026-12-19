//! The end of the Thread's list: whether the way back to the latest is offered, and a message that was sent and has not come into the conversation yet.
//!
//! A message that is sent goes to the top of the list when it comes into the Thread, with the room for the answer under it (`send_top`), and the list is not moved before: the one move
//! that the reader sees is that. Everything else about the end is here: a list that follows its end goes on following it, and the room that the page keeps under its last row is one number
//! that is worked out from the box of the field and the box of the list in the very pass that lays the rows out, never from the frame before (Cursor's list works its room out the same way).
//!
//! The way back to the latest is asked of the numbers of the list and of nothing that was drawn (`pill`): the reader is above the end when the list does not follow it and
//! its end is further below its box than `RETAKE` points, the measure by which the list itself gives the end back to a hand that comes down to it. Cursor does the same
//! (`nearBottomThresholdPx`, 4), and so a row of an answer that is being written, whose end is not drawn in some frames, a box that changes for a few frames and a row that
//! comes and goes say nothing of where the reader stands: they were the blink over the field that the owner saw three times, for the rule used to ask whether the last row was
//! drawn and waited for the answer to be the same in a few frames.

use super::pill_flips::{self, Flip, Watch};
use super::scroller::RETAKE;
use super::*;

/// What a frame knows of the list for the way back to the latest: its numbers, and nothing of the rows that were drawn (`pill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// The list follows its end. A turn of the wheel upward, a drag of the bar and a key that goes to an earlier row take the list from it, and nothing that the
    /// window does does (a row that grows, a box that changes, a dock that goes).
    pub(super) following: bool,
    /// How far the end of the list is below its box, in points, with the padding and the blank under the last row counted (`MessageScrollerState::below`).
    pub(super) below: f32,
    /// How many times a hand has moved the list (`MessageScrollerState::hand`): the record of the pill and the tests of a reader who scrolls tell a hand from the window by it.
    pub(super) hands: u32,
}

/// What the kit was told in a frame, and what it was told it by: a window of the tests reads these where the pill itself is not drawn in the frame that it is asked in.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Told {
    pub(super) offered: bool,
    pub(super) look: Look,
}

/// Whether the way back to the latest is offered in this frame, asked of the numbers of the list (see the top of the file).
pub(super) fn pill(look: Look) -> bool {
    !look.following && look.below > RETAKE
}

/// What the view keeps between frames of the end of its list.
#[derive(Default)]
pub(super) struct Latest {
    /// A message was sent and has not come into the conversation yet: how many items the conversation had.
    armed: Option<usize>,
    /// What the record of the pill keeps of the frames between one flip of the word that the kit is told and the next (`pill_flips`).
    flips: Watch,
    /// What the record of what stands over the Thread keeps of the frames of the card at the top, the chip over the field and the card at the end (`pin_flips`).
    pub(super) pins: super::pin_flips::Watches,
    /// What the kit was told in each frame since `forget_told`. A window of the tests does not draw the pill in the frame that it is told in (the kit brings it in on the
    /// wall clock), so this is the only way to see what each frame asked.
    #[cfg(test)]
    told: std::cell::RefCell<Vec<Told>>,
}

impl Latest {
    /// The reader sent a message when the conversation had `items` items, from the end of it or from further up (`from_end`). A message that waits for the turn that is at work
    /// (`queued`) has no row yet and changes nothing.
    pub(super) fn sent(&mut self, from_end: bool, queued: bool, items: usize) {
        if queued {
            return;
        }
        self.armed = from_end.then_some(items);
    }

    /// A message was sent, has not come into the conversation yet and nothing has come after it: the conversation has `items` items now. The frames between the press of Send and
    /// the agent's telling the message back are these (the field is empty and no turn is at work in them), and the round button was the microphone for them, between the arrow
    /// and the Stop.
    pub(super) fn in_flight(&self, items: usize) -> bool {
        self.armed.is_some_and(|before| items <= before)
    }

    /// The conversation is told to the list (`sync`): the message that was sent is among the items, or the conversation is shorter than it was.
    pub(super) fn arrived(&mut self, items: &[Item]) {
        let Some(before) = self.armed else { return };
        if items.len() < before || items.iter().skip(before).any(|item| matches!(item, Item::User { queued: false, .. })) {
            self.armed = None;
        }
    }

    /// What the kit was told since `forget_told`, for each frame that asked the way back, and what it was told it by: a test reads what a frame asked here, as the pill is
    /// not drawn in the frame that it is asked in.
    #[cfg(test)]
    pub(super) fn told(&self) -> Vec<Told> {
        self.told.borrow().clone()
    }

    #[cfg(test)]
    pub(super) fn forget_told(&self) {
        self.told.borrow_mut().clear();
    }
}

impl ChatView {
    /// What the list says in this frame for the way back to the latest: whether it follows its end and how far the end is below its box.
    fn look_at_list(list: &MessageScrollerState) -> Look {
        Look { following: list.is_following_tail(), below: list.below(), hands: list.hand().0 }
    }

    /// What the frame tells the kit's pill: `pill`, in every frame, from the numbers of the list. `render` asks it once in every frame. The word that the kit is
    /// told is watched for a flip, and each flip is a line of the record of the pill (`pill_flips`), with what the list looked like.
    pub(super) fn pill_in_this_frame(&self, cx: &App) -> bool {
        let list = self.list.read(cx);
        let look = Self::look_at_list(list);
        let offered = pill(look);
        if let Some(frames) = self.rest.latest.flips.frame(offered) {
            let tenth = |points: f32| (points * 10.0).round() / 10.0;
            let (viewport, content) = list.extent();
            pill_flips::keep(&Flip {
                ms: crate::switch_timeline::unix_ms(),
                raw: !look.following && look.below > RETAKE,
                frames,
                offered,
                end_known: self.end_of_last().is_some(),
                viewport: tenth(viewport),
                content: tenth(content),
                following: look.following,
                distance: tenth(look.below),
                hand_ms: list.hand().1.map_or(-1, |at| i64::try_from(widgets::now().saturating_duration_since(at).as_millis()).unwrap_or(i64::MAX)),
            });
        }
        #[cfg(test)]
        self.rest.latest.told.borrow_mut().push(Told { offered, look });
        offered
    }

    /// Whether the reader is above the end of the Thread: what the pill asks of the numbers of the list (`pill`), for the other things that stand for the way back to the latest. A list that does
    /// not follow its end is not above it while the end is within `RETAKE` of its box: the page that a sent message stands at the top of, with the room for the answer under it, is the latest.
    pub(super) fn is_above_the_latest(&self, cx: &App) -> bool {
        pill(Self::look_at_list(self.list.read(cx)))
    }

    /// How far the end of what was said last is below the box and how tall it is, as the frame before drew it (`Spans::end_of`): none while that row was not drawn.
    fn end_of_last(&self) -> Option<(f32, f32)> {
        last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last))
    }
}
