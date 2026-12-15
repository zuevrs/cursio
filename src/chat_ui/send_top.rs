//! The message that the reader sent stands at the top of the Thread, with the room that the answer grows into under it (the list's page, `scroller::page`).
//!
//! One behaviour, no switch: when the message he sent has come into the Thread the list is put on it, its top at the top of the box, and the box that the rows leave under their end is
//! clear room for the answer. The room is worked out from the very pass that lays the rows out, so nothing moves under him while the answer grows; it shrinks as the answer does, and when the
//! answer fills the box the page is given up and the list follows its end as it does for any turn. A reader who moves the list off the page keeps his place and is never taken back to it
//! or to the end; a message that waits for the turn at work has no row yet and changes nothing.
//!
//! The list is not put to its end when a message is sent: the message is not in the Thread yet (the agent tells it back), and the one move that the reader sees is the page turning in the
//! frame in which the message comes, so that it is never drawn at the foot first.

use super::scroller::page::{PageEnd, Shared};
use super::*;
use std::rc::Rc;

/// What the view keeps of the page between frames.
#[derive(Default)]
pub(super) struct Top {
    /// What the rows and the marks of the list say to each other about the page.
    pub(super) shared: Rc<Shared>,
    /// A message was sent and has not come into the conversation yet: how many items there were.
    waiting: Option<usize>,
    /// The item that the page held is the room of.
    item: Option<usize>,
}

impl Top {
    /// The reader sent a message when the conversation had `items` items. A message that waits for the turn at work (`queued`) has no row yet and changes nothing.
    pub(super) fn sent(&mut self, queued: bool, items: usize) {
        if !queued {
            self.waiting = Some(items);
        }
    }

    /// Whether a page is held, or a message that will have one is on its way.
    #[cfg(test)]
    pub(super) fn is_on(&self) -> bool {
        self.item.is_some() || self.waiting.is_some()
    }
}

/// Where the message that was sent is, among the items.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Arrival {
    /// Not among them yet.
    Waiting,
    /// The item that it is.
    Came(usize),
    /// The conversation is shorter than it was when the message was sent: it began again, and what was sent is not waited for.
    Gone,
}

/// Whether the message that was sent when the conversation had `before` items has come into it: the first message of the reader that is not one that waits, from that number on.
pub(super) fn arrival(before: usize, items: &[Item]) -> Arrival {
    if items.len() < before {
        return Arrival::Gone;
    }
    match items.iter().enumerate().skip(before).find(|(_, item)| matches!(item, Item::User { queued: false, .. })) {
        Some((at, _)) => Arrival::Came(at),
        None => Arrival::Waiting,
    }
}

/// What a frame does with the page, from what it finds: how it ends, or none where it goes on. `held` is the row that the list's state holds the page on, `row` where the message's row is
/// now, `following` whether the list follows its end (something else took it from the page), `away` whether the reader has moved the list off the page and `full` whether the rows of the
/// page filled the box in the last pass.
pub(super) fn how_it_ends(held: Option<usize>, row: Option<usize>, following: bool, away: bool, full: bool) -> Option<PageEnd> {
    match (held, row) {
        (None, _) => Some(PageEnd::Quiet),
        (Some(_), _) if following => Some(PageEnd::Quiet),
        (Some(held), Some(row)) if held == row => full.then_some(if away { PageEnd::Stay } else { PageEnd::Follow }),
        _ => Some(PageEnd::Stay),
    }
}

impl ChatView {
    /// Before the list is built in a frame: the message that was sent has come, or a page that is held goes on or ends (see the top of the file). Everything that moves the list in
    /// between is told by the list itself (`MessageScrollerState::page_row`, `page_away`, `is_following_tail`), so no other part of the window has to know of the page.
    pub(super) fn send_top_step(&mut self, cx: &mut Context<Self>) {
        if let Some(before) = self.rest.top.waiting {
            let came = self.terminal.read(cx).chat().map(|log| arrival(before, &log.items));
            match came {
                Some(Arrival::Waiting) => {}
                Some(Arrival::Came(item)) => {
                    self.rest.top.waiting = None;
                    self.hold_page_for(item, cx);
                }
                Some(Arrival::Gone) | None => self.rest.top.waiting = None,
            }
        }
        let Some(item) = self.rest.top.item else { return };
        let (held, following, away) = {
            let list = self.list.read(cx);
            (list.page_row(), list.is_following_tail(), list.page_away())
        };
        let how = how_it_ends(held, self.list_row_of(item), following, away, self.rest.top.shared.full());
        if let Some(how) = how {
            self.rest.top.item = None;
            self.glide.handed = true;
            self.rest.top.shared.hold(None);
            self.list.update(cx, |list, cx| list.end_page(how, cx));
        }
    }

