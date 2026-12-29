//! The side questions of omp (`/btw`) as a window is told of them. omp's RPC has its own: `btw` asks one of the session as it stands (the model, the prompt, the
//! history and the half-written reply; no tool runs and nothing is added to the session), the answer streams as `btw_delta` frames, and every change of the topic
//! is a whole record in a `btw_record` frame (`acp::omp_rpc`). A TOPIC is the opening question and the questions that went on from it; omp keeps the topics of
//! a session beside it, and `get_btw_history` lists them.
//!
//! This is what the engine tells the window (`Event::BtwTurn`, `BtwDelta`, `BtwHistory`, `BtwRefused`), what the Thread's log keeps of it (`Log`, as data, so that
//! every rule here is a test) and the bounds that keep each event under what a window takes (`osc::REPORT_LIMIT`, 64 KiB). A topic is told one question at a time,
//! each with its number, so that a long topic is never one event too long, and a window that comes late is told what it asks for, because none of it is kept to be told
//! again: omp is the keeper.

use serde::{Deserialize, Serialize};

/// The longest question that is told or sent, in bytes.
pub const MOST_QUESTION: usize = 4_000;
/// The longest answer that is told in one event, in bytes. An answer that is longer is cut at the end of a letter with a sign that it was.
pub const MOST_ANSWER: usize = 12_000;
/// The longest sentence of why a question failed, in letters.
pub const MOST_WHY: usize = 300;
/// How many topics the log keeps; when there are more the oldest that is not at work goes.
pub const MOST_TOPICS: usize = 30;
/// How many questions of one topic the log keeps, and how many of a record are told at once (the newest).
pub const MOST_TURNS: usize = 12;
/// The id of a topic is omp's: letters, digits, `_` and `-`, at most 128, and the first a letter or a digit (the pattern of omp's own record file).
pub const MOST_ID: usize = 128;

/// How far a question has come: omp's `status` of a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The answer is being written.
    #[default]
    Running,
    Complete,
    /// It was stopped before it ended; what was written stays.
    Cancelled,
    /// The model or the connection failed; the turn says why.
    Error,
    /// The session ended while it was at work (omp says so when it reads a record that was left running).
    Interrupted,
}

impl Status {
    /// The status that omp's word names; none for a word that is not one of the five.
    pub fn named(word: &str) -> Option<Status> {
        Some(match word {
            "running" => Status::Running,
            "complete" => Status::Complete,
            "cancelled" => Status::Cancelled,
            "error" => Status::Error,
            "interrupted" => Status::Interrupted,
            _ => return None,
        })
    }

    /// Whether the answer is no longer being written.
    pub fn over(self) -> bool {
        self != Status::Running
    }
}

/// One question of a topic and what was answered to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Which question of its topic it is: 0 is the opening one.
    pub n: usize,
    pub question: String,
    pub answer: String,
    pub status: Status,
    /// Why it failed, in omp's words, when it did.
    pub why: Option<String>,
}

/// A topic: the questions asked about one thing, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Topic {
    /// omp's id of it: what a question that goes on from it is sent with.
    pub id: String,
    pub turns: Vec<Turn>,
    /// When it began, in milliseconds since 1970, where omp said.
    pub at: u64,
    /// How many topics the log had begun before this one (`Log::born`): what a window that asked a new question reads to find the topic that came of it.
    pub born: u64,
    /// Whether the log first heard of it while its question was at work. omp writes the record of a question as it takes it, so a window that has been there since a question went hears
    /// the topic of that question begin; a topic that is first heard over, in a list, was there before.
    pub began_live: bool,
    /// The number (`Told::seq`) of the first list of topics that named it; none while no list has.
    pub first_listed: Option<u64>,
}

impl Topic {
    /// What the topic was opened with.
    pub fn opening(&self) -> &str {
        self.turns.first().map_or("", |turn| turn.question.as_str())
    }

