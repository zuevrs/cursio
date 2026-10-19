//! The page: a message that you send from the end of the Thread rises to the top of the list like a new page, and the answer grows
//! under it into a clear room down to the field.
//!
//! HOW THE LIST CAN BE TOLD TO HOLD THE FOLLOW OF THE END OFF FOR THE LENGTH OF ONE TURN (item 1 of `build3_new_page`: what was read,
//! with the lines, and what it came to).
//!
//! * `ChatView.list` is the kit's `MessageScrollerState` (gpui-component-0.7.3, `src/message_scroller.rs`). Its one field is the
//!   `ListState` and it is private (lines 26-27: `pub struct MessageScrollerState { list_state: ListState }`, no getter). What the
//!   state lets a caller do is `item_count`, `is_scrolled_up` (58), `is_following_tail` (65), `reset` (70), `splice`, `append` and
//!   `prepend` (80-117), `remeasure` and `remeasure_items` (120-135), `scroll_to_item` (139) and `scroll_to_end` (153). There is no pause.
//! * The list under it (gpui-pre-0.3.9, `src/elements/list.rs`) has one, `pause_following_tail` (646), and `set_follow_mode` (617), but
//!   both are on `ListState`, which `ChatView` cannot reach: the field is private and nothing hands it out (a transmute of the kit's
//!   struct would be the only way in, and that is not on). The kit is a crates.io dependency: it is not patched, not vendored, and
//!   there is no `[patch]`. So the pause itself is out, and the fallback that the study names is what this module is.
//! * What a caller can do is enough. `scroll_to_item(row)` (the kit's 139-150) is `ListState::scroll_to` (list.rs 660-672), which for
//!   a row before the end calls `stop_following` (153) and puts the row at the top: that is the page. The follow comes back by itself
//!   only in one way (`layout_items`, list.rs 1208-1217): after a layout, when the content from the top row on is no more than 1 pt
//!   taller than the box (`scroll_offset + available_height >= total_height - 1`); and while the list is following it puts the end at
//!   the bottom at every layout (1043-1049). And at a layout where the rows from the top row on do not fill the box, the list moves
//!   its top UP until they do (1132-1175): the page would slide down by what is missing.
//! * So the follow has nothing to follow, and the page nothing to slide into, when there is always blank room under the end of the last
//!   row that keeps the content from the message on taller than the box by `RESERVE` points: a room under the last row (the same space
//!   that `rest` puts there, `rest::under`) of `what is left of the box under the end of the last row + RESERVE`, worked out from where
//!   `Spans` says the last row was drawn. The room is blank space, so it is not seen; what it costs is that the list can be scrolled
//!   `RESERVE` points further than the text goes, and that the kit's own `is_scrolled_up` is true while the page holds (the pill, the
//!   count of what is new and the line that says `New` are told by `reads_end` instead: see `ChatView::sync` and `render`).
//!
//! The rule is written once, on `gives_a_page`. The rest of the window asks this module two things: whether a page holds (`holds`) and
//! how much room the end has (`ChatView::page_room`, which `rest::ChatView::room_now` asks first).

use super::*;

/// How far under the bottom of the box the content from the message on is kept while a page holds, in points: the room under the end
/// is what is left of the box under it, and this much more. It is what a row that gets shorter may take away in one frame (a thought
/// that folds when the answer begins) before the list slides under the page, and what keeps the follow from coming back (the list
/// follows again when the content is no more than 1 pt taller than its box). The reader sees it only as a little more to scroll.
pub(super) const RESERVE: f32 = 96.0;

/// How far from its line the message may stand before the list is taken to have been moved by the reader and not by the page, in points.
const TOLERANCE: f32 = 3.0;

/// How far under its line the message stands while it comes in (`motion::RISE`).
const ARRIVING: f32 = 8.0;

/// How many frames the page waits for the row of its message to be drawn before it takes it for gone.
const BLIND: u8 = 3;

/// The end of the last row is in sight when it is no further below the bottom of the box than this, in points.
const SIGHT: f32 = 0.5;

