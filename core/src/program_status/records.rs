//! The records of ONE pane (the spec's "terminal": one pty): what the programs that run in it said of themselves, one record for each id, and
//! what takes them away. A pure model: the reports that were read and the pane's own events go in, the records come out, and `look` says what a
//! rail may take of them. It reads no clock, holds no pane and starts nothing; the pane that carries it is the server's
//! (`server_program_status.rs`).
//!
//! Every text in a record is a stranger's, so it is kept only as `shown` made it (one line, nothing that shows nothing or turns a line round,
//! cut): a record holds no more than a rail could show of it, and none holds a text that was not made fit.
//!
//! What was found about the events (`osc.rs`): the shell's new prompt (OSC 133 `A`) and the full reset (RIS, `ESC c`) are in the bytes that the
//! server's scanner reads, so they are events here; the soft reset (DECSTR, `CSI ! p`) takes nothing away by the spec and is no event; the end of
//! the process is the server's own knowledge (`PaneInner::exited`), not a byte. A window holds no records: it is told what the rail shows.

use super::{Id, Kind, Report, State, shown};
use std::collections::HashMap;

/// Records of one pane at most: the spec's own cap (a terminal must hold at least 64). One more takes away the one that was least recently
/// updated.
pub const MOST_RECORDS: usize = 256;
/// What a record keeps of its `msg` and of its `title`, in characters, once made fit to be shown. The longest message that the rest of the server
/// keeps of an agent is the same 160 (`wire::MAX_MESSAGE`); a title is a short label. Both are below the spec's 2048 and 192 bytes on purpose: the
/// reader (`parse`) holds to the spec's numbers and the pane keeps only what it can show.
pub const MSG_KEPT: usize = crate::wire::MAX_MESSAGE;
pub const TITLE_KEPT: usize = 64;

/// A record as the pane keeps it: what its last report said, with the texts made fit to be shown. Its state is never `Clear`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub state: State,
    pub kind: Option<Kind>,
    pub progress: Option<u8>,
    /// What the report itself said: `Records::app_of` is the one a record with none takes from above.
    pub app: Option<String>,
    pub title: Option<String>,
    pub msg: Option<String>,
}

/// What happens to the records of a pane, in the order it happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A report that was read whole (`parse`).
    Report(Report),
    /// OSC 133 `A`: the shell draws a new prompt, so what ran before it is over.
    Prompt,
    /// The process of the pane ended.
    Exit,
    /// RIS, the full reset. DECSTR, the soft one, is no event: it takes nothing away.
    Reset,
}

struct Held {
    record: Record,
    /// How many reports the pane had taken when this record was last said: the least recently updated is the one with the smallest. A counter and
    /// no clock, so that nothing here depends on the time a test ran at.
    at: u64,
}

/// The records of a pane: one for each id, the root having none.
#[derive(Default)]
pub struct Records {
    held: HashMap<Option<Id>, Held>,
    reports: u64,
}

/// What a rail may take of the records of a pane: the state of the ROOT record and the words that go with it. The rail has one dot and one
/// line of words for a pane, and a child never makes a dot of its own (a pane with no root has no look).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub state: State,
    pub kind: Option<Kind>,
    pub progress: Option<u8>,
    /// The words for the line that the rail already draws for a hook's message: the root's `msg`; or the `title` and `msg` of the worst of the
    /// children when that one is worse than the root (`blocked` over `error` over `working` over `done` over `idle`), so that a worker that
    /// waits for the person is not hidden behind a root that says it works.
    pub words: Option<String>,
}

/// How much a state asks of a person, for the choice of the child that the line speaks of.
fn rank(state: State) -> u8 {
    match state {
        State::Blocked => 4,
        State::Error => 3,
        State::Working => 2,
        State::Done => 1,
        State::Idle | State::Clear => 0,
    }
}

/// A text as a record keeps it: made fit to be shown, and none when nothing is left of it.
fn fit(text: &str, most: usize) -> Option<String> {
    Some(shown(text, most)).filter(|text| !text.is_empty())
}

impl Records {
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.held.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Takes one event of the pane's life in. A report replaces its record whole; `clear` takes records away; the end of the process and a new
    /// prompt take away what is only true while a program runs (`working`, `blocked`) and `idle` with them, and leave `done` and `error`, which
    /// outlive the program and are the person's to see; a full reset takes all.
    ///
    /// `idle` goes because it says "at rest, waiting for the next instruction" of a program that is no longer there, and the rail draws it as it
    /// draws a pane that said nothing: kept, it would hold a place of the 256 and the `app` of a program that has ended.
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Report(report) => self.say(report),
            Event::Prompt | Event::Exit => self.held.retain(|_, held| matches!(held.record.state, State::Done | State::Error)),
            Event::Reset => self.held.clear(),
        }
    }

    fn say(&mut self, report: Report) {
        let Report { state, id, kind, progress, app, title, msg } = report;
        if state == State::Clear {
            match id {
                None => self.held.clear(),
                // The id and everything beneath it, by whole segments (`a` takes `a/b`, never `ab`); a parent that was never said takes its children.
                Some(id) => self.held.retain(|at, _| !at.as_ref().is_some_and(|at| at.is_at_or_under(&id))),
            }
            return;
        }
        self.reports += 1;
        if !self.held.contains_key(&id) && self.held.len() >= MOST_RECORDS {
            let oldest = self.held.iter().min_by_key(|(_, held)| held.at).map(|(at, _)| at.clone());
            if let Some(oldest) = oldest {
                self.held.remove(&oldest);
            }
        }
        let record = Record {
            state,
            kind,
            progress,
            app,
            title: title.and_then(|text| fit(&text, TITLE_KEPT)),
            msg: msg.and_then(|text| fit(&text, MSG_KEPT)),
        };
        self.held.insert(id, Held { record, at: self.reports });
    }

    /// The record of `id` (none is the root).
    #[cfg(test)]
    pub fn get(&self, id: Option<&Id>) -> Option<&Record> {
        self.held.get(&id.cloned()).map(|held| &held.record)
    }

    /// The app that a record is of: its own, else the nearest record above it that has one (a parent that was never said is passed over), and
    /// at the top the root's. Nothing shows an app yet, so only the tests ask.
    #[cfg(test)]
    pub fn app_of(&self, id: Option<&Id>) -> Option<&str> {
        if let Some(app) = self.get(id).and_then(|record| record.app.as_deref()) {
            return Some(app);
        }
        let id = id?;
        for above in id.ancestors() {
            let above = Id::new(above.as_bytes());
            if let Some(app) = self.get(above.as_ref()).and_then(|record| record.app.as_deref()) {
                return Some(app);
            }
        }
        self.get(None).and_then(|root| root.app.as_deref())
    }

    /// What a rail takes of these records, or none when there is no root record.
    pub fn look(&self) -> Option<Look> {
        let root = &self.held.get(&None)?.record;
        let worst = self
            .held
            .iter()
            .filter(|(id, _)| id.is_some())
            .max_by_key(|(_, held)| (rank(held.record.state), held.at))
            .map(|(_, held)| &held.record)
            .filter(|child| rank(child.state) > rank(root.state));
        let words = match worst {
            Some(child) => match (child.title.as_deref(), child.msg.as_deref()) {
                (Some(title), Some(msg)) => fit(&format!("{title}: {msg}"), MSG_KEPT),
                (title, msg) => title.or(msg).map(str::to_string),
            },
            None => root.msg.clone(),
        };
        Some(Look { state: root.state, kind: root.kind, progress: root.progress, words })
    }
}