    /// Whether a list told after `told` lists had been told named it, and the log did not hear it begin: the topic was there before a question that went when `told` lists had been told,
    /// whatever its words are (a topic heard begin is never one of these, and nor is one that no list has named).
    pub fn came_in_a_list_after(&self, told: u64) -> bool {
        !self.began_live && self.first_listed.is_some_and(|first| first > told)
    }

    /// The newest question.
    pub fn latest(&self) -> Option<&Turn> {
        self.turns.last()
    }

    /// Whether an answer of it is being written.
    pub fn running(&self) -> bool {
        self.latest().is_some_and(|turn| !turn.status.over())
    }

    /// The question with this number takes its place among the others: an answer told again is the same answer, and a number that was not told before comes where it
    /// belongs. The oldest go when there are more than `MOST_TURNS`.
    fn put(&mut self, turn: Turn) {
        match self.turns.binary_search_by_key(&turn.n, |had| had.n) {
            // The response to btw can repeat its initial checkpoint after streaming began.
            // A stale running snapshot must neither rewind text nor reopen a finished turn.
            Ok(at) => {
                let old = &mut self.turns[at];
                if turn.status.over() {
                    *old = turn;
                } else if !old.status.over() {
                    if turn.answer.starts_with(&old.answer) {
                        old.answer = turn.answer;
                    }
                    if old.question.is_empty() {
                        old.question = turn.question;
                    }
                }
            }
            Err(at) => self.turns.insert(at, turn),
        }
        if self.turns.len() > MOST_TURNS {
            self.turns.remove(0);
        }
    }
}

/// The topics that omp keeps, as it last listed them (`Event::BtwHistory`): the ids, the newest first, and why it could not list them when it could not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// How many times it was told: a panel that shows the list reads it again when this moves.
    pub seq: u64,
    pub order: Vec<String>,
    pub why: Option<String>,
    /// The Thread has no side questions at all, and no question put to it is taken: the program said so by a word of its own, which is what a panel goes by (`why` is only a sentence to show).
    pub lasting: bool,
}

/// A question that omp did not take (`Event::BtwRefused`): an omp before 18.6.3 has no `btw`, a topic may be gone, and the model may be unreachable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// How many times a question was refused: a panel that waits for an answer reads it to know that none is coming.
    pub seq: u64,
    /// The topic it was asked on, where it went on from one.
    pub topic: Option<String>,
    pub why: String,
    /// Asking the same program again cannot change it: it has no side questions at all (`Event::BtwRefused::lasting`). Only a program that begins anew can.
    pub lasting: bool,
}

/// What a Thread's log keeps of the side questions of omp.
#[derive(Clone, Debug, Default)]
pub struct Log {
    /// The topics it has been told, in the order they began.
    pub topics: Vec<Topic>,
    /// The list that omp gave the last time it was asked; none before.
    pub history: Option<Told>,
    /// The last question that was refused; none before.
    pub refused: Option<Refused>,
    /// How many topics have begun in this log.
    pub born: u64,
    /// How many times the log was told something (a question, words of an answer, a list or a refusal): a card that is drawn from it reads this to know that it changed.
    pub changes: u64,
    /// How many times the session was told to the window again (`Event::Reset`): a card that is drawn from the log reads this to know that it may have missed what omp did meanwhile.
    pub again: u64,
}

impl Log {
    /// Only a live, definitive refusal rules out a new question. A history
    /// command can fail separately and a temporary model failure is retryable.
    pub fn unavailable(&self) -> Option<&str> {
        self.refused.as_ref().filter(|failure| failure.lasting).map(|failure| failure.why.as_str())
            .or_else(|| self.history.as_ref().filter(|list| list.lasting).and_then(|list| list.why.as_deref()))
    }

