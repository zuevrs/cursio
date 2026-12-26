//! `Resume at 18:40` by hand (b2064, N08): the person's own press that makes ONE Thread go on by itself when its limit resets, with the switch of the page
//! (`limit_go_on`) left off. It is the same going on as that switch's, so every hold of `verdict` applies to it unchanged; what is new is only who asked, how
//! long it lasts and what the Thread is shown.
//!
//! The press names the stop (the Thread and the row of its footer) and the time the line offered. The window notes the stop in its table of waits if it has not (a
//! person who turned the banners off has no row there), makes the plan of what the Thread is like now (`go_on_baseline`: a Stop, a message or a draft after it holds
//! the reset back) and remembers that THIS Thread was asked for, at THIS stop. At the reset the going on is tried as the switch of the page would try it, and the ask is
//! used up whether it went or was held (what is held falls back to the banner, where the person wants one). Nothing is kept past the window: closing it cancels, as it
//! does for the switch.
//!
//! The line over the field asks what to show (`resume_state_of`): nothing where the switch is on already or where nothing would let the Thread go on alone (an agent that
//! may do everything without asking, or whose power cannot be read, one that went on six times today), the button where one press would do it, and the time where it
//! was asked and nothing holds it now. A Thread that is held after it was asked shows the button again, which is the truth.

use super::*;
use crate::chat_ui::ResumeState;

impl Goings {
    /// This Thread is asked for, at the stop in `row`, to go on at `resets_at`.
    pub(in crate::workspace) fn arm(&mut self, thread: &str, row: usize, resets_at: i64) {
        self.armed.insert(thread.to_string(), (row, resets_at));
    }

    /// The ask of this Thread is let go of; whether there was one.
    pub(in crate::workspace) fn disarm(&mut self, thread: &str) -> bool {
        self.armed.remove(thread).is_some()
    }

    /// Whether the Thread was asked for.
    pub(crate) fn is_armed(&self, thread: &str) -> bool {
        self.armed.contains_key(thread)
    }

    /// Whether any Thread was asked for.
    pub(crate) fn any_armed(&self) -> bool {
        !self.armed.is_empty()
    }

    /// When the Thread goes on, if it was asked for at the stop in `row`.
    fn armed_at(&self, thread: &str, row: usize) -> Option<i64> {
        self.armed.get(thread).filter(|(asked, _)| *asked == row).map(|(_, at)| *at)
    }

    /// How many times the Thread went on in the day before `now`, counted as `goings_in_a_day` counts and leaving the record as it is (the line asks while it draws).
    fn goings_peek(&self, thread: &str, now: i64) -> usize {
        self.sent.get(thread).map_or(0, |times| times.iter().filter(|at| **at > now - DAY).count())
    }
}

impl Workspace {
    /// A press on `Resume at 18:40` in the pane `pane`: the stop of `thread` at `row` goes on by itself at `resets_at`, unless the page's switch does that for every Thread
    /// already or the Thread is not where the stop left it. The table of waits gives the time that is kept where it knows the stop.
    pub(in crate::workspace) fn resume_at_reset(&mut self, pane: PaneId, thread: &str, row: usize, resets_at: i64, cx: &mut Context<Self>) {
        if self.config.limit_go_on {
            return;
        }
        if self.pane_of_thread(thread, cx) != Some(pane) {
            return;
        }
        let Some(plan) = self.go_on_baseline(thread, row, cx) else { return };
        // A second click cannot refresh the Stop count or transfer consent.
        if self.limit_waits.go_on.is_armed(thread) && self.limit_waits.go_on.plans.get(thread) == Some(&plan) {
            return;
        }
        let now = crate::limits::now();
        let at = match self.limit_waits.waiting().iter().find(|wait| wait.thread == thread && wait.row == Some(row)) {
            Some(wait) => wait.resets_at,
            None => {
                let name = self.pane_name(pane, cx);
                if !self.limit_waits.note(LimitWait { thread: thread.to_string(), name, resets_at, row: Some(row) }, now) {
                    return;
                }
                resets_at
            }
        };
        if at <= now {
            return;
        }
        self.limit_waits.go_on.plan(thread, plan);
        self.limit_waits.go_on.arm(thread, row, at);
        self.touch(cx);
    }

