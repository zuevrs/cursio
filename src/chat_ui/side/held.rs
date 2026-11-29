//! The questions that wait for the answer that is on its way in the panel of omp's side question (b4311). omp serves a side question in the line of its commands, and the panel shows one topic
//! at a time: a second `/btw` typed while an answer is being written would begin a second conversation under the first. It waits instead. The card says so in one quiet line, and the question
//! is asked, as a topic of its own, when the answer that is on its way is over. Pure: the card says whether an answer is on its way, and what comes out is what it asks next.

use std::collections::VecDeque;

/// What the card says under its list while a question waits: one quiet sentence, in the voice of its other lines.
pub(in crate::chat_ui) const STILL_ANSWERING: &str = tr_const!("The first question is still being answered");

/// What a question that arrives does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Arrival {
    /// It is asked now: no answer is on its way and no question waits before it.
    Go,
    /// It is held until the answer that is on its way is over.
    Wait,
}

/// The questions that wait, in the order they came.
#[derive(Debug, Default)]
pub(in crate::chat_ui) struct Held {
    waiting: VecDeque<String>,
}

impl Held {
    /// A question arrives, with `busy` saying whether an answer is on its way. It waits where one is, and behind the questions that wait already (they were asked first); where none is it goes now.
    pub(in crate::chat_ui) fn arrives(&mut self, question: &str, busy: bool) -> Arrival {
        if busy || !self.waiting.is_empty() {
            self.waiting.push_back(question.to_string());
            Arrival::Wait
        } else {
            Arrival::Go
        }
    }

    /// The log was told something, and `busy` says whether an answer is still on its way: the question that has waited longest is what to ask now, once none is. One at a time: the
    /// caller asks it, and the answer to it is on its way, which holds the next.
    pub(in crate::chat_ui) fn released(&mut self, busy: bool) -> Option<String> {
        if busy { None } else { self.waiting.pop_front() }
    }

    /// Whether a question waits: what `held_tests` read. The card needs no such question, it takes it from `arrives` and `released`.
    #[cfg(test)]
    pub(in crate::chat_ui) fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }
}
