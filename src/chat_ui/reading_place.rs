//! The place a Thread was read at, kept over a trip to the agent's own screen and back. The Thread of a pane is a view that the switch lets go of,
//! and the one that comes back is told the conversation again from its beginning, so it began at its end: a reader who had gone back to a message
//! found himself at the end of twenty. The Thread that is left says where it was read (`reading_place`), the window keeps that by the session
//! (`keep`), and the Thread of the same session takes it (`take`) and goes there once the conversation is told and its list is built.
//!
//! What is kept is the ITEM at the top of the list and not how far into it the top was: a long answer is cut into rows, the rows differ after a
//! told-again conversation, and the reader looks for the message, not for a row's height.
//!
//! The number of the item is of the list of the Thread that was left, and that list has rows that the record of the session does not: the end of each
//! turn (`Footer`) and the notes and cards that the window makes itself. The Thread that comes back is told the record, so the same number is a later
//! message there (a reader at the third message came back at the fifth, found by the night audit of the switch, `night_switch_thread_terminal`). So the
//! place goes with what the message at (or before) the top said (`Anchor`), and the Thread that comes back looks for that message by its words once
//! the conversation is told, and goes by the number only where no message says the same.

use super::*;
use std::hash::{Hash, Hasher};

/// What a message said, to be found again in the conversation as the next telling has it: whether it is a message of the person or an answer, what it said
/// (trimmed; as a hash, for an answer can be long and only has to be the same), and how many rows after it say the same (a `yes` that is said again), so
/// that the one that was read is found and not one of the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Anchor {
    user: bool,
    words: u64,
    later: usize,
}

/// A place that was kept: the item of the list that was left, and the messages it is looked for by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) item: usize,
    pub(crate) anchors: Vec<Anchor>,
}

thread_local! {
    /// Where the Thread of each session was read when its pane went to the agent's own screen, for the Thread that comes back to take. A window is
    /// one thread, so this is one list for each app; an entry goes when it is taken, and only the last few are kept.
    static KEPT: std::cell::RefCell<Vec<(String, Kept)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many places are kept at most: one for each Thread that went to its agent's own screen and has not come back.
const KEPT_AT_MOST: usize = 8;

/// Keeps where the Thread of `session` was read when its pane went to the agent's own screen, or lets go of what was kept for it when it was at its end (`None`): a Thread that comes back
/// after the reader had read it to the end begins at its end, as it always did. This keeps the number of the item only (what the older tests of the place keep); the window keeps it
/// with the words of the message that stood there (`keep_for`).
#[cfg(test)]
pub(crate) fn keep(session: &str, place: Option<usize>) {
    keep_in(session, place, &[]);
}

/// `keep`, with the items of the list that the place is a number of: the place goes with what the message at (or before) the top said (`Anchor`), so that
/// the Thread that comes back finds the same message in a list that has other rows between the messages.
pub(crate) fn keep_in(session: &str, place: Option<usize>, items: &[Item]) {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(of, _)| of != session);
        if let Some(item) = place {
            if kept.len() == KEPT_AT_MOST {
                kept.remove(0);
            }
            kept.push((session.to_string(), Kept { item, anchors: anchors_at(items, item) }));
        }
    });
}

/// `keep_in` for the conversation of the pane that is let go of: what the window asks when a Thread goes to the agent's own screen (`Workspace::switch_form_with`).
pub(crate) fn keep_for(session: &str, place: Option<usize>, log: Option<&crate::chat::ChatLog>) {
    keep_in(session, place, log.map(|log| log.items.as_slice()).unwrap_or_default());
}

/// What was kept for `session`, as the number of the item, once: it is gone after it is taken.
#[cfg(test)]
pub(crate) fn take(session: &str) -> Option<usize> {
    take_kept(session).map(|kept| kept.item)
}

/// `take`, with the messages the place is looked for by.
pub(crate) fn take_kept(session: &str) -> Option<Kept> {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let at = kept.iter().position(|(of, _)| of == session)?;
        Some(kept.remove(at).1)
    })
}

