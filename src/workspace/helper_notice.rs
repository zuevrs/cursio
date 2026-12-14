//! The ends of a Manager's helpers that come together, as ONE notice in the Manager's name. The rule is `notify::helpers` (what is together, and what is never merged: a helper that asks or
//! failed keeps its own notice); what is here is the window's side of it.
//!
//! The window keeps, for each Manager, what it told of that Manager's helpers since the person last looked (`Ends`). Each end that is about to be told is put in, the rule is asked what the
//! events make, and when the end joins another the notice is the Manager's: `3 workers finished`, under the Manager's own name and with its folder, as the banner of any pane has the pane's
//! name over its words. The shell tells it as one banner and then as the same banner told again with the new count, so the system shows one line that grows and not a line for every end.
//! The first end of a burst is told as it always was; so is every ask, every failure, and every end of a pane that has no Manager here (a Thread that the person began, or one whose Manager
//! is closed). Nothing is told while the window is in front, so nothing is kept then either: the person is back, and the next end begins a new notice (`finish_seen`).
//!
//! Time is the window's clock (`widgets::clock_elapsed`), handed to the rule as an argument; the rule reads none.

use super::*;
use crate::notify::helpers::{self, Event, Happened, Notice as Told, Voice};

/// What the notice of a Manager's helpers says of how many finished: `3 workers finished`, the count in the word that a person reads for them (`worker_word`).
pub(super) fn finished_words(count: usize) -> String {
    tr_f!("{count} finished", count = crate::worker_word::counted(count as u64))
}

/// What was told of each Manager's helpers, for as long as the notice that it makes is news.
#[derive(Default)]
pub(super) struct Ends {
    by_manager: HashMap<PaneId, Vec<Event>>,
}

impl Ends {
    /// Notes that `what` happened to `pane`, a helper of `manager`, at `now`, and gives the notice that it makes with what was noted before.
    pub(super) fn note(&mut self, manager: PaneId, pane: PaneId, what: Happened, now: Duration) -> Option<Told> {
        let events = self.by_manager.entry(manager).or_default();
        events.push(Event { pane, what, at: now });
        let told = helpers::notices(Some(manager), events, now);
        // What came before the oldest notice that still stands was told long ago: it takes no part in what comes next.
        let from = told.iter().map(|notice| notice.since).min().unwrap_or(now);
        events.retain(|event| event.at >= from);
        helpers::of(&told, pane, what).cloned()
    }

    /// A Manager is closed: what was told of its helpers is no more to be told with.
    pub(super) fn forget_manager(&mut self, manager: PaneId) {
        self.by_manager.remove(&manager);
    }

    /// The person is back and has seen what was told: the next end begins a new notice.
    pub(super) fn clear(&mut self) {
        self.by_manager.clear();
    }
}

impl Workspace {
    /// What the notice of a pane that is about to be told comes to, when the pane is a helper that has a Manager here and the notice is of the kinds that the rule knows (an end, an ask, a
    /// failure): where the end joins others of the same Manager that came within the bound, the Manager's notice with the panes it speaks for, to be told in place of the line of this end.
    /// None for everything else, which is told as it always was.
    pub(super) fn helpers_together(&mut self, id: PaneId, kind: Kind, cx: &gpui_kit::App) -> Option<(Note, Vec<PaneId>)> {
        let what = match kind {
            Kind::Finished => Happened::Ended,
            Kind::Waiting => Happened::Asked,
            Kind::Failed => Happened::Failed,
            _ => return None,
        };
        let manager = self.manager_of_pane(id)?;
        let told = self.helper_ends.note(manager, id, what, widgets::clock_elapsed())?;
        match told.voice {
            Voice::Manager(head) if told.what == Happened::Ended => {
                let note = self.note(head, Kind::Finished, None, Some(finished_words(told.panes.len())), cx);
                Some((note, told.panes))
            }
            _ => None,
        }
    }
}
