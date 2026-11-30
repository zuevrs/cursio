//! The tabs that `activity_idle` keeps in the list of what goes on (`build117`, t1).
//!
//! The eye of the vertical tabs lists a tab for an agent in it or a pane that rang. With the switch on it also lists a tab where a program
//! that is no agent has had the front of the shell for a few seconds (`RUNNING_AFTER`: a command that comes and goes sooner is the person
//! typing, and the list would jump at every `ls`), for as long as it runs and however quiet it is, and a tab where such a program ended
//! until the person has SEEN the tab: it was in front, with the window in front, for `SEEN_AFTER`, or its row was clicked. A program that
//! ended while its tab was looked at is seen already and leaves nothing.
//!
//! This window keeps what it has seen in memory and nowhere else: a window that is closed and opened again lists the programs that run and
//! none that ended before it opened. Another window on the same session (on another computer) keeps a mark of its own.

use super::*;
use crate::sidebar::Idle;
use std::collections::HashMap;

/// How long a program has to have the front of a plain shell before its tab counts as going on.
pub(super) const RUNNING_AFTER: Duration = Duration::from_secs(3);
/// How long a tab has to be in front, with the window in front, for a program that ended in it to be taken as seen.
pub(super) const SEEN_AFTER: Duration = Duration::from_secs(1);

/// A program that has the front of the shell of a pane: what it is called, how it was named when it was found (a change of that is another
/// program), and since when it has had the front.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Running {
    raw: String,
    name: String,
    since: Instant,
}

/// A program that ended in a pane that was counted as going on, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ended {
    name: String,
    at: Instant,
}

/// What the list of what goes on knows of the programs of the panes: the ones that run and the ones that ended unseen. It is data and a clock
/// and asks the window for nothing, so that the hostile cases are pinned apart from it.
#[derive(Default)]
pub(super) struct IdleTabs {
    running: HashMap<PaneId, Running>,
    ended: HashMap<PaneId, Ended>,
    /// The tab that was in front, with the window in front, at the last look, and since when.
    looking: Option<(u64, Instant)>,
    /// The panes that counted as going on at the last look, so that the window is drawn again when another one crosses `RUNNING_AFTER`.
    counted: Vec<PaneId>,
}

impl IdleTabs {
    /// Whether there is nothing at all kept.
    pub(super) fn is_empty(&self) -> bool {
        self.running.is_empty() && self.ended.is_empty() && self.looking.is_none() && self.counted.is_empty()
    }

    /// Everything is let go of: the switch was turned off.
    pub(super) fn clear(&mut self) {
        *self = IdleTabs::default();
    }

    /// What is in front of the pane now: a program that is no shell and no agent (`raw`, and `name` as a line calls it), or nothing. A
    /// program that was found already keeps its time; another one begins it again. What ended unseen in the pane stays marked until the
    /// tab is seen, whatever starts after it: the new program takes the row's words only once it has run long enough to count.
    pub(super) fn front_of(&mut self, pane: PaneId, program: Option<(&str, &str)>, now: Instant) {
        match program {
            None => {
                self.running.remove(&pane);
            }
            Some((raw, name)) => {
                if self.running.get(&pane).is_none_or(|known| known.raw != raw) {
                    self.running.insert(pane, Running { raw: raw.to_string(), name: name.to_string(), since: now });
                }
            }
        }
    }

    /// The program of the pane ended and the shell is back. A program that was counted as going on leaves the mark, unless the tab was
    /// looked at as it ended (`seen`); one that was not counted yet (it came and went) leaves none.
    pub(super) fn finished(&mut self, pane: PaneId, seen: bool, now: Instant) {
        let Some(program) = self.running.remove(&pane) else { return };
        if !seen && now.saturating_duration_since(program.since) >= RUNNING_AFTER {
            self.ended.insert(pane, Ended { name: program.name, at: now });
        }
    }

    /// The panes are no longer to be marked: the person looked at their tab, or clicked its row.
    pub(super) fn seen(&mut self, panes: &[PaneId]) -> bool {
        let before = self.ended.len();
        self.ended.retain(|pane, _| !panes.contains(pane));
        self.ended.len() != before
    }

    /// One look at which tab is in front: `front` is its identity and panes, or nothing while the window is not in front. A tab that has been
    /// in front for `SEEN_AFTER` has its marks taken off. Whether any went.
    pub(super) fn look(&mut self, front: Option<(u64, &[PaneId])>, now: Instant) -> bool {
        let Some((tab, panes)) = front else {
            self.looking = None;
            return false;
        };
        match self.looking {
            Some((was, since)) if was == tab => now.saturating_duration_since(since) >= SEEN_AFTER && self.seen(panes),
            _ => {
                self.looking = Some((tab, now));
                false
            }
        }
    }

    /// The panes that are no more (closed, moved to another computer) are forgotten.
    pub(super) fn forget_gone(&mut self, alive: impl Fn(PaneId) -> bool) {
        self.running.retain(|pane, _| alive(*pane));
        self.ended.retain(|pane, _| alive(*pane));
    }

    /// The panes that count as going on at `now`, in order of number.
    fn counted_at(&self, now: Instant) -> Vec<PaneId> {
        let mut panes: Vec<PaneId> =
            self.running.iter().filter(|(_, program)| now.saturating_duration_since(program.since) >= RUNNING_AFTER).map(|(pane, _)| *pane).collect();
        panes.sort_unstable();
        panes
    }