/// What a row says when it is a message of the person that was told to the agent or an answer: whether it is the person's, and a hash of its words. The rows that the
/// record has not (the end of a turn, a note, a card of the window's own), a message that still waits to be sent and a row of no words say nothing.
fn said_of(item: &Item) -> Option<(bool, u64)> {
    let (user, text) = match item {
        Item::User { text, queued: false, .. } => (true, text.trim()),
        Item::Said(text) => (false, text.trim()),
        _ => return None,
    };
    if text.is_empty() {
        return None;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    Some((user, hasher.finish()))
}

/// The messages that the place `item` of `items` is looked for by in another telling of the conversation: the nearest message at or before it (the first after it
/// when none is before), and the nearest message of the person at or before it when that is another one, for an answer that the record words differently.
/// None where the list has no message.
fn anchors_at(items: &[Item], item: usize) -> Vec<Anchor> {
    let said: Vec<Option<(bool, u64)>> = items.iter().map(said_of).collect();
    let item = item.min(said.len().saturating_sub(1));
    let nearest = (0..=item).rev().find(|&at| said.get(at).is_some_and(Option::is_some)).or_else(|| (item + 1..said.len()).find(|&at| said[at].is_some()));
    let person = (0..=item).rev().find(|&at| said.get(at).is_some_and(|row| row.is_some_and(|(user, _)| user)));
    let mut anchors = Vec::new();
    for at in [nearest, person].into_iter().flatten() {
        let Some((user, words)) = said[at] else { continue };
        let anchor = Anchor { user, words, later: said[at + 1..].iter().filter(|row| **row == Some((user, words))).count() };
        if !anchors.contains(&anchor) {
            anchors.push(anchor);
        }
    }
    anchors
}

/// Where the item that the `anchors` say stands in `items`, as that conversation is told now: the first anchor that finds its message wins. A message is found by what it
/// said and by how many rows after it say the same, counted from the end of the conversation, which is where two tellings of one session agree.
fn find_in(anchors: &[Anchor], items: &[Item]) -> Option<usize> {
    if anchors.is_empty() {
        return None;
    }
    let said: Vec<Option<(bool, u64)>> = items.iter().map(said_of).collect();
    anchors.iter().find_map(|anchor| {
        let mut later = 0;
        for at in (0..said.len()).rev() {
            if said[at] == Some((anchor.user, anchor.words)) {
                if later == anchor.later {
                    return Some(at);
                }
                later += 1;
            }
        }
        None
    })
}

/// What a place that waits to be taken again is to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Come {
    /// The conversation is not all told yet, or its list is not built: look again at the next change.
    Wait,
    /// Go there.
    Go,
    /// The conversation has no such item (it is shorter than it was): the list stays at its end.
    Drop,
}

/// Whether the item `item` can be gone back to. Not before the program has told the whole conversation (`ready`: a replay that is under way
/// is hidden behind the card of its loading, `hidden`) and the list has a row for each of the `told` items (`built`), and never to an item
/// that the conversation does not have.
pub(super) fn come_back(item: usize, ready: bool, hidden: bool, told: usize, built: usize) -> Come {
    if !ready || hidden || built < told {
        Come::Wait
    } else if item >= told {
        Come::Drop
    } else {
        Come::Go
    }
}