/// What the rule of the page is asked about a message that the reader is sending.
pub(super) struct Sent {
    /// The list followed the end when the message was sent, or the end of what was said last was in sight under a page that holds: the
    /// reader had not scrolled up (the pill `Latest` was not up).
    pub(super) from_bottom: bool,
    /// How tall the pane is, in design points.
    pub(super) pane: f32,
    /// The Thread before the message is no taller than the box: its beginning and its end are in sight together.
    pub(super) thread_fits: bool,
}

/// THE RULE OF THE PAGE. A message that the reader sends (`Came::You`) from the end of the Thread (the list follows the end, or the end of
/// what was said last is in sight under a page that holds: not scrolled up) rises to the top of the list like a new page: when it comes
/// into the conversation the list is put to stand on it (`ChatView::reveal`), the room under the end is what is left of the pane under it
/// (`room_for`), and the follow of the end is held off for the length of the turn, so that nothing moves by itself while the answer
/// grows: the answer grows into the room, and where it is longer than the room it ends below the box, where the reader's own scroll (or
/// the pill) brings it to sight, and the pinned bar takes the question as it does for any answer that is read from the middle. Every other
/// message does what it did before, with no room: one that the reader sends after he scrolled up (the pill `Latest` was up), one that waits
/// for the turn that is at work (it has no row yet: `Page::sent` does not take it up), one into a Thread that is no taller than the box
/// (the message is where it would be, and there is no room to give), and one in a pane that is less than `rest::TALL` points tall (`rest`
/// gives its room only above that). The page is let go of when the turn ends and there is no room to keep, and when the reader scrolls,
/// sends again, or switches the Thread (`Page::frame`, `Page::sent`, `Page::switched`).
pub(super) fn gives_a_page(sent: &Sent) -> bool {
    sent.from_bottom && sent.pane >= rest::TALL && !sent.thread_fits
}

/// How much room to leave under the last row so that the content from the message on stays `RESERVE` points taller than the box:
/// `bottom` is where the box ends and `end` where the last row ends (both in the window), and the list keeps `S5` under its last row
/// anyway. It is the blank that is left under the end, and the reserve; none of the blank when the end is below the box already.
pub(super) fn room_for(bottom: f32, end: f32) -> f32 {
    (bottom - S5 - end + RESERVE).max(0.0)
}

/// Why the page was let go of: what a test reads of it (and no one else).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Why {
    /// Another message was sent.
    Sent,
    /// The Thread was cut, or began again: the message is gone, or is another one.
    Switched,
    /// The reader moved the list (a wheel, the scrollbar, the pill, a key of the strip): the page is theirs.
    Scrolled,
    /// The row of the message is not in sight and not drawn.
    OutOfSight,
    /// The turn ended and there was no room that the page needed to keep.
    Over,
}

/// The message that owns the page, and what is known of it between frames.
struct Held {
    /// The item that is the message, and what it says: a conversation that began again may have an item of that number, and it is not the message.
    owner: usize,
    text: String,
    /// Its row was drawn at its line: from then on a row that is not where it stands is the reader's doing.
    landed: bool,
    /// How many frames it has not been drawn in, before it was.
    blind: u8,
    /// The turn was seen at work.
    worked: bool,
    /// The turn is over and the room that the answer did not use is kept (see `frame`): the flag that names the message is cleared, the
    /// room goes when the reader scrolls or sends.
    over: bool,
    /// The room of the last frame, and how many items the conversation had in it: a row that comes is the last row, and its end is not
    /// drawn yet in the frame that lays it out (see `frame`).
    room: f32,
    items: usize,
}

/// What the view keeps of the page between frames.
#[derive(Default)]
pub(super) struct Page {
    /// A message that gets a page was sent and has not come into the conversation yet: how many items the conversation had.
    armed: Option<usize>,
    held: Option<Held>,
    #[cfg(test)]
    why: Option<Why>,
}

