//! What the panel of a side question shows, as data made of what the Thread's log was told (`chat::btw::Log`) and what the panel itself remembers (`Ui`): the questions of the
//! topic that is shown with how far each has come, the question that went and has no record yet, the one that omp did not take, and the topics before this one. The card
//! (`card`) draws it and does nothing but draw, so each state that a person can see is a test of data (`model_tests`).

use crate::chat::btw::{self, Log, Status, Topic, Turn};
use std::time::{Duration, Instant};

/// What a question says in the place of an answer when the link to the Thread's Computer broke after it went and omp, asked again for its topics once the link was mended, did not have it:
/// the question never reached omp, and asking it again is the person's to do (`Try again`).
pub(super) const LOST: &str = tr_const!("The connection broke before omp took the question.");

/// What a question says in the place of an answer when the link to the Thread's Computer was lost for good while it waited: no record and no list will come to the card, and whether omp
/// had the question is not known. Asking it again is the person's to do (`Try again`), once the Thread is back.
pub(super) const GONE: &str = tr_const!("The connection was lost before omp answered.");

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
    /// The program has no side questions at all (an omp before 18.6.3): asking it again is refused the same way, so the sentence stands with no `Try again` and the way that does
    /// help is said under it (an update of omp and a new Thread).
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

/// Where the log stood when a question went: what its record is looked for after (`record_of`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seek {
    /// How many topics the log had begun: the topic that comes of a question that begins one is among those that began after.
    born: u64,
    /// For a question that goes on from a topic: how many questions that topic had, so that a record with one more is the one that came.
    turns: usize,
    /// How many lists of topics the log had been told: a topic that a later list named, and that the log did not hear begin, was there before the question (`Topic::came_in_a_list_after`).
    listed: u64,
}

/// A question that went from the panel and has no record in the log yet: the panel shows it at once, so that it answers from the press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pending {
    pub question: String,
    /// The topic it goes on from, none for one that begins a topic.
    pub topic: Option<String>,
    seek: Seek,
    /// How many questions omp had refused when it went: a refusal after that is this one's.
    refused: u64,
    /// How many times the Thread had been told omp's list of topics when it went: a list that says by its own word that the Thread has no side questions ends the wait of this question
    /// only when it was told after that, and one that was told before says nothing of it (`settle`).
    told: u64,
    /// When it went, on the window's clock of waits: the Thread's link is asked whether it was mended since (`Ui::waited`).
    sent: Instant,
    /// The link to the Thread's Computer broke after it went (`Ui::link_broke`): what the card said then may have gone into the break, and omp may never have had it.
    broke: bool,
    /// How many times omp had listed its topics when the card asked for them again once the link was mended: a list that is told after that is omp's own word on whether it has this question.
    read: Option<u64>,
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
    /// Where the log stood when the question that `failed` holds went, while that question is one that was said to be lost: omp may have had it after all, and its record, if it comes,
    /// takes the word back (`settle`).
    pub lost: Option<Seek>,
    /// The link to the Thread's Computer broke while a question waited for its record, in the life of this panel: a record that comes after a break may be one that was on its way
    /// before it, or one that omp lists again, so a question's record is taken for its own by its words alone (`record_of`).
    pub strict: bool,
    /// The list of the topics before this one is open.
    pub earlier: bool,
}

/// How many questions of a topic the log has been told: the number after its newest.
fn count_of(topic: &Topic) -> usize {
    topic.turns.last().map_or(0, |turn| turn.n + 1)
}