    /// The list is put on the message `item`, its top at the top of the box, and the page is held from there.
    fn hold_page_for(&mut self, item: usize, cx: &mut Context<Self>) {
        let Some(row) = self.list_row_of(item) else { return };
        self.rest.top.item = Some(item);
        self.rest.top.shared.hold(Some(row));
        self.list.update(cx, |list, cx| list.hold_page(row, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> Item {
        Item::Thought("a thought".into())
    }

    fn user(queued: bool) -> Item {
        Item::User { text: "go".into(), queued, files: Vec::new() }
    }

    /// The message that was sent is the first message of the reader after the items that there were, and one that waits is another.
    #[test]
    fn the_message_that_was_sent_is_found_once_it_is_among_the_items() {
        assert_eq!(arrival(2, &[said(), said()]), Arrival::Waiting, "nothing has come after the items that there were");
        assert_eq!(arrival(2, &[said(), said(), user(false)]), Arrival::Came(2));
        assert_eq!(arrival(2, &[said(), said(), said(), user(false)]), Arrival::Came(3), "the agent spoke first");
        assert_eq!(arrival(2, &[said(), said(), user(true)]), Arrival::Waiting, "a message that waits is no turn that began");
        assert_eq!(arrival(2, &[said(), said(), user(true), user(false)]), Arrival::Came(3), "the one that waits is another message");
        assert_eq!(arrival(0, &[user(false)]), Arrival::Came(0), "the first message of a new Thread");
    }

    /// A conversation that is shorter than it was has begun again, and the message that was sent is not waited for.
    #[test]
    fn a_conversation_that_began_again_forgets_the_message() {
        assert_eq!(arrival(5, &[said(), said()]), Arrival::Gone);
        assert_eq!(arrival(5, &[]), Arrival::Gone);
    }

    /// A message that waits for the turn at work changes nothing; one that was sent is waited for from the count that was told, and a later one takes its place.
    #[test]
    fn only_a_message_that_goes_straight_in_is_waited_for() {
        let mut top = Top::default();
        assert!(!top.is_on());
        top.sent(true, 4);
        assert!(!top.is_on(), "a message that waits has no row yet");
        top.sent(false, 4);
        assert!(top.is_on());
        top.sent(false, 6);
        assert_eq!(top.waiting, Some(6), "the last message sent is the one waited for");
    }

    /// The page ends when something else has the list, when its row is another, and when the room is used up; a reader who moved off it keeps his place.
    #[test]
    fn a_page_goes_on_until_something_else_has_the_list_or_the_room_is_used_up() {
        // (held, row, following, away, full) -> how it ends
        let table = [
            ((Some(3), Some(3), false, false, false), None),
            ((Some(3), Some(3), false, true, false), None),
            ((Some(3), Some(3), false, false, true), Some(PageEnd::Follow)),
            ((Some(3), Some(3), false, true, true), Some(PageEnd::Stay)),
            ((Some(3), Some(3), true, false, false), Some(PageEnd::Quiet)),
            ((None, Some(3), false, false, false), Some(PageEnd::Quiet)),
            ((Some(3), Some(4), false, false, false), Some(PageEnd::Stay)),
            ((Some(3), None, false, false, false), Some(PageEnd::Stay)),
        ];
        for ((held, row, following, away, full), want) in table {
            assert_eq!(how_it_ends(held, row, following, away, full), want, "held {held:?}, row {row:?}, following {following}, away {away}, full {full}");
        }
    }
}
