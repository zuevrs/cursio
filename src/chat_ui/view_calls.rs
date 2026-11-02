//! The choice `Calls in a Thread` of the settings, as a Thread that is open takes it up: a run of calls becomes one closed line, or each call gets its
//! row back, with no restart, and the list stays where the reader stands. How the rows are set either way is `Calls` (`list_slots`).

use super::*;

impl ChatView {
    /// Tells the Thread how the work of a turn is set (`Config::thread_calls`): `grouped` is a run of two or more rows of work as one closed line, and
    /// not grouped is a row for each call. Every row is set again from the first of the conversation, since the runs are not the same ones, and what the
    /// reader opened was kept by the first row of a run, which is not the same row now.
    pub fn set_calls_grouped(&mut self, grouped: bool, cx: &mut Context<Self>) {
        let wanted = if grouped { Calls::Grouped } else { Calls::Every };
        if wanted == self.calls {
            return;
        }
        self.calls = wanted;
        self.folds.clear();
        let caught_up = self.terminal.read(cx).chat().is_some_and(|log| log.told == self.told) && !self.states.read(cx).hides_the_list(cx);
        if !caught_up {
            // The list is not built from what the Thread holds yet (see `set_thoughts_shown`): `sync` sets every row when the Thread is ready.
            self.slots.clear();
            return;
        }
        self.set_rows_again(cx);
    }
}