impl ChatView {
    /// The item at the top of the list when the reader is away from the end of the Thread, for the window to keep when the pane goes to the
    /// agent's own screen. `None` when the end is in sight (nothing is to be kept: a Thread begins there) or nothing is drawn yet.
    pub(crate) fn reading_place(&self, cx: &App) -> Option<usize> {
        let end = last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last));
        if !self.list.read(cx).is_scrolled_up() || self.rest.page.reads_end(end) {
            return None;
        }
        let spans = self.spans.borrow();
        let top = spans.top();
        spans.rows().iter().find(|(_, _, bottom)| *bottom > top + 0.5).map(|(item, ..)| *item)
    }

    /// Takes the place that the window kept for this Thread's session, if it kept one, and goes to it when the conversation is told: the list
    /// is shown at that message and not at the end. Asked at each change of the conversation, and does nothing once the place is taken or
    /// there was none (`place_asked`).
    pub(super) fn come_back_now(&mut self, cx: &mut Context<Self>) {
        if !self.place_asked {
            let Some(session) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()) else {
                return;
            };
            self.place_asked = true;
            // A place that the rows of a preview left (`rebuild_after_swap`) is not lost to the place the window kept: that is the older wish when
            // there is one.
            let kept = take_kept(&session);
            self.come_back_by = kept.as_ref().map(|kept| kept.anchors.clone()).unwrap_or_default();
            self.come_back = kept.map(|kept| kept.item).or(self.come_back);
        }
        let Some(item) = self.come_back else {
            return;
        };
        let hidden = self.states.read(cx).hides_the_list(cx);
        let Some((ready, told)) = self.terminal.read(cx).chat().map(|log| (log.ready, log.items.len())) else {
            return;
        };
        // The number that was kept is of the list that was left, which has rows that the record has not: once the conversation is told, the message that stood at the top is
        // looked for by its words, and the number is what is left where no message says the same.
        let item = match self.terminal.read(cx).chat() {
            Some(log) if ready => find_in(&self.come_back_by, &log.items).unwrap_or(item),
            _ => item,
        };
        match come_back(item, ready, hidden, told, self.slots.len()) {
            Come::Wait => {}
            Come::Drop => {
                self.come_back = None;
                self.come_back_by.clear();
            }
            Come::Go => {
                self.come_back = None;
                self.come_back_by.clear();
                self.reveal(item, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_given_back_once_and_only_to_the_session_it_was_kept_for() {
        keep("alpha", Some(7));
        keep("beta", Some(3));
        assert_eq!(take("gamma"), None, "another session has no place");
        assert_eq!(take("alpha"), Some(7));
        assert_eq!(take("alpha"), None, "once");
        assert_eq!(take("beta"), Some(3), "the other session still has its own");
    }

    #[test]
    fn a_thread_left_at_its_end_lets_go_of_the_place_that_was_kept_before() {
        keep("alpha", Some(7));
        keep("alpha", Some(9));
        assert_eq!(take("alpha"), Some(9), "the later place is the one that is kept");
        keep("alpha", Some(9));
        keep("alpha", None);
        assert_eq!(take("alpha"), None, "read to the end the second time, it is to begin at its end");
    }

    #[test]
    fn only_the_last_few_places_are_kept() {
        for n in 0..KEPT_AT_MOST + 3 {
            keep(&format!("session-{n}"), Some(n));
        }
        assert_eq!(take("session-0"), None, "the oldest is let go of");
        assert_eq!(take("session-2"), None);
        assert_eq!(take("session-3"), Some(3));
        assert_eq!(take(&format!("session-{}", KEPT_AT_MOST + 2)), Some(KEPT_AT_MOST + 2));
    }

    #[test]
    fn the_message_at_the_top_is_found_by_its_words_and_the_same_words_said_again_are_told_apart() {
        let user = |words: &str| Item::User { text: words.to_string(), queued: false, files: Vec::new() };
        let said = |words: &str| Item::Said(words.to_string());
        let footer = || Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 0 };
        // The list that was left: the end of each turn between the messages, and the same `yes` said in two turns.
        let left = vec![user("yes"), said("one"), footer(), user("yes"), said("two"), footer(), user("go on"), said("three"), footer()];
        // The conversation as the record tells it: the same messages, no end of a turn.
        let told = vec![user("yes"), said("one"), user("yes"), said("two"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 3), &told), Some(2), "the second `yes`, not the first and not the number it had");
        assert_eq!(find_in(&anchors_at(&left, 0), &told), Some(0), "the first of the same words is the first");
        assert_eq!(find_in(&anchors_at(&left, 5), &told), Some(3), "the end of a turn is a place of the answer before it");
        // An answer that the record words otherwise leaves the message of the person before it.
        let worded = vec![user("yes"), said("one"), user("yes"), said("2"), user("go on"), said("three")];
        assert_eq!(find_in(&anchors_at(&left, 4), &worded), Some(2));
        // No message that says the same, or no words kept: the number stays what looks for it.
        let other = vec![user("no"), said("nothing of it")];
        assert_eq!(find_in(&anchors_at(&left, 4), &other), None);
        assert_eq!(find_in(&anchors_at(&[], 4), &told), None);
    }

    #[test]
    fn a_place_is_gone_to_when_the_conversation_is_told_and_its_list_is_built_and_not_before() {
        // Ready, shown, every item with its row, and the item there: go.
        assert_eq!(come_back(9, true, false, 18, 18), Come::Go);
        // The program has not said it is ready, or the card of the loading hides the list, or the rows are not built yet: wait.
        assert_eq!(come_back(9, false, false, 18, 18), Come::Wait);
        assert_eq!(come_back(9, true, true, 18, 18), Come::Wait);
        assert_eq!(come_back(9, true, false, 18, 12), Come::Wait);
        // A conversation that is shorter than it was has no such message: it stays at its end.
        assert_eq!(come_back(18, true, false, 18, 18), Come::Drop);
        assert_eq!(come_back(0, true, false, 0, 0), Come::Drop);
    }
}
