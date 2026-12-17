//! A Thread whose turn was at work when the computer went away and came back (`returns`).
//!
//! The Thread learns of the return in its own frame, once for each number that `returns` counts (a wake that three notices told, or a network that came and went ten times within
//! seconds, is one). If a turn is at work then, no question waits, and the program is up, it keeps a RECORD of who that turn is: the session, the agent, how many of the person's
//! messages had their turn, how long the turn had been at work and how many things the agent had told. The line under the last row counts the agent's silence from that moment and says
//! that the computer is back, while the agent has told nothing since (`live_line::return_stall`); the first word that the agent tells ends it.
//!
//! That is all it does. It reads nothing from the agent and sends nothing to it (no probe, no prompt), it starts no program and no session, it does not touch a row, a draft, a queued message or
//! a tool that runs, and a turn that is another turn than the one in the record (the person stopped it, it ended, another began, the agent or its session or account is another now) is
//! not the record's. A press that is offered afterwards is the person's own, and the same one that a stalled stream has (`Stop and send again`; after a Stop, `Continue`).

use std::time::Duration;

use super::*;
use crate::chat::ChatLog;
use crate::returns;

/// How old a return may be for a Thread that did not look at the time (it was not in front) to take it up: a Thread that comes to the front a quarter of an hour after has no use for a
/// notice of a return that long ago.
const STALE: Duration = Duration::from_secs(600);

/// The turn that was at work when the computer came back, as far as the Thread can tell who it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Record {
    pub session: Option<String>,
    pub who: String,
    /// How many of the person's messages had had their turn.
    pub sent: usize,
    /// How long the turn had been at work (a later turn has been at work for less).
    pub age: Duration,
    /// How many things the agent had told (`ChatLog::news`).
    pub news: u64,
}

impl Record {
    /// The record of the turn that is at work in `log`, where one is at work, no question waits for the person and the program is not over.
    pub(super) fn of(log: &ChatLog) -> Option<Record> {
        let working = log.working.as_ref()?;
        (!log.over && log.asked().is_none()).then(|| Record {
            session: log.session.clone(),
            who: log.who.clone(),
            sent: log.items.sent_users(),
            age: working.for_how_long(),
            news: log.news,
        })
    }

    /// Whether `log` is still at the turn of the record: at work, the same session of the same agent, the same count of messages that had their turn, and a turn that has been at work for as long
    /// as it was then or longer. A question that waits ends it as well: a turn that asks is not waited for.
    pub(super) fn holds_for(&self, log: &ChatLog) -> bool {
        log.working.as_ref().is_some_and(|working| working.for_how_long() >= self.age)
            && !log.over
            && log.asked().is_none()
            && log.session == self.session
            && log.who == self.who
            && log.items.sent_users() == self.sent
    }
}

/// What a Thread has heard of the returns of the computer.
#[derive(Default)]
pub(super) struct Returned {
    /// The number of the last return that this Thread has taken up (or that was there before it was made, which is none of its business).
    seen: u64,
    record: Option<Record>,
}

impl Returned {
    pub(super) fn new() -> Returned {
        Returned { seen: returns::back().map_or(0, |back| back.number), record: None }
    }

    /// Takes up the return `back` if it is one that this Thread has not taken up and is not stale: `record` is what it found at work, or none. Whether a record was made, which is where the line begins
    /// to count the agent's silence anew.
    pub(super) fn take_up(&mut self, back: Option<returns::Back>, record: impl FnOnce() -> Option<Record>) -> bool {
        let Some(back) = back.filter(|back| back.number != self.seen) else { return false };
        self.seen = back.number;
        self.record = if back.at.elapsed() < STALE { record() } else { None };
        self.record.is_some()
    }

    /// The record while `holds` says that the turn is still its one; once it is not, none, and it is dropped.
    pub(super) fn standing(&mut self, holds: impl FnOnce(&Record) -> bool) -> Option<&Record> {
        if self.record.as_ref().is_some_and(|record| !holds(record)) {
            self.record = None;
        }
        self.record.as_ref()
    }

    #[cfg(test)]
    pub(super) fn record(&self) -> Option<&Record> {
        self.record.as_ref()
    }
}

impl ChatView {
    /// What the Thread knows of a return of the computer in the turn that it is at, for the frame: how many things the agent had told when the computer came back, while that turn is the same
    /// one. The line counts the agent's silence from the return (`Live::forget_silence`) and says that the computer is back while the count of things told has not moved (`Facts::returned`).
    pub(super) fn returned_now(&mut self, cx: &App) -> Option<u64> {
        let terminal = self.terminal.clone();
        let made = self.returned.take_up(returns::back(), || terminal.read(cx).chat().and_then(Record::of));
        if made {
            self.live.forget_silence();
        }
        self.returned.standing(|record| terminal.read(cx).chat().is_some_and(|log| record.holds_for(log))).map(|record| record.news)
    }

    #[cfg(test)]
    pub(super) fn returned_record(&self) -> Option<Record> {
        self.returned.record().cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn record(news: u64) -> Record {
        Record { session: Some("s1".into()), who: "Cursor".into(), sent: 2, age: Duration::from_secs(40), news }
    }

    fn back(number: u64, ago: Duration) -> returns::Back {
        returns::Back { number, at: Instant::now().checked_sub(ago).unwrap_or_else(Instant::now), first: returns::Signal::Woke }
    }

    #[test]
    fn a_return_is_taken_up_once_whoever_looks_again() {
        let mut returned = Returned { seen: 0, record: None };
        assert!(returned.take_up(Some(back(1, Duration::ZERO)), || Some(record(5))));
        assert!(!returned.take_up(Some(back(1, Duration::ZERO)), || panic!("a return that was taken up is not read again")));
        assert_eq!(returned.standing(|_| true).map(|record| record.news), Some(5));
        assert!(returned.take_up(Some(back(2, Duration::ZERO)), || Some(record(9))), "the next return is another");
        assert_eq!(returned.standing(|_| true).map(|record| record.news), Some(9));
    }

    #[test]
    fn a_return_before_the_thread_was_made_is_none_of_its_business() {
        let mut returned = Returned { seen: 3, record: None };
        assert!(!returned.take_up(Some(back(3, Duration::ZERO)), || panic!("not read")));
        assert!(!returned.take_up(None, || panic!("not read")));
        assert_eq!(returned.standing(|_| true), None);
    }

    #[test]
    fn a_return_that_nobody_was_in_front_of_for_long_is_not_told_late() {
        let mut returned = Returned { seen: 0, record: None };
        assert!(!returned.take_up(Some(back(1, STALE + Duration::from_secs(1))), || Some(record(5))));
        assert_eq!(returned.standing(|_| true), None);
    }

    #[test]
    fn a_thread_with_no_turn_at_work_makes_no_record() {
        let mut returned = Returned { seen: 0, record: None };
        assert!(!returned.take_up(Some(back(1, Duration::ZERO)), || None));
        assert_eq!(returned.standing(|_| true), None);
    }

    #[test]
    fn a_record_that_the_turn_no_longer_holds_is_dropped_for_good() {
        let mut returned = Returned { seen: 0, record: None };
        returned.take_up(Some(back(1, Duration::ZERO)), || Some(record(5)));
        assert_eq!(returned.standing(|_| false), None);
        assert_eq!(returned.standing(|_| true), None, "a turn that went does not come back into the record when it seems to hold again");
    }
}