/// What a frame knows of the list, measured in the frame before it (as everything that is measured in a frame is).
pub(super) struct Frame {
    /// Where the box of the list begins and ends.
    pub(super) top: f32,
    pub(super) bottom: f32,
    /// Where the row of the message was drawn: from and to, when it was.
    pub(super) owner: Option<(f32, f32)>,
    /// Where the last row of the list ends, when it was drawn.
    pub(super) end: Option<f32>,
    /// How many items the conversation has.
    pub(super) items: usize,
    /// The turn is at work.
    pub(super) working: bool,
}

impl Page {
    /// Whether a page holds: the follow of the end is held off, and the room under the end is the page's. It is so from the frame after
    /// the message came to the end of the turn, and past it for as long as the room is kept.
    pub(super) fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// The item that owns the page while its turn is not over, and none after it.
    #[cfg(test)]
    pub(super) fn owner(&self) -> Option<usize> {
        self.held.as_ref().filter(|held| !held.over).map(|held| held.owner)
    }

    /// Whether the room that the page keeps is still there after the turn: the reader may be at the end and see it empty.
    #[cfg(test)]
    pub(super) fn kept(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.over)
    }

    /// Why the page was let go of last, when it was.
    #[cfg(test)]
    pub(super) fn why(&self) -> Option<Why> {
        self.why
    }

    /// Whether the reader is at the end of the conversation for what the kit's `is_scrolled_up` does not know: while a page holds, the end
    /// of what was said last is in the box with room under it, so the list is not at its end for the kit and the reader is. `end` is how far
    /// the end is below the box, as `Spans::end_of` says.
    pub(super) fn reads_end(&self, end: Option<(f32, f32)>) -> bool {
        self.holds() && end.is_some_and(|(below, _)| below < SIGHT)
    }

    /// The reader sent a message when the conversation had `items` items, and the rule says whether it gets a page (`page`): what held is
    /// let go of (it is another message now) and a message that gets a page is waited for. A message that waits for the turn that is at
    /// work (`queued`) changes nothing in the list, so a page that holds goes on holding.
    pub(super) fn sent(&mut self, page: bool, queued: bool, items: usize) {
        if queued {
            return;
        }
        self.let_go(Why::Sent);
        self.armed = page.then_some(items);
    }

    /// The conversation is told to the list (`sync`): the item that is the message that was sent, once it is among the items.
    pub(super) fn arrived(&mut self, items: &[Item]) -> Option<(usize, String)> {
        // The message that owns the page is still the item of its number: a conversation that began again, or is another, is not it, and
        // is told here even when it has more items than the one before (the list was not told to begin again then).
        if self.held.as_ref().is_some_and(|held| !matches!(items.get(held.owner), Some(Item::User { text, .. }) if *text == held.text)) {
            self.switched();
        }
        let before = self.armed?;
        if items.len() < before {
            self.armed = None;
            return None;
        }
        let (at, text) = items.iter().enumerate().skip(before).rev().find_map(|(at, item)| match item {
            Item::User { text, queued: false, .. } => Some((at, text.clone())),
            _ => None,
        })?;
        self.armed = None;
        Some((at, text))
    }

    /// The list was put to stand on the item `owner`, which says `text`: the page holds.
    pub(super) fn begin(&mut self, owner: usize, text: &str) {
        self.held = Some(Held { owner, text: text.to_string(), landed: false, blind: 0, worked: false, over: false, room: 0.0, items: 0 });
    }

    /// The Thread was cut or began again, or is another one: nothing that was held or waited for is there.
    pub(super) fn switched(&mut self) {
        self.armed = None;
        self.let_go(Why::Switched);
    }

    fn let_go(&mut self, _why: Why) {
        if self.held.take().is_some() {
            #[cfg(test)]
            {
                self.why = Some(_why);
            }
        }
    }

    /// The frame of the list that is being made: the room that the page wants under the end, or none when it holds no more (it let go in
    /// this frame, or did not hold). The message is where its line is until the reader moves the list; a turn that is over leaves the
    /// room that it did not use, if the end of it is in sight, and lets go if it is not (an answer that is longer than the box has no
    /// room under it to keep).
    pub(super) fn frame(&mut self, frame: &Frame) -> Option<f32> {
        let held = self.held.as_mut()?;
        if held.owner >= frame.items {
            self.let_go(Why::Switched);
            return None;
        }
        match frame.owner {
            Some((top, _)) => {
                (held.landed, held.blind) = (true, 0);
                let at = top - frame.top;
                if !(S4 - TOLERANCE..=S4 + TODOS_ROOM + ARRIVING + TOLERANCE).contains(&at) {
                    self.let_go(Why::Scrolled);
                    return None;
                }
            }
            None if held.landed || held.blind >= BLIND => {
                self.let_go(Why::OutOfSight);
                return None;
            }
            None => held.blind += 1,
        }
        if frame.working {
            held.worked = true;
        } else if held.worked && !held.over {
            match frame.end {
                Some(end) if end <= frame.bottom + SIGHT => held.over = true,
                // The row that ends the turn (its footer) is the last, and has not been drawn: it is looked at in the next frame.
                None if frame.items != held.items => {}
                _ => {
                    self.let_go(Why::Over);
                    return None;
                }
            }
        }
        let room = match frame.end {
            _ if !held.landed => frame.bottom - frame.top,
            Some(end) => room_for(frame.bottom, end),
            // A row came, and it is the last: its end is not drawn until the frame that lays it out is over, and the room that there was
            // under the row before it is more than the new row leaves of it (the room under the end of the row before it, less the row).
            None if frame.items != held.items => held.room,
            // The last row is not drawn although it is not new: it is below the box, with the content already taller than the box.
            None => RESERVE,
        };
        (held.room, held.items) = (room, frame.items);
        Some(room)
    }
}