    /// The log as a telling again of the session leaves it (`Event::Reset`). What the window holds stays, for a card that is open has it and nothing tells it again; but the link may
    /// have been down while omp went on (an answer ended, a question was taken), so the topics here may be older than omp's. `again` moves, and a card that sees it asks omp for the
    /// topics once more: omp lists a running record with its partial answer so that a host that reconnects can rebuild its view.
    pub fn told_again(&mut self) -> Log {
        let mut kept = std::mem::take(self);
        // A replacement process may have a different command set. Keep the
        // sequence numbers for pending questions but probe the new link again.
        if let Some(previous) = &mut kept.refused {
            previous.lasting = false;
        }
        if let Some(previous) = &mut kept.history {
            previous.lasting = false;
        }
        kept.again += 1;
        kept.changes += 1;
        kept
    }

    /// One question of a topic, told by omp's record: the topic is made when it is new, and the question takes its place in it (`Topic::put`).
    pub fn turn(&mut self, id: &str, turn: Turn, at: Option<u64>) {
        let place = match self.topics.iter().position(|topic| topic.id == id) {
            Some(place) => place,
            None => {
                self.born += 1;
                let began_live = !turn.status.over();
                self.topics.push(Topic { id: id.to_string(), turns: Vec::new(), at: 0, born: self.born, began_live, first_listed: None });
                self.topics.len() - 1
            }
        };
        let topic = &mut self.topics[place];
        if let Some(at) = at.filter(|_| turn.n == 0) {
            topic.at = at;
        }
        topic.put(turn);
        self.changes += 1;
        self.forget_the_oldest();
    }

    /// Words of the answer that is being written: they go to the end of the topic's newest answer, as far as the bound lets. A topic that was not told yet is made with an
    /// answer that is being written, whose question comes with the record (a window that came while it was at work hears the words first); words for a question that is
    /// over are late, and let go of.
    pub fn delta(&mut self, id: &str, text: &str) {
        if !self.topics.iter().any(|topic| topic.id == id) {
            self.turn(id, Turn::default(), None);
        }
        let Some(topic) = self.topics.iter_mut().find(|topic| topic.id == id) else { return };
        let Some(turn) = topic.turns.last_mut().filter(|turn| !turn.status.over()) else { return };
        let room = MOST_ANSWER.saturating_sub(turn.answer.len());
        let words = crate::graphemes::head_bytes(text, room);
        if !words.is_empty() {
            turn.answer.push_str(words);
            self.changes += 1;
        }
    }

    /// The list that omp gave. Each topic of it that the log has remembers the first list that named it (`Topic::came_in_a_list_after`); the topics are told before the list that names them.
    pub fn listed(&mut self, order: Vec<String>, why: Option<String>, lasting: bool) {
        let seq = self.history.as_ref().map_or(0, |told| told.seq) + 1;
        for id in &order {
            if let Some(topic) = self.topics.iter_mut().find(|topic| topic.id == *id) {
                topic.first_listed.get_or_insert(seq);
            }
        }
        self.history = Some(Told { seq, order, why, lasting });
        self.changes += 1;
    }

    /// A question that omp did not take, and that may be asked again (what the tests of the panel tell; the window is told it by `Event::BtwRefused`, which says whether it lasts).
    #[cfg(any(test, test_support))]
    pub fn refuse(&mut self, topic: Option<String>, why: String) {
        self.refuse_with(topic, why, false);
    }

    /// A question that omp did not take; `lasting` where the program has no side questions at all, so that no question put to it again is taken either.
    pub fn refuse_with(&mut self, topic: Option<String>, why: String, lasting: bool) {
        let seq = self.refused.as_ref().map_or(0, |refused| refused.seq) + 1;
        self.refused = Some(Refused { seq, topic, why, lasting });
        self.changes += 1;
    }

    /// The topic with this id, when the log has been told it.
    pub fn topic(&self, id: &str) -> Option<&Topic> {
        self.topics.iter().find(|topic| topic.id == id)
    }

    /// The topics that began after `born` topics had, in the order they began: what a panel that asked a new question looks through to find the one that came of it (`same_question`).
    pub fn began_after(&self, born: u64) -> impl Iterator<Item = &Topic> {
        self.topics.iter().filter(move |topic| topic.born > born)
    }

