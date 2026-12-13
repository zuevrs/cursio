//! Closing the tab of a helper that has finished, for a person who asked for it (`[orchestration] helpers_close`; `never` is what the window does until then).
//!
//! A helper's tab is a tab whose one pane a Manager started. The rule is `why_it_stays`: such a tab closes only when the helper has finished and what it said was seen (`Stand::Done`:
//! a helper that finished while the person was away is `Unread` until they look at it), nothing of it is at work or waits (a turn, a question, a message in its queue, a program or a
//! helper that it started and that still runs), no words stand unsent in its field, the tab is not the one in front, it holds no other pane, and it is not kept (the pin of a tab is the
//! person's word that it stays). The window keeps since when each helper has been so calm, and the tab closes when that is as long as the setting says; whatever stirs the helper again (a message to it, a
//! look at it, the pin) begins the time anew. Time is the window's own clock (`widgets::clock_elapsed`), which a test moves with `advance_clock`; the look is made by the timer that
//! looks for quiet agents (`look_for_quiet`), so a tab closes within a second of its time. The tab goes as a tab closed by hand does (`close_tab_at`), so it is kept to be reopened.

use super::asleep_watch::from_log;
use super::*;
use crate::activity::Stand;
use std::time::Duration;

/// Since when each helper's tab has been calm, on the window's clock.
#[derive(Default)]
pub(super) struct Calm {
    since: HashMap<PaneId, Duration>,
}

/// What the rule is given of the tab of a helper (a tab whose first pane a Manager started).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    /// The helper is the one pane of its tab (a float counts): a tab that holds more than the helper is not the helper's to close.
    pub alone: bool,
    /// The tab is kept: it has the pin.
    pub kept: bool,
    /// How the helper stands (`activity::Stand`): `Done` is finished and seen.
    pub stand: Stand,
    /// Something of it is at work or waits: a turn, a question, a message in its queue, a program or a helper of its own that runs.
    pub busy: bool,
    /// Words stand in its field that were not sent.
    pub draft: bool,
    /// The tab is in front: someone may be reading it.
    pub in_front: bool,
}

/// Why a tab stays, the first that is so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stays {
    Shared,
    Kept,
    NotDone,
    Busy,
    Draft,
    InFront,
}

/// Why the tab stays open now, or none where it is calm and may close when its time is over.
pub(super) fn why_it_stays(facts: &Facts) -> Option<Stays> {
    if !facts.alone {
        return Some(Stays::Shared);
    }
    if facts.kept {
        return Some(Stays::Kept);
    }
    if facts.stand != Stand::Done {
        return Some(Stays::NotDone);
    }
    if facts.busy {
        return Some(Stays::Busy);
    }
    if facts.draft {
        return Some(Stays::Draft);
    }
    if facts.in_front {
        return Some(Stays::InFront);
    }
    None
}

impl Calm {
    /// Takes in the helpers that are calm now and gives back the ones that have been for `after` or more. A helper that is not in `calm` is forgotten: its time begins again when it is.
    pub(super) fn look(&mut self, now: Duration, calm: &[PaneId], after: Duration) -> Vec<PaneId> {
        self.since.retain(|id, _| calm.contains(id));
        let mut due = Vec::new();
        for id in calm {
            let since = *self.since.entry(*id).or_insert(now);
            if now.saturating_sub(since) >= after {
                due.push(*id);
            }
        }
        due
    }

    /// Forgets every time: the setting is `never`, or says nothing is closed.
    pub(super) fn forget(&mut self) {
        self.since.clear();
    }
}

