//! The place a Thread was read at, kept over a trip to the agent's own screen and back. The Thread of a pane is a view that the switch lets go of,
//! and the one that comes back is told the conversation again from its beginning, so it began at its end: a reader who had gone back to a message
//! found himself at the end of twenty. The Thread that is left says where it was read (`reading_place`), the window keeps that by the session
//! (`keep`), and the Thread of the same session takes it (`take`) and goes there once the conversation is told and its list is built.
//!
//! What is kept is the ITEM at the top of the list and not how far into it the top was: a long answer is cut into rows, the rows differ after a
//! told-again conversation, and the reader looks for the message, not for a row's height.

use super::*;

thread_local! {
    /// Where the Thread of each session was read when its pane went to the agent's own screen, for the Thread that comes back to take. A window is
    /// one thread, so this is one list for each app; an entry goes when it is taken, and only the last few are kept.
    static KEPT: std::cell::RefCell<Vec<(String, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many places are kept at most: one for each Thread that went to its agent's own screen and has not come back.
const KEPT_AT_MOST: usize = 8;

/// Keeps where the Thread of `session` was read, or lets go of what was kept for it when it was at its end (`None`): a Thread that comes back
/// after the reader had read it to the end begins at its end, as it always did.
pub(crate) fn keep(session: &str, place: Option<usize>) {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(of, _)| of != session);
        if let Some(item) = place {
            if kept.len() == KEPT_AT_MOST {
                kept.remove(0);
            }
            kept.push((session.to_string(), item));
        }
    });
}

/// What was kept for `session`, once: it is gone after it is taken.
pub(crate) fn take(session: &str) -> Option<usize> {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let at = kept.iter().position(|(of, _)| of == session)?;
        Some(kept.remove(at).1)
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
            self.come_back = take(&session).or(self.come_back);
        }
        let Some(item) = self.come_back else {
            return;
        };
        let hidden = self.states.read(cx).hides_the_list(cx);
        let Some((ready, told)) = self.terminal.read(cx).chat().map(|log| (log.ready, log.items.len())) else {
            return;
        };
        match come_back(item, ready, hidden, told, self.slots.len()) {
            Come::Wait => {}
            Come::Drop => self.come_back = None,
            Come::Go => {
                self.come_back = None;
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