/// The topic that has the record of a question that went, when the log has been told it. A question that begins a topic is the one that the first topic that began after it went
/// opens with; one that goes on from a topic is the one that topic has with a number that it did not have then. The words of a record are what says it is the question's, for a list
/// that omp gives again has topics that began after the question went and are none of it, and so has a record that was on its way while the link broke. Where the link has not broken
/// (`strict` is false) a record that is at work is taken as well, whatever its words are: what omp kept of a question is what the engine sent, but an answer that is being written
/// right after the question went is the one that is on its way. The words never say which of two questions in the same words a record is: a topic that a list named after the question went,
/// and that the log did not hear begin, was there before it (`Topic::came_in_a_list_after`: omp serves its commands in the order it reads them, and the card asks for the topics before the question
/// goes), so an old answer in the same words is not the answer to the question that went after it. Where the link broke the list is omp's own word on what it holds, and the topic that it
/// names and that was not heard begin is the one to look for (`strict`).
fn record_of(log: &Log, question: &str, topic: Option<&str>, seek: &Seek, strict: bool) -> Option<String> {
    match topic {
        None => {
            let (strict_here, listed) = (strict, seek.listed);
            let began = || log.began_after(seek.born).filter(move |other| strict_here || !other.came_in_a_list_after(listed));
            let found = began().find(|other| btw::same_question(question, other.opening())).or_else(|| if strict { None } else { began().find(|other| other.running()) });
            found.map(|other| other.id.clone())
        }
        Some(id) => {
            let newer = || log.topic(id).into_iter().flat_map(|other| other.turns.iter()).filter(|turn| turn.n >= seek.turns);
            let found = newer().find(|turn| btw::same_question(question, &turn.question)).or_else(|| if strict { None } else { newer().find(|turn| !turn.status.over()) });
            found.map(|_| id.to_string())
        }
    }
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
        self.lost = None;
        self.earlier = false;
        self.pending = Some(Pending {
            question,
            topic,
            seek: Seek { born: log.born, turns, listed: log.history.as_ref().map_or(0, |told| told.seq) },
            refused: log.refused.as_ref().map_or(0, |refused| refused.seq),
            told: log.history.as_ref().map_or(0, |told| told.seq),
            sent: crate::widgets::now(),
            broke: false,
            read: None,
        });
    }

    /// The log was told something: the question that went has its record, omp did not take it, or omp has told that it does not have it.
    pub(super) fn settle(&mut self, log: &Log) {
        // A question that was said to be lost and that omp had after all (its record came late) is answered: the word that it was lost goes.
        if let (Some(seek), Some(failed)) = (&self.lost, &self.failed) {
            if let Some(id) = record_of(log, &failed.question, failed.topic.as_deref(), seek, true) {
                self.shown = Some(id);
                self.failed = None;
                self.lost = None;
            }
        }
        let Some(pending) = self.pending.clone() else { return };
        // A refusal names the topic that the refused question went on from (omp's `recordId`, none for one that began a topic): the refusal of a question that went on from another topic, or began
        // one, is another question's (a second window's), and so is one that came before this one went. A refusal that lasts is every question's: the program has no side questions at all.
        if let Some(refused) = log.refused.as_ref().filter(|refused| refused.seq > pending.refused && (refused.lasting || refused.topic == pending.topic)) {
            self.failed = Some(Failed { question: pending.question, topic: pending.topic, why: refused.why.clone(), lasting: refused.lasting });
            self.pending = None;
            return;
        }
        if let Some(id) = record_of(log, &pending.question, pending.topic.as_deref(), &pending.seek, self.strict) {
            if pending.topic.is_none() {
                self.shown = Some(id);
            }
            self.pending = None;
            return;
        }
        // The Thread has no side questions at all, and its list says so by a word of its own, never by its sentence (which is worded in the language of the program that told it): the refusal of
        // this question went into a break, and the list stands in for it, as one that lasts. A list that was told before the question went says nothing of it.
        if let Some(told) = log.history.as_ref().filter(|told| told.seq > pending.told && told.lasting) {
            self.failed = Some(Failed { question: pending.question, topic: pending.topic, why: told.why.clone().unwrap_or_default(), lasting: true });
            self.pending = None;
            return;
        }
        // omp's own word: the link broke after the question went, the card asked for omp's topics once it was mended, and the list that came after that has no record with these words.
        // omp serves its commands in the order it reads them, so a question that it had read before the list is in the list. Nothing but that list says the question is lost: how long
        // an answer takes is no word on whether the question went.
        let listed = pending.read.is_some_and(|read| log.history.as_ref().is_some_and(|told| told.seq > read && told.why.is_none()));
        if listed {
            self.lost = Some(pending.seek);
            self.failed = Some(Failed { question: pending.question, topic: pending.topic, why: tr!(LOST).to_string(), lasting: false });
            self.pending = None;
        }
    }

    /// The link to the Thread's Computer is broken (down, or being picked up again) while a question waits for its record: what the card said went into the break, and omp may never
    /// have had it. Nothing is lost for that alone: an answer that is slow is not one that is gone.
    pub(super) fn link_broke(&mut self) {
        if let Some(pending) = &mut self.pending {
            pending.broke = true;
            self.strict = true;
        }
    }

    /// The link to the Thread's Computer is lost for good (`Terminal::lost`) while a question waits for its record: nothing will come to the card for it, so the wait ends, as a failure that is
    /// not asked again for the person. Whether omp had the question is not known: its record, if the Thread comes back and omp lists it, takes the word back (`settle`). Whether the wait ended.
    pub(super) fn link_gone(&mut self) -> bool {
        let Some(pending) = self.pending.take() else { return false };
        self.strict = true;
        self.lost = Some(pending.seek);
        self.failed = Some(Failed { question: pending.question, topic: pending.topic, why: tr!(GONE).to_string(), lasting: false });
        true
    }

    /// How long the question that waits for its record has waited, on the window's clock of waits: what the Thread's link is asked whether it was mended within (`Terminal::mended_within`).
    pub(super) fn waited(&self) -> Option<Duration> {
        self.pending.as_ref().map(|pending| crate::widgets::now().saturating_duration_since(pending.sent))
    }

    /// The card asked omp for its topics again, because the Thread was told again. `mended` says the link was mended since the question went, which `link_broke` may have missed
    /// (a break and its mending told in one breath): the question is then not known to have reached omp, and the list that omp gives from now on says whether it has it. Without a break
    /// the Thread is told again for another reason (a second window asked for it) and no list proves anything of a question that is only slow.
    pub(super) fn relisted(&mut self, log: &Log, mended: bool) {
        let Some(pending) = &mut self.pending else { return };
        if mended {
            pending.broke = true;
            self.strict = true;
        }
        if pending.broke {
            pending.read = Some(log.history.as_ref().map_or(0, |told| told.seq));
        }
    }

    /// The question that was said to be lost and has not been asked again, with what was said of it: a question that takes its place names it (`BtwCard::heard`), so that it does not go unseen.
    pub(super) fn lost_question(&self) -> Option<(String, String)> {
        self.lost.as_ref().and(self.failed.as_ref()).map(|failed| (failed.question.clone(), failed.why.clone()))
    }

    /// What `Try again` asks once more: the question that failed, or the newest question of the topic that is shown when omp's record of it says it failed. A press that comes late, from a frame
    /// that was drawn before the question was answered, asks nothing: a question that has its answer is never asked again for the person.
    pub(super) fn to_ask_again(&self, log: &Log) -> Option<(String, Option<String>)> {
        if let Some(failed) = &self.failed {
            return Some((failed.question.clone(), failed.topic.clone()));
        }
        let topic = log.topic(self.shown.as_deref()?)?;
        let newest = topic.latest().filter(|turn| turn.status == Status::Error)?;
        Some((newest.question.clone(), Some(topic.id.clone())))
    }

    /// The topic with this id is shown, and the list of earlier ones is put away.
    pub(super) fn show(&mut self, id: &str) {
        self.shown = Some(id.to_string());
        self.pending = None;
        self.failed = None;
        self.lost = None;
        self.earlier = false;
    }

    /// A new question is to be written: nothing is shown. What was seen of the link stays seen.
    pub(super) fn start_over(&mut self) {
        *self = Ui { strict: self.strict, ..Ui::default() };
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
