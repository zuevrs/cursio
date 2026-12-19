//! What the panel of a side question shows, as data made of what the Thread's log was told (`chat::btw::Log`) and what the panel itself remembers (`Ui`): the questions of the
//! topic that is shown with how far each has come, the question that went and has no record yet, the one that omp did not take, and the topics before this one. The card
//! (`card`) draws it and does nothing but draw, so each state that a person can see is a test of data (`model_tests`).

use crate::chat::btw::{Log, Status, Topic, Turn};

/// How far a question has come, as the panel says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// Sent, and no word of the answer yet.
    Waiting,
    /// The answer is being written.
    Writing,
    Done,
    /// Stopped before the end; the words that were written stay.
    Stopped,
    /// The model or the connection failed; omp's own words, one line, where it gave any.
    Failed(Option<String>),
    /// omp did not take the question; the sentence says why, in words of the window's own.
    Refused(String),
    /// The program has no side questions at all (an omp before 18.13.0): asking it again is refused the same way, so the sentence stands with no `Try again` and the way that does
    /// help is said under it (a new Thread, which begins the omp that is installed now).
    Unavailable(String),
    /// The session ended while it was at work.
    Interrupted,
}

impl State {
    /// Whether the answer is still to come.
    pub(super) fn busy(&self) -> bool {
        matches!(self, State::Waiting | State::Writing)
    }

    /// A word for the state, for the tests of the window that read what the card shows.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn word(&self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Writing => "writing",
            State::Done => "done",
            State::Stopped => "stopped",
            State::Failed(_) => "failed",
            State::Refused(_) => "refused",
            State::Unavailable(_) => "unavailable",
            State::Interrupted => "interrupted",
        }
    }
}

/// One question and its answer, as the panel draws them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub question: String,
    pub answer: String,
    pub state: State,
}

/// The state of a question that omp's record says: an answer that is being written and has no word yet is still waited for.
fn state_of(turn: &Turn) -> State {
    match turn.status {
        Status::Running if turn.answer.trim().is_empty() => State::Waiting,
        Status::Running => State::Writing,
        Status::Complete => State::Done,
        Status::Cancelled => State::Stopped,
        Status::Error => State::Failed(turn.why.clone()),
        Status::Interrupted => State::Interrupted,
    }
}

fn shown_of(turn: &Turn) -> Shown {
    Shown { question: turn.question.clone(), answer: turn.answer.clone(), state: state_of(turn) }
}

/// A question that went from the panel and has no record in the log yet: the panel shows it at once, so that it answers from the press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pending {
    pub question: String,
    /// The topic it goes on from, none for one that begins a topic.
    pub topic: Option<String>,
    /// How many topics the log had begun when it went: the topic that comes of it is the first that began after.
    born: u64,
    /// For a question that goes on from a topic: how many questions that topic had, so that a record with one more is the one that came.
    turns: usize,
    /// How many questions omp had refused when it went: a refusal after that is this one's.
    refused: u64,
}

/// A question that omp did not take, with why: shown in the place of the answer, and asked again by `Try again`, except where the program has no side questions at all
/// (`lasting`): the same question asked of it again is refused the same way, so no `Try again` is offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Failed {
    pub question: String,
    pub topic: Option<String>,
    pub why: String,
    pub lasting: bool,
}

/// What the panel remembers between two frames besides what the log was told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Ui {
    /// The topic that is shown; none while the panel is at its start or a new question is being written.
    pub shown: Option<String>,
    pub pending: Option<Pending>,
    pub failed: Option<Failed>,
    /// The list of the topics before this one is open.
    pub earlier: bool,
}

/// How many questions of a topic the log has been told: the number after its newest.
fn count_of(topic: &Topic) -> usize {
    topic.turns.last().map_or(0, |turn| turn.n + 1)
}

impl Ui {
    /// A question goes from the panel. One that goes on from the topic that is shown keeps it on screen with the new question under it; one that begins a topic takes
    /// the place of what was shown.
    pub(super) fn asked(&mut self, log: &Log, question: String, topic: Option<String>) {
        let turns = topic.as_deref().and_then(|id| log.topic(id)).map_or(0, count_of);
        if topic.is_none() {
            self.shown = None;
        }
        self.failed = None;
        self.earlier = false;
        self.pending = Some(Pending { question, topic, born: log.born, turns, refused: log.refused.as_ref().map_or(0, |refused| refused.seq) });
    }

