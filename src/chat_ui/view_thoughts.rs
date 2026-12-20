//! The switch `Show thinking` of the settings, as a Thread that is open takes it up: its thoughts lose their rows, or get them back, with
//! no restart, and the list stays where the reader stands. How the rows are set without them is `Thoughts` (`list_slots`).

use super::*;

impl ChatView {
    /// Tells the Thread whether its thoughts have rows (`Config::show_thoughts`). Every row is set again from the first of the
    /// conversation, since a thought that goes can change what a run of work begins with, what the line of a turn says of how long it took
    /// and the room above its neighbours; the list is told which rows are not as they were, and so keeps the place that it was at. The
    /// thoughts are items of the session either way: they come back as they were.
    pub fn set_thoughts_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        let wanted = Thoughts::of(shown);
        if wanted == self.thought_rows {
            return;
        }
        self.thought_rows = wanted;
        let caught_up = self.terminal.read(cx).chat().is_some_and(|log| log.told == self.told) && !self.states.read(cx).hides_the_list(cx);
        if !caught_up {
            // The list is not built from what the Thread holds yet (it is loading, or starting again): the rows that it has are of the
            // other answer, so none is kept, and `sync` sets them all when the Thread is ready.
            self.slots.clear();
            return;
        }
        self.set_rows_again(cx);
        // What the find looks for is what is shown: a thought that has no row cannot be lit.
        self.find_update(false, cx, |find, items| find.leave_out_thoughts(wanted == Thoughts::Off, items));
    }

    /// Sets the slots, the signatures and the rows of the whole conversation again, and tells the list what changed (as `sync` does when
    /// the conversation changes, and `widen_to` when it grows backward): a row of the same height stays a row of the list that is
    /// measured as it was, one that is not as it was is measured again, and a change in how many rows there are is a splice.
    pub(super) fn set_rows_again(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let from = self.from;
        self.history = log.history;
        let mut slots = slots_hiding_talk(self.hide_calls, self.thought_rows, self.calls, log.history, &log.items, &self.heads, &self.tree, &self.talk, 0, &[], self.read_mark);
        // The `New` line stands on the first thing of the agent that was not read and has a row, and not above the rows that are built.
        let fresh_at = self
            .read_mark
            .and_then(|mark| unread::first_unread(&log.items, mark))
            .map(|first| unread::carrier(&log.items, &slots, first).max(from));
        for (at, slot) in slots.iter_mut().enumerate() {
            slot.fresh = fresh_at == Some(at);
        }
        let sigs = signatures_from_with_tree(log, &slots, from, &self.tree);
        let rows = build_rows_range(log, &slots, &sigs, from, from..log.items.len(), self.render_summary.last_footer, &self.said_blocks);
        self.slots = slots;
        self.sigs = sigs;
        let before = std::mem::replace(&mut self.rows, rows);
        let lead = usize::from(from > 0);
        if self.rows.len() == before.len() && before.iter().zip(&self.rows).all(|(a, b)| a.ix == b.ix && a.part == b.part) {
            let mut changed: Vec<std::ops::Range<usize>> = Vec::new();
            for (at, (old, now)) in before.iter().zip(&self.rows).enumerate() {
                if old.same_layout(*now) {
                    continue;
                }
                let row = lead + at;
                match changed.last_mut().filter(|range| range.end == row) {
                    Some(last) => last.end = row + 1,
                    None => changed.push(row..row + 1),
                }
            }
            if !changed.is_empty() {
                self.list.update(cx, |list, cx| {
                    for range in changed {
                        list.remeasure_items(range, cx);
                    }
                });
            }
        } else {
            let kept = before.iter().zip(&self.rows).take_while(|(a, b)| a.same_layout(**b)).count();
            let (old_len, new_len) = (before.len(), self.rows.len());
            self.list.update(cx, |list, cx| list.splice(lead + kept..lead + old_len, new_len - kept, cx));
        }
        cx.notify();
    }
}