    /// A press on `Cancel`: the Thread is no longer asked for. Its wait stays in the table, since the stop is real, and is told of as it would have been.
    pub(in crate::workspace) fn cancel_resume(&mut self, thread: &str, cx: &mut Context<Self>) {
        if self.limit_waits.go_on.disarm(thread) {
            self.limit_waits.go_on.take(thread);
            self.limit_waits.go_on.cancelled.insert(thread.to_owned());
            self.touch(cx);
        }
    }

    /// What the limit line of the stop at `row` of `thread`, in the pane `pane`, may show (see `ResumeState`). What only the Thread knows (its Stops, its field) is `said`: the
    /// line is asked for while the Thread is drawn, and the Thread cannot be read then.
    pub(in crate::workspace) fn resume_state_of(&self, pane: PaneId, thread: &str, row: usize, said: crate::chat_ui::Said, cx: &gpui_kit::App) -> ResumeState {
        if self.config.limit_go_on {
            return ResumeState::Unavailable;
        }
        let Some(held) = self.panes.get(&pane) else { return ResumeState::Unavailable };
        if held.chat.is_none() || self.pane_of_thread(thread, cx) != Some(pane) {
            return ResumeState::Unavailable;
        }
        let terminal = held.terminal.read(cx);
        let Some(log) = terminal.chat() else { return ResumeState::Unavailable };
        if terminal.signing_in() || log.session.as_deref() != Some(thread) || !limit_resume::stands_at(log, Some(row)) {
            return ResumeState::Unavailable;
        }
        let folder = terminal.cwd.clone().or_else(|| log.folder());
        let (level, account, stops) = (level_of(terminal.chat_command(), Some(log)), account_of(&log.who, folder.as_deref()), said.stops);
        let goings_today = self.limit_waits.go_on.goings_peek(thread, crate::limits::now());
        // What would hold the Thread if it were asked for this very moment: only what the person cannot undo by a press counts (its power, its account, the day's count), not
        // a draft or a Stop that came after.
        let mut facts = Facts {
            on: true,
            plan: Some(Plan { target: [0; 32], row, stops, account: account.clone(), level }),
            standing: true,
            stops_now: stops,
            account_now: account,
            drafting: false,
            level,
            goings_today,
        };
        if verdict(&facts).is_err() {
            return ResumeState::Unavailable;
        }
        // What is offered where it is not asked for. A Thread that the window found at its stop when Cursio was started again has no moment of its own to count the words of the stop from (`limit_found`): the line
        // offers the reset that the window kept for this very Thread, and nothing where it kept none, and never a time counted from the moment the Thread was found.
        let free = || {
            if terminal.status_found() {
                crate::workspace::limit_found::kept_reset(self.limit_waits.waiting(), log, crate::limits::now()).map_or(ResumeState::Unavailable, ResumeState::FreeAt)
            } else {
                ResumeState::Free
            }
        };
        let Some(at) = self.limit_waits.go_on.armed_at(thread, row) else { return free() };
        facts.plan = self.limit_waits.go_on.plans.get(thread).cloned();
        facts.drafting = said.drafting;
        if verdict(&facts).is_ok() && facts.plan.as_ref().is_some_and(|plan| self.reset_target(pane, row, cx) == Some(plan.target)) {
            ResumeState::Armed(at)
        } else {
            free()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_is_asked_for_at_its_stop_and_only_at_that_one_and_the_ask_is_let_go_of_once() {
        let mut goings = Goings::default();
        assert!(!goings.any_armed() && !goings.is_armed("t"));
        goings.arm("t", 4, 1_790_007_200);
        assert!(goings.any_armed() && goings.is_armed("t") && !goings.is_armed("other"));
        assert_eq!(goings.armed_at("t", 4), Some(1_790_007_200));
        assert_eq!(goings.armed_at("t", 5), None, "a Thread that stops again at another row is not the stop that was asked for");
        assert!(goings.disarm("t") && !goings.disarm("t"), "let go of once");
        assert!(!goings.any_armed());
    }

    #[test]
    fn the_goings_of_the_day_are_counted_without_being_forgotten() {
        let mut goings = Goings::default();
        let now = 1_790_100_000;
        goings.record("t", now - DAY - 1);
        goings.record("t", now - 10);
        goings.record("t", now - 5);
        assert_eq!(goings.goings_peek("t", now), 2, "the going of more than a day ago is not counted");
        assert_eq!(goings.sent["t"].len(), 3, "and asking leaves the record as it was");
        assert_eq!(goings.goings_peek("nobody", now), 0);
    }
}