impl Workspace {
    /// Closes the tab of each helper that has been calm for as long as `[orchestration] helpers_close` says. Called by the timer that looks for quiet agents, so at most once a second;
    /// with `never` it only forgets the times.
    pub(super) fn close_calm_helpers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(after) = self.config.orchestration.helpers_close.after() else {
            self.calm_helpers.forget();
            return;
        };
        let now = widgets::clock_elapsed();
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut calm = Vec::new();
        for tab in &self.tabs {
            let panes = self.float.panes(tab);
            let Some(&id) = panes.first() else { continue };
            // Most tabs are no helper's: that fact first, so that only the tab of a helper is looked into.
            if self.session.parent_pane(id).is_none() {
                continue;
            }
            let Some(pane) = self.panes.get(&id) else { continue };
            let terminal = pane.terminal.read(cx);
            let state = terminal.status.as_ref().map(|status| status.state);
            let own = terminal.chat().map(from_log);
            let facts = Facts {
                alone: panes.len() == 1,
                kept: tab.pinned,
                stand: Stand::of(state, pane.attention),
                busy: own.is_some_and(|own| own.at_work()),
                draft: pane.chat.as_ref().is_some_and(|chat| !chat.read(cx).draft(cx).trim().is_empty()),
                in_front: front == Some(tab.id),
            };
            if why_it_stays(&facts).is_none() {
                calm.push(id);
            }
        }
        for id in self.calm_helpers.look(now, &calm, after) {
            // What the helper started and that still runs would be cut short by the end of its pane: looked at last, for it costs a look at the processes.
            if self.runs_for(id, cx) {
                continue;
            }
            if let Some(ix) = self.tab_of_pane(id) {
                let gone = self.float.panes(&self.tabs[ix]);
                self.close_unasked(&gone, window, cx, |this, window, cx| this.close_tab_for_good(ix, window, cx));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A helper that finished, was read, stands alone in its tab, has nothing at work or unsent, is not kept and is not in front: calm.
    fn calm() -> Facts {
        Facts { alone: true, kept: false, stand: Stand::Done, busy: false, draft: false, in_front: false }
    }

    #[test]
    fn a_helper_that_finished_and_was_read_and_stands_alone_out_of_front_is_calm() {
        assert_eq!(why_it_stays(&calm()), None);
    }

    #[test]
    fn each_fact_that_is_not_so_keeps_the_tab_open_and_names_the_reason() {
        let cases: [(&str, Facts, Stays); 6] = [
            ("a tab that holds more than the helper", Facts { alone: false, ..calm() }, Stays::Shared),
            ("a tab that is kept", Facts { kept: true, ..calm() }, Stays::Kept),
            ("a helper that is not done: it is at work", Facts { stand: Stand::Running, ..calm() }, Stays::NotDone),
            ("a helper that has something at work, waiting or queued", Facts { busy: true, ..calm() }, Stays::Busy),
            ("a helper whose field holds words that were not sent", Facts { draft: true, ..calm() }, Stays::Draft),
            ("the tab in front", Facts { in_front: true, ..calm() }, Stays::InFront),
        ];
        for (what, facts, why) in cases {
            assert_eq!(why_it_stays(&facts), Some(why), "{what}");
        }
        // Whatever else the helper stands as, it is not done and seen: asking, failed, finished while nobody looked, and an agent that has said nothing.
        for stand in [Stand::NeedsYou, Stand::Failed, Stand::Unread, Stand::Running, Stand::Draft] {
            assert_eq!(why_it_stays(&Facts { stand, ..calm() }), Some(Stays::NotDone), "{stand:?}");
        }
    }

    #[test]
    fn the_first_reason_is_the_one_that_is_told_when_several_are_so() {
        let all = Facts { alone: false, kept: true, stand: Stand::Unread, busy: true, draft: true, in_front: true };
        assert_eq!(why_it_stays(&all), Some(Stays::Shared));
        assert_eq!(why_it_stays(&Facts { alone: true, ..all }), Some(Stays::Kept));
        assert_eq!(why_it_stays(&Facts { alone: true, kept: false, ..all }), Some(Stays::NotDone));
        assert_eq!(why_it_stays(&Facts { alone: true, kept: false, stand: Stand::Done, ..all }), Some(Stays::Busy));
        assert_eq!(why_it_stays(&Facts { alone: true, kept: false, stand: Stand::Done, busy: false, ..all }), Some(Stays::Draft));
        assert_eq!(why_it_stays(&Facts { alone: true, kept: false, stand: Stand::Done, busy: false, draft: false, ..all }), Some(Stays::InFront));
    }

    #[test]
    fn a_helper_is_due_when_it_has_been_calm_for_the_time_and_not_before() {
        let (after, mut calm) = (Duration::from_secs(300), Calm::default());
        assert!(calm.look(Duration::from_secs(10), &[7], after).is_empty(), "the time begins at the first look");
        assert!(calm.look(Duration::from_secs(309), &[7], after).is_empty(), "a second short of it");
        assert_eq!(calm.look(Duration::from_secs(310), &[7], after), vec![7], "as long as it says");
        assert_eq!(calm.look(Duration::from_secs(900), &[7], after), vec![7], "and for as long as it stays calm");
    }

    #[test]
    fn a_helper_that_stirs_begins_its_time_anew_and_each_helper_has_its_own() {
        let (after, mut calm) = (Duration::from_secs(300), Calm::default());
        calm.look(Duration::from_secs(0), &[7], after);
        calm.look(Duration::from_secs(200), &[7, 8], after);
        // Seven stirred at 250 s (it is not in the list), eight went on calm: only eight has been calm for the time at 500 s.
        assert!(calm.look(Duration::from_secs(250), &[8], after).is_empty());
        assert_eq!(calm.look(Duration::from_secs(500), &[7, 8], after), vec![8], "seven begins again at 500 s, eight began at 200 s");
        assert_eq!(calm.look(Duration::from_secs(800), &[7, 8], after), vec![7, 8]);
        calm.forget();
        assert!(calm.look(Duration::from_secs(900), &[7, 8], after).is_empty(), "forgotten times begin again");
    }
}
