//! The pane's own program says how it is (`OSC 7501`, `program_status.rs`), and the rail is told of it by the door that the hooks use: one word at
//! a time, applied under the pane's lock in the order the words are applied (`apply_told`), so the newest word for the pane is the one that wins
//! whoever said it. What a program says is a stranger's text: it is shown on the rail through `program_status::shown` and goes no further
//! (`propagate_to_parent_with` leaves it out of what a Manager is told and of what is typed into the Manager's input).
//!
//! Where each word comes from in `hear_output` (`server.rs`): a report is read from the pane's output by the scanner of what agents say, an end of
//! the program (a prompt, the end of a command of the shell) or a full reset by the same scanner, and the process's own end by `wait_pane`.

use super::*;
use crate::program_status::{Gist, Rail, Source, Told};

/// What `PaneInner::last_status_source` says of a status that a program's own report made.
pub(super) const SOURCE: &str = "osc7501";

impl PaneInner {
    /// How the rail stands now, as the pane's voice reads it: what it says, whose word it is, and how long ago it was told.
    fn rail_for_voice(&self, now: Instant) -> Rail {
        let gist = match self.status.as_ref().map(|status| status.state) {
            None => Gist::Nothing,
            Some(AgentState::Working) => Gist::Working,
            Some(AgentState::Waiting) => Gist::Waiting,
            Some(AgentState::Done) => Gist::Done,
            Some(AgentState::Error) => Gist::Error,
        };
        let source = match self.last_status_source {
            Some("hook") => Source::Hook,
            Some(SOURCE) => Source::Report,
            _ => Source::Other,
        };
        let ago = self.last_status_at.map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        Rail { gist, source, ago }
    }

    /// How long ago the program in this pane last told the server how it stands in its own voice (a hook, or a report on the terminal's own
    /// channel), for the Agents page (`Heard 2m ago`, `Not heard yet`: `build195` h4). None when no word of it stands now (the shell came back),
    /// and when the word that stands was made by the server from the screen (`"screen"`) or is a helper's note on its Manager (`"subagent"`):
    /// neither is the program telling how it stands, so a pane whose last word is one of those is not claimed as heard until its program
    /// says one of its own. The newest word is the only one the server keeps, which is why that can show for a moment after a key.
    pub(super) fn heard_ago(&self, now: Instant) -> Option<Duration> {
        self.status.as_ref()?;
        match self.last_status_source {
            Some("hook" | "osc" | SOURCE) => self.last_status_at.map(|at| now.saturating_duration_since(at)),
            _ => None,
        }
    }
}

impl PaneInner {
    /// Whether a word that says `said` over a rail that says `before` is the one that a program's own report told a moment ago, for a state that asks:
    /// the same change told twice, which `apply_said` makes one word and so one notice. A word of the report's own is never that.
    pub(super) fn report_told_it(&self, before: AgentState, said: AgentState) -> bool {
        before == AgentState::Waiting
            && said == AgentState::Waiting
            && self.last_status_source != Some(SOURCE)
            && self.voice.said(Gist::Waiting, self.voice.now())
    }
}

/// What a word of a report is, in the terms of the door that the hooks use. A report says no task, no session and no agent: what a hook said of
/// them before stays. `hook_words_stand` is whether a hook gave the pane words of its steps (its `activity`): a program's own line is then left
/// out of a `Working` word, for the steps are what the rail reads there.
fn said_of(told: &Told, hook_words_stand: bool) -> Said {
    match told {
        Told::Nothing => Said::nothing(),
        Told::Working { words } => Said::of(AgentState::Working, words.as_deref().filter(|_| !hook_words_stand)),
        Told::Waiting { approval, words } => {
            let what = words.clone().unwrap_or_default();
            Said { act: Some(if *approval { Note::Approval(what) } else { Note::Asks(what) }), ..Said::of(AgentState::Waiting, words.as_deref()) }
        }
        Told::Done { words } => Said::of(AgentState::Done, words.as_deref()),
        Told::Error { words } => Said::of(AgentState::Error, words.as_deref()),
    }
}

impl Server {
    /// Tells the rail what the pane's records say now, when they say something that it was not told and the pane's gaps allow it
    /// (`program_status::Voice`). It is asked after the bytes of a read that held a word of the protocol, and by the watcher for a word that a
    /// gap held back.
    pub(super) fn tell_program_status(&self, pane: &Pane, inner: &mut PaneInner) {
        if inner.exited.is_some() {
            return;
        }
        let now = inner.voice.now();
        let rail = inner.rail_for_voice(now);
        let Some(told) = inner.voice.due(now, rail) else {
            return;
        };
        let said = said_of(&told, !inner.trail.is_empty());
        inner.last_status_source = Some(SOURCE);
        self.apply_told(pane, inner, said);
    }
}