impl ChatView {
    /// The room that a page that holds wants under the end of the list in this frame; none while there is no page (see `Page::frame`).
    pub(super) fn page_room(&mut self, working: bool) -> Option<f32> {
        if !self.rest.page.holds() {
            return None;
        }
        let owner = self.rest.page.held.as_ref()?.owner;
        let frame = {
            let spans = self.spans.borrow();
            let last = last_drawn(&self.slots);
            let end = last
                .filter(|last| spans.end_of(*last).is_some())
                .and_then(|last| spans.rows().iter().rfind(|(ix, ..)| *ix == last).map(|(_, _, bottom)| *bottom));
            Frame {
                top: spans.top(),
                bottom: self.rest.marks.list_bottom(),
                owner: spans.rows().iter().find(|(ix, ..)| *ix == owner).map(|(_, top, bottom)| (*top, *bottom)),
                end,
                items: self.slots.len(),
                working,
            }
        };
        self.rest.page.frame(&frame)
    }

    /// Whether the Thread before the message that came is no taller than the box: its first row is in sight, so all of it is, with the
    /// end that the list was at.
    fn thread_fits(&self) -> bool {
        let spans = self.spans.borrow();
        let first = self.slots.iter().position(|slot| !matches!(slot.shown, Shown::Hidden));
        self.from == 0 && first.is_none_or(|first| spans.rows().iter().any(|(ix, top, _)| *ix == first && *top >= spans.top() - SIGHT))
    }

    /// The reader is sending a message: whether it gets a page (see `gives_a_page`). It is asked before the message is told to the agent
    /// and the list is left as it is until it comes into the conversation, so that a message that gets a page is not first taken to the end.
    pub(super) fn page_sends(&self, cx: &App) -> bool {
        let end = last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last));
        let from_bottom = !self.list.read(cx).is_scrolled_up() || self.rest.page.reads_end(end);
        let pane = crate::scale::design(self.rest.marks.pane_height());
        gives_a_page(&Sent { from_bottom, pane, thread_fits: self.thread_fits() })
    }

    /// The list is put to stand on the message `at`, at the top, and the page holds.
    pub(super) fn page_begins(&mut self, at: usize, text: &str, cx: &mut Context<Self>) {
        self.reveal(at, cx);
        self.rest.page.begin(at, text);
    }

    /// Whether the way back to the latest may be offered: not while the end of what was said last is in sight under a page.
    pub(super) fn pill_allowed(&self) -> bool {
        let end = last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last));
        !self.rest.page.reads_end(end)
    }
}