    /// The oldest topic that is not at work goes when the log holds more than `MOST_TOPICS`.
    fn forget_the_oldest(&mut self) {
        while self.topics.len() > MOST_TOPICS {
            let Some(place) = self.topics.iter().position(|topic| !topic.running()) else { return };
            self.topics.remove(place);
        }
    }
}

/// Whether `id` is a topic's id as omp makes them: what a question that goes on from a topic may be sent with. Anything else is not sent, and never put in a command.
pub fn is_id(id: &str) -> bool {
    let mut letters = id.chars();
    letters.next().is_some_and(|first| first.is_ascii_alphanumeric()) && id.len() <= MOST_ID && letters.all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-'))
}

/// Text that omp wrote as it is kept and told: the lines stay, what turns a line round (`wire::is_turning`) and every control sign but the tab go (a line break is the
/// text's own), cut at `most` bytes at the end of a whole letter. A cut leaves a sign that it was.
pub fn clean(text: &str, most: usize) -> String {
    let kept: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter(|letter| !crate::wire::is_turning(*letter))
        .map(|letter| if letter.is_control() && !matches!(letter, '\n' | '\t') { ' ' } else { letter })
        .collect();
    if kept.len() <= most {
        return kept;
    }
    let mut cut = crate::graphemes::head_bytes(&kept, most.saturating_sub('\u{2026}'.len_utf8())).to_string();
    cut.push('\u{2026}');
    cut
}

/// Whether `kept`, a question as a record of omp has it, is the question that was typed as `typed`: the same words in the same order, however the lines and the spaces between them lie.
/// What omp keeps of a question is what the engine sent it (`clean`, trimmed), so the typed words are cleaned the same way first. A panel takes a record for the answer to the
/// question it asked by this, because a list that omp gives again, or a record that was on its way while the link broke, is also a record that began after the question went.
/// The words never tell two questions in the same words apart: what does is when each began (`Log::began_after`, `Topic::came_in_a_list_after`) and, for a question that goes on from a topic, its number.
pub fn same_question(typed: &str, kept: &str) -> bool {
    clean(typed.trim(), MOST_QUESTION).split_whitespace().eq(kept.split_whitespace())
}

/// The words of a failure as they are shown: one line, cut (`wire::tidy`).
pub fn why_of(text: &str) -> Option<String> {
    crate::wire::tidy(text, MOST_WHY)
}

#[cfg(test)]
mod twins_tests;

#[cfg(test)]
mod checkpoint_tests {
    use super::*;

    #[test]
    fn replay_during_stream_and_after_completion() {
        let mut log = Log::default();
        let checkpoint = Turn { question: "q".into(), ..Turn::default() };
        log.turn("r", checkpoint.clone(), None);
        log.turn("r", Turn { answer: "part".into(), ..checkpoint.clone() }, None);
        log.turn("r", checkpoint.clone(), None);
        assert_eq!(log.topic("r").unwrap().latest().unwrap().answer, "part");
        log.turn("r", Turn { answer: "full".into(), status: Status::Complete, ..checkpoint.clone() }, None);
        log.turn("r", checkpoint, None);
        let topic = log.topic("r").unwrap();
        assert!(!topic.running());
        assert_eq!(topic.latest().unwrap().answer, "full");
        log.turn("r", Turn { n: 1, question: "next".into(), ..Turn::default() }, None);
        assert!(log.topic("r").unwrap().running());
    }

    #[test]
    fn absence_is_scoped_to_the_live_link() {
        let mut log = Log::default();
        log.refuse_with(None, "busy".into(), false);
        assert!(log.unavailable().is_none());
        log.refuse_with(None, "unsupported".into(), true);
        assert!(log.unavailable().is_some());
        let next = log.told_again();
        assert!(next.unavailable().is_none());
    }
}