    /// The log was told something: the question that went has its record, or omp did not take it.
    pub(super) fn settle(&mut self, log: &Log) {
        let Some(pending) = &self.pending else { return };
        if let Some(refused) = log.refused.as_ref().filter(|refused| refused.seq > pending.refused) {
            self.failed = Some(Failed { question: pending.question.clone(), topic: pending.topic.clone(), why: refused.why.clone(), lasting: refused.lasting });
            self.pending = None;
            return;
        }
        match &pending.topic {
            None => {
                if let Some(topic) = log.after(pending.born) {
                    self.shown = Some(topic.id.clone());
                    self.pending = None;
                }
            }
            Some(id) => {
                if log.topic(id).is_some_and(|topic| count_of(topic) > pending.turns) {
                    self.pending = None;
                }
            }
        }
    }

    /// The topic with this id is shown, and the list of earlier ones is put away.
    pub(super) fn show(&mut self, id: &str) {
        self.shown = Some(id.to_string());
        self.pending = None;
        self.failed = None;
        self.earlier = false;
    }

    /// A new question is to be written: nothing is shown.
    pub(super) fn start_over(&mut self) {
        *self = Ui::default();
    }

    /// The topic that a question written now goes on from: the one that is shown, when it is one the log has.
    pub(super) fn goes_on_from(&self, log: &Log) -> Option<String> {
        self.shown.clone().filter(|id| log.topic(id).is_some())
    }

    /// The topic whose answer a Stop is for: the one shown, or the one that a question that has no record yet goes on from.
    pub(super) fn stop_topic(&self) -> Option<String> {
        self.shown.clone().or_else(|| self.pending.as_ref().and_then(|pending| pending.topic.clone()))
    }
}

/// One of the topics before the one that is shown, as a row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub id: String,
    /// What the topic was opened with.
    pub question: String,
    pub state: State,
}

/// What the panel draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Body {
    /// The questions of the topic that is shown, oldest first, then the one that went and has no record, then the one that omp did not take.
    pub turns: Vec<Shown>,
    /// An answer is to come: the field's button is the Stop.
    pub busy: bool,
    /// The newest question is over and went well: another may be asked of the same topic, and the answer may be copied.
    pub settled: bool,
    /// The topic before this one, newest first (all of them while none is shown).
    pub earlier: Vec<Row>,
    /// Why omp could not list the topics it keeps, when it could not.
    pub why_no_list: Option<String>,
    /// The failure of the question that omp did not take can be asked again: not where the program has no side questions at all, for it would refuse the same question again.
    pub can_retry: bool,
}

/// What the panel draws for the log and what the panel remembers.
pub(super) fn body(log: &Log, ui: &Ui) -> Body {
    let topic = ui.shown.as_deref().and_then(|id| log.topic(id));
    let mut turns: Vec<Shown> = topic.map(|topic| topic.turns.iter().map(shown_of).collect()).unwrap_or_default();
    if let Some(pending) = &ui.pending {
        turns.push(Shown { question: pending.question.clone(), answer: String::new(), state: State::Waiting });
    }
    let can_retry = ui.failed.as_ref().is_some_and(|failed| !failed.lasting);
    if let Some(failed) = &ui.failed {
        let state = if failed.lasting { State::Unavailable(failed.why.clone()) } else { State::Refused(failed.why.clone()) };
        turns.push(Shown { question: failed.question.clone(), answer: String::new(), state });
    }
    let busy = turns.last().is_some_and(|last| last.state.busy());
    let settled = turns.last().is_some_and(|last| matches!(last.state, State::Done | State::Stopped));
    let mut earlier: Vec<&Topic> = log.topics.iter().filter(|other| ui.shown.as_deref() != Some(other.id.as_str()) && !other.turns.is_empty()).collect();
    earlier.sort_by_key(|topic| std::cmp::Reverse((topic.at, topic.born)));
    let earlier = earlier
        .into_iter()
        .map(|topic| Row { id: topic.id.clone(), question: topic.opening().to_string(), state: topic.latest().map_or(State::Done, state_of) })
        .collect();
    let why_no_list = log.history.as_ref().and_then(|told| told.why.clone());
    Body { turns, busy, settled, earlier, why_no_list, can_retry }
}
