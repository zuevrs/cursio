//! What each press of a button of the Agents page is doing, and what it came to, kept for the page (the owner's A741: `Install extension` of OpenCode seemed to do nothing, for the
//! page let go of what a press had said as soon as the person went to another page and came back, and a second press was dropped without a word). ONE record for each button of an
//! agent, in the window's own model (`SetUp`) and never in the session server: the files that a press changes are this person's and the server has no part in them.
//!
//! A record is `Going` from the press to its end, then `Done` or `Failed`, and the page keeps that for ten minutes (`KEPT`, counted from the end): it is there after a visit to
//! another page and back, and then it is let go, so that a row does not carry an old answer for ever. A press of a button that is at work JOINS the press that is at work and
//! starts no second job (`begin`), and so does the press of another button that changes the same agent's files. The files of the page are changed one agent at a time (a press for
//! another agent is `Held`, as it was), and the adapters' folder is another lane that never holds up the files.
//!
//! The model is a plain value over the `Instant`s it is given, so a table can test it with no clock; `SetUp` gives it the real one, and a test may move that one forward.

use crate::welcome::Agent;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long what a press came to is kept after it ended.
pub(in crate::settings_ui) const KEPT: Duration = Duration::from_secs(10 * 60);

/// The buttons whose answer the page keeps. Sign in, the card that opens a terminal with the agent's own install line and Update are not here: they hand the person over to a tab
/// (the sheet closes), so no job of the window is left to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Press {
    /// Set up (the card's button): the folders, the hooks, the notes of the agent.
    SetUp,
    /// Take out (the card's button).
    TakeOut,
    /// The line's `Install hooks` and `Install extension`: only the hooks, or the extension that stands in their place.
    Hooks,
    /// The line's `Move now`: the agent's adapter goes to the version that Cursio pins.
    Move,
    /// The line `Context breakdown` of omp's card: its optional extension is put in, or put right where an older Cursio's stands.
    ContextIn,
    /// The same line: the extension is taken out.
    ContextOut,
}

/// The two places a press writes into, which do not hold each other up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Lane {
    /// The agent's own files, and the notes and skills Cursio puts there: one agent at a time for the whole page.
    Files,
    /// The adapters' folder, one at a time for each agent.
    Adapters,
    /// The one file of omp's optional extension, in omp's folder: its press neither waits for the files of the card nor holds them up, and what it came to is the line's own (`context`), never the card's.
    Extension,
}

impl Press {
    fn lane(self) -> Lane {
        match self {
            Press::Move => Lane::Adapters,
            Press::SetUp | Press::TakeOut | Press::Hooks => Lane::Files,
            Press::ContextIn | Press::ContextOut => Lane::Extension,
        }
    }
}

/// Where a press is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Course {
    /// It goes on. For a move, the version it goes to.
    Going(Option<String>),
    /// It ended and it worked. For a move, the version that is in place now.
    Done(Option<String>),
    /// It ended and it did not: the lines the page shows, a title and then one line for each cause (`failed_lines`, in the words of `io_words::why`).
    Failed(Vec<String>),
}

/// The record of one button of one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Record {
    pub(in crate::settings_ui) press: Press,
    pub(in crate::settings_ui) course: Course,
    /// When it began, and for `Done` and `Failed` when it ended: what is kept is kept from here.
    at: Instant,
    /// The facts of the page were not read again since it ended, so what it says is the freshest word there is; once they are, a `Done` gives way to what they say.
    pub(in crate::settings_ui) fresh: bool,
}

/// What `begin` came to.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Begin {
    /// The press began: the caller starts the job.
    Started,
    /// The same button, or another one that changes the same files of the same agent, is at work: the press joins it and starts nothing.
    Joined,
    /// The files of another agent are being changed: the press is not heard, as before.
    Held,
}

/// Every press of the page, for each agent and lane.
#[derive(Default)]
pub(in crate::settings_ui) struct Presses {
    records: HashMap<(Agent, Lane), Record>,
    /// How many jobs the page has begun, which a test counts to know that a second press began none.
    #[cfg(test)]
    began: usize,
    /// A test moves the clock of the page forward, to see the ten minutes go.
    #[cfg(test)]
    skew: Duration,
}

impl Presses {
    /// The clock of the page.
    #[cfg(not(test))]
    pub(in crate::settings_ui) fn now(&self) -> Instant {
        Instant::now()
    }

    #[cfg(test)]
    pub(in crate::settings_ui) fn now(&self) -> Instant {
        Instant::now() + self.skew
    }

    #[cfg(test)]
    pub(in crate::settings_ui) fn age(&mut self, by: Duration) {
        self.skew += by;
    }

    #[cfg(test)]
    pub(in crate::settings_ui) fn began(&self) -> usize {
        self.began
    }