    /// Whether the set of panes that count as going on is another since the last look, and what it is now.
    pub(super) fn counted_changed(&mut self, now: Instant) -> bool {
        let counted = self.counted_at(now);
        std::mem::replace(&mut self.counted, counted.clone()) != counted
    }

    /// What one pane has going on: a program that has run long enough to count, else one that ended in it unseen, else nothing, and for how
    /// long it has been so, in seconds.
    pub(super) fn of_pane(&self, pane: PaneId, now: Instant) -> (Idle, Option<u64>) {
        self.of_tab(&[pane], now)
    }

    /// What the tab with these panes has going on, and for how long it has been so, in seconds: what runs first (the one that has run the
    /// longest, when several do), else what ended unseen (the latest).
    pub(super) fn of_tab(&self, panes: &[PaneId], now: Instant) -> (Idle, Option<u64>) {
        let running = panes
            .iter()
            .filter_map(|pane| self.running.get(pane))
            .filter(|program| now.saturating_duration_since(program.since) >= RUNNING_AFTER)
            .min_by_key(|program| program.since);
        if let Some(program) = running {
            return (Idle::Running(program.name.clone()), Some(now.saturating_duration_since(program.since).as_secs()));
        }
        match panes.iter().filter_map(|pane| self.ended.get(pane)).max_by_key(|ended| ended.at) {
            Some(ended) => (Idle::Ended(ended.name.clone()), Some(now.saturating_duration_since(ended.at).as_secs())),
            None => (Idle::Nothing, None),
        }
    }
}

impl Workspace {
    /// Whether the list of what goes on is asked to keep the tabs of programs.
    pub(super) fn idle_listed(&self) -> bool {
        self.config.activity_idle
    }

    /// What the tab with these panes has going on for the list of what goes on: nothing unless the switch and the eye are both on.
    pub(super) fn tab_idle(&self, leaves: &[PaneId]) -> (Idle, Option<u64>) {
        if !self.idle_listed() || !self.sidebar.activity {
            return (Idle::Nothing, None);
        }
        self.sidebar.idle.of_tab(leaves, widgets::now())
    }

    /// What one pane has going on for the lines under a tab (`each_rows.rs`): nothing unless the switch and the eye are both on.
    pub(super) fn pane_idle(&self, pane: PaneId, now: Instant) -> (Idle, Option<u64>) {
        if !self.idle_listed() || !self.sidebar.activity {
            return (Idle::Nothing, None);
        }
        self.sidebar.idle.of_pane(pane, now)
    }

    /// The program in front of a pane, as the list of what goes on takes it: none for a shell at its prompt, for an agent (it says how it
    /// is itself), for a pane whose program ended, and for a name that is blank.
    fn idle_program(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, String)> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost || terminal.status.is_some() {
            return None;
        }
        let raw = terminal.process.as_deref()?.trim();
        if raw.is_empty() || is_shell(raw) || self.is_agent(raw) {
            return None;
        }
        Some((raw.to_string(), mark::program_name(raw)))
    }

    /// Looked at about once a second (with the quiet look): which programs have the front of their panes, whether another pane has
    /// run long enough to count, and whether the tab in front has been looked at long enough for what ended in it to be seen.
    pub(super) fn idle_tick(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.idle_listed() {
            if !self.sidebar.idle.is_empty() {
                self.sidebar.idle.clear();
                cx.notify();
            }
            return;
        }
        let now = widgets::now();
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let program = self.idle_program(id, cx);
            self.sidebar.idle.front_of(id, program.as_ref().map(|(raw, name)| (raw.as_str(), name.as_str())), now);
        }
        let panes = &self.panes;
        self.sidebar.idle.forget_gone(|id| panes.contains_key(&id));
        let front = self.tabs.get(self.active).map(|tab| (tab.id, self.float.panes(tab)));
        let looked = notify::window_active(window) && self.in_front;
        let seen = self.sidebar.idle.look(front.as_ref().filter(|_| looked).map(|(tab, panes)| (*tab, panes.as_slice())), now);
        if self.sidebar.idle.counted_changed(now) || seen {
            cx.notify();
        }
    }

    /// The program in front of a pane ended and the shell is back (`TerminalEvent::Finished`): what ran long enough to count leaves a mark
    /// on its tab, unless the tab is the one being looked at.
    pub(super) fn idle_finished(&mut self, id: PaneId, window: &Window, cx: &mut Context<Self>) {
        if !self.idle_listed() {
            return;
        }
        let looked = notify::window_active(window)
            && self.in_front
            && self.tabs.get(self.active).is_some_and(|tab| self.float.holds(tab, id));
        self.sidebar.idle.finished(id, looked, widgets::now());
        cx.notify();
    }

    /// The palette command: the other of the two, saved like the switch of Settings, Appearance.
    pub(super) fn toggle_activity_idle(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::ActivityIdle(!self.config.activity_idle)));
    }

    /// The row of the tab at `ix` was clicked: it was seen, and what ended in it is no longer kept for it.
    pub(super) fn idle_seen_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(panes) = self.tabs.get(ix).map(|tab| self.float.panes(tab)) else { return };
        if self.sidebar.idle.seen(&panes) {
            cx.notify();
        }
    }
}
