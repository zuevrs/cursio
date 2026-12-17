//! `Mark as unread` on a Thread (b3289; the line of the head menu of a pane, `workspace/thread_unread.rs`): the `New` line of `unread.rs` comes back over the work that the agent did in the
//! last turn, as it stood before the person looked at it. Nothing is written to the Thread and nothing is sent: only where the read mark stands changes, so the line goes again the way it
//! goes now, by the next message that the person sends or by the next work that the agent does while the person is watching the end.

use super::unread::first_unread;
use super::*;

/// Where the read mark goes to bring the `New` line back: the beginning of the last turn (the row after the last message that was not queued), where the agent did work in it that the
/// mark has passed. None where the turn has no work yet, and where the line stands at it (or before it) already.
pub(super) fn mark_for_unread(items: &[Item], mark: Option<usize>) -> Option<usize> {
    let began = items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    let first = first_unread(items, began)?;
    (first < mark.unwrap_or(items.len())).then_some(began)
}

impl ChatView {
    /// Whether the last turn has agent work that the read mark has passed: the head menu has its line `Mark as unread` where it has.
    pub(crate) fn can_mark_unread(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| mark_for_unread(&log.items, self.read_mark).is_some())
    }

    /// How many messages of the agent came after the last look at the Thread (the read mark): what a person who comes back to it has not read. A Thread whose mark stands at its end
    /// (the mark that no one has set is the end) has none. The list of what happened while away says it (`while_away`); only `Said` is counted, as the jump chip at the foot does,
    /// since a person is told of what the agent wrote and not of each call it made.
    pub(crate) fn said_since_seen(&self, cx: &App) -> usize {
        let Some(mark) = self.read_mark else { return 0 };
        let Some(log) = self.terminal.read(cx).chat() else { return 0 };
        let items: &[Item] = &log.items;
        items.get(mark..).map_or(0, |rest| rest.iter().filter(|item| matches!(item, Item::Said(_))).count())
    }

    /// `Mark as unread`: the read mark goes back to the beginning of the last turn and the list is asked to look again (`sync` returns where nothing arrived and nothing is dirty), so that the
    /// `New` line is drawn at once.
    pub(crate) fn mark_unread(&mut self, cx: &mut Context<Self>) {
        let Some(mark) = self.terminal.read(cx).chat().and_then(|log| mark_for_unread(&log.items, self.read_mark)) else { return };
        self.read_mark = Some(mark);
        self.reveal.dirty = true;
        self.sync(cx);
        cx.notify();
    }

    /// A test that stands for a reader who watched the Thread to its end: everything in it is read, and the list looks again.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn read_to_the_end_for_test(&mut self, cx: &mut Context<Self>) {
        self.read_mark = Some(self.terminal.read(cx).chat().map_or(0, |log| log.items.len()));
        self.reveal.dirty = true;
        self.sync(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(queued: bool) -> Item {
        Item::User { text: "go".into(), queued, files: Vec::new() }
    }

    fn footer() -> Item {
        Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }
    }

    fn note() -> Item {
        Item::Note { text: "a note".into(), bad: false }
    }

    #[test]
    fn the_mark_goes_back_to_the_beginning_of_the_last_turn_where_its_work_has_been_passed() {
        let turn = [user(false), Item::Said("done".into()), footer()];
        assert_eq!(mark_for_unread(&turn, Some(3)), Some(1), "a turn that was watched to its end");
        assert_eq!(mark_for_unread(&turn, None), Some(1), "no mark is the end");
        // Only the last turn: the work of an older one is not brought back.
        let two = [user(false), Item::Said("one".into()), footer(), user(false), Item::Said("two".into()), footer()];
        assert_eq!(mark_for_unread(&two, Some(6)), Some(4));
        // A message that waits in the queue begins no turn.
        let queued = [user(false), Item::Said("one".into()), user(true), Item::Thought("hm".into()), footer()];
        assert_eq!(mark_for_unread(&queued, Some(5)), Some(1));
    }

    #[test]
    fn there_is_nothing_to_mark_where_the_turn_has_no_work_or_the_line_stands_at_it_already() {
        assert_eq!(mark_for_unread(&[], Some(0)), None, "an empty Thread");
        assert_eq!(mark_for_unread(&[user(false)], Some(1)), None, "a message and no work yet");
        assert_eq!(mark_for_unread(&[user(false), note(), footer()], Some(3)), None, "notes and the end of a turn are no work (`unread::news`)");
        let turn = [user(false), Item::Said("done".into()), footer()];
        assert_eq!(mark_for_unread(&turn, Some(1)), None, "the mark stands at the work: the line is drawn there already");
        assert_eq!(mark_for_unread(&turn, Some(0)), None, "and before it: the line is at the first work of the Thread");
    }
}