    /// A press asks to begin. `going` is the version a move goes to.
    pub(in crate::settings_ui) fn begin(&mut self, agent: Agent, press: Press, going: Option<String>, now: Instant) -> Begin {
        let lane = press.lane();
        if self.records.get(&(agent, lane)).is_some_and(|record| matches!(record.course, Course::Going(_))) {
            return Begin::Joined;
        }
        if lane == Lane::Files && self.files_going().is_some() {
            return Begin::Held;
        }
        // A new try of the agent is a new answer: what the last one said went wrong is let go, whichever button it was. The line `Context breakdown` keeps its own answer: a press of the card's buttons does not
        // let go of what the extension said went wrong, and a press of the extension's does not let go of the card's.
        if lane != Lane::Extension {
            self.records.retain(|(of, other), record| *of != agent || *other == Lane::Extension || !matches!(record.course, Course::Failed(_)));
        }
        self.records.insert((agent, lane), Record { press, course: Course::Going(going), at: now, fresh: true });
        #[cfg(test)]
        {
            self.began += 1;
        }
        Begin::Started
    }

    /// The job ended: `Course::Done` or `Course::Failed`.
    pub(in crate::settings_ui) fn end(&mut self, agent: Agent, press: Press, course: Course, now: Instant) {
        self.records.insert((agent, press.lane()), Record { press, course, at: now, fresh: true });
    }

    /// The facts of the page were read again: what a `Done` said gives way to them from now on.
    pub(in crate::settings_ui) fn facts_read(&mut self) {
        for record in self.records.values_mut() {
            if !matches!(record.course, Course::Going(_)) {
                record.fresh = false;
            }
        }
    }

    /// The page is opened: what was kept past its ten minutes is let go.
    pub(in crate::settings_ui) fn forget(&mut self, now: Instant) {
        self.records.retain(|_, record| kept(record, now));
    }

    /// Which press changes the files of some agent now, and of which.
    pub(in crate::settings_ui) fn files_going(&self) -> Option<(Agent, Press)> {
        self.records.iter().find(|((_, lane), record)| *lane == Lane::Files && matches!(record.course, Course::Going(_))).map(|((agent, _), record)| (*agent, record.press))
    }

    /// The press that changes this agent's files now, if one does.
    pub(in crate::settings_ui) fn files_going_of(&self, agent: Agent) -> Option<Press> {
        self.files_going().filter(|(going, _)| *going == agent).map(|(_, press)| press)
    }

    /// Whether the card's Set up of this agent has begun, and the facts of the page were not read again since: what they say is of the files as they were before it put its own in
    /// (`Record::fresh` is true from the press until they are read, and a press that goes on is not touched by a read).
    pub(in crate::settings_ui) fn set_up_unread(&self, agent: Agent) -> bool {
        self.records.get(&(agent, Lane::Files)).is_some_and(|record| record.press == Press::SetUp && record.fresh)
    }

    /// What the last press that failed for this agent says, while it is kept: the title and the causes.
    pub(in crate::settings_ui) fn said(&self, agent: Agent, now: Instant) -> &[String] {
        self.of(agent, now)
            .filter_map(|record| match &record.course {
                Course::Failed(lines) => Some((record.at, lines.as_slice())),
                Course::Going(_) | Course::Done(_) => None,
            })
            .max_by_key(|(at, _)| *at)
            .map_or(&[], |(_, lines)| lines)
    }

    /// Whether the last press that changes this agent's files was its Set up and it failed, while that is kept: what a row that offers Set up says after it.
    pub(in crate::settings_ui) fn set_up_failed(&self, agent: Agent, now: Instant) -> bool {
        self.records.get(&(agent, Lane::Files)).is_some_and(|record| record.press == Press::SetUp && matches!(record.course, Course::Failed(_)) && kept(record, now))
    }

    /// The press that the line under the agent's row tells of (its hooks or its adapter): one that goes on first, else the one that ended last, while it is kept.
    pub(in crate::settings_ui) fn told(&self, agent: Agent, now: Instant) -> Option<&Record> {
        self.of(agent, now)
            .filter(|record| matches!(record.press, Press::Hooks | Press::Move) && !matches!(record.course, Course::Failed(_)))
            .max_by_key(|record| (matches!(record.course, Course::Going(_)), record.at))
    }

    /// What the last press of the line `Context breakdown` of this agent is doing or came to, while it is kept: the one that goes on, else the one that ended last. It is not in `said` and `told`, which are
    /// the card's and the line under the row's: the line says its own.
    pub(in crate::settings_ui) fn context(&self, agent: Agent, now: Instant) -> Option<&Record> {
        self.records.get(&(agent, Lane::Extension)).filter(|record| kept(record, now))
    }

    fn of(&self, agent: Agent, now: Instant) -> impl Iterator<Item = &Record> {
        [Lane::Files, Lane::Adapters].into_iter().filter_map(move |lane| self.records.get(&(agent, lane))).filter(move |record| kept(record, now))
    }
}

/// Whether the page still has the record: a press that goes on always, and one that ended for ten minutes.
fn kept(record: &Record, now: Instant) -> bool {
    matches!(record.course, Course::Going(_)) || now.saturating_duration_since(record.at) < KEPT
}
