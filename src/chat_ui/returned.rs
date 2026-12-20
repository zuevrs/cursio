//! A Thread whose turn was at work when the computer went away and came back (`returns`).
//!
//! The Thread learns of the return in its own frame, once for each number that `returns` counts (a wake that three notices told, or a network that came and went ten times within
//! seconds, is one). The returns that it hears are the Mac's wake and the coming back of the link of its own Computer, and not another Computer's: an agent whose link never went was not
//! away. If a turn is at work then, no question waits, and the program is up, it keeps a RECORD of who that turn is: the session, the agent, how many of the person's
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

/// What a Thread has heard of the returns of its computer.
#[derive(Default)]
pub(super) struct Returned {
    /// The number of the last return that this Thread has taken up (or that was there before it was made, whichever Computer it was for, which is none of its business).
    seen: u64,
    record: Option<Record>,
}

impl Returned {
    /// A Thread that is made now: every return that has begun is before it, and the Computer that it is on is not known yet (the window says it after, `draft_machine`), so the count is of them all.
    pub(super) fn new() -> Returned {
        Returned { seen: returns::back().map_or(0, |back| back.number), record: None }
    }

    /// Takes up the return `back` if it is newer than the last one that this Thread has taken up and is not stale: `record` is what it found at work, or none. A return that is no newer is an old
    /// word, however late it is heard. A turn that began after the return is not the one that it found, however soon after: the return is dated when its link said it (`session::tell`), before
    /// the window heard of it, so a turn that began in between is a new turn. That is also what a Thread that was not looked at when the return came (it was not in front) finds when the person
    /// comes to it: the return is taken up all the same, so that it is not looked at again, and it makes no record. Whether a record was made, which is where the line begins to count the agent's
    /// silence anew.
    pub(super) fn take_up(&mut self, back: Option<returns::Back>, record: impl FnOnce() -> Option<Record>) -> bool {
        let Some(back) = back.filter(|back| back.number > self.seen) else { return false };
        self.seen = back.number;
        let since = back.at.elapsed();
        self.record = if since < STALE { record().filter(|record| record.age >= since) } else { None };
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
        // The returns that a Thread hears are the Mac's wake and the coming back of the link of its own Computer, the one it is on from the first frame (`draft_machine`).
        let whose = self.draft_machine(cx);
        let made = self.returned.take_up(returns::back_for(&whose), || terminal.read(cx).chat().and_then(Record::of));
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

    #[test]
    fn a_return_that_is_older_than_the_one_taken_up_is_not_taken_up_when_it_is_heard_late() {
        let mut returned = Returned { seen: 0, record: None };
        assert!(returned.take_up(Some(back(2, Duration::ZERO)), || Some(record(9))));
        assert!(!returned.take_up(Some(back(1, Duration::ZERO)), || panic!("an older return is not read")), "the word of an older return, heard after a newer one");
        assert_eq!(returned.standing(|_| true).map(|record| record.news), Some(9), "and what the Thread knows of the newer one stands");
    }

    #[test]
    fn a_turn_that_began_after_the_return_is_not_the_one_that_it_found_and_the_return_is_not_looked_at_again() {
        // The Thread was not in front when the computer came back; the person comes to it a minute after, at a turn that began five seconds ago.
        let mut returned = Returned { seen: 0, record: None };
        let new_turn = Record { age: Duration::from_secs(5), ..record(5) };
        assert!(!returned.take_up(Some(back(1, Duration::from_secs(60))), || Some(new_turn)));
        assert_eq!(returned.standing(|_| true), None);
        assert!(!returned.take_up(Some(back(1, Duration::from_secs(61))), || panic!("a return that was looked at is not read again")));
    }

    #[test]
    fn a_turn_that_was_at_work_when_the_return_came_is_the_one_that_it_found_however_late_the_thread_looks() {
        let mut returned = Returned { seen: 0, record: None };
        let at_work = Record { age: Duration::from_secs(400), ..record(5) };
        assert!(returned.take_up(Some(back(1, Duration::from_secs(300))), || Some(at_work)), "it had been at work for a hundred seconds when the computer came back");
        assert_eq!(returned.standing(|_| true).map(|record| record.news), Some(5));
    }

    // Mended to the new fact: this pin used to let a turn that began up to two seconds after the return be the one that it found. The return is dated at the word of the session now, and not when the
    // window got to it, so a turn that began after that, however soon, is a new turn and the return is none of its business.
    #[test]
    fn a_turn_that_began_after_the_return_is_not_the_one_that_it_found_however_soon_after() {
        let mut returned = Returned { seen: 0, record: None };
        let before = Record { age: Duration::from_secs(11), ..record(5) };
        assert!(returned.take_up(Some(back(1, Duration::from_secs(10))), || Some(before)), "a turn that began a second before the return is the one that it found");
        let after = Record { age: Duration::from_secs(9), ..record(6) };
        assert!(!returned.take_up(Some(back(2, Duration::from_secs(10))), || Some(after)), "one that began a second after it is not");
        assert_eq!(returned.standing(|_| true), None, "and it has no record of the return");
    }

    #[test]
    fn of_two_computers_one_comes_back_and_only_the_thread_on_it_takes_it_up() {
        returns::start_over();
        let (mut on_devbox, mut on_minibox) = (Returned::new(), Returned::new());
        returns::link("devbox", false);
        assert!(returns::link("devbox", true));
        assert!(on_devbox.take_up(returns::back_for("devbox"), || Some(record(5))), "the Thread on the Computer whose link came back");
        assert!(!on_minibox.take_up(returns::back_for("minibox"), || panic!("the agent of the other Computer was not away")), "and not the one on the Computer whose link never went");
        assert_eq!(on_minibox.standing(|_| true), None);
    }

    #[test]
    fn a_thread_that_is_made_after_a_return_is_not_told_of_it_on_whichever_computer_it_is() {
        returns::start_over();
        returns::link("devbox", false);
        assert!(returns::link("devbox", true));
        let (mut on_devbox, mut on_minibox) = (Returned::new(), Returned::new());
        assert!(!on_devbox.take_up(returns::back_for("devbox"), || panic!("a return before the Thread was made is none of its business")));
        assert!(!on_minibox.take_up(returns::back_for("minibox"), || panic!("nor is another Computer's")));
    }

    #[test]
    fn the_return_of_another_computer_that_is_heard_after_the_thread_took_up_its_own_does_not_touch_it() {
        returns::start_over();
        let mut on_devbox = Returned::new();
        returns::link("devbox", false);
        returns::link("minibox", false);
        assert!(returns::link("devbox", true));
        assert!(on_devbox.take_up(returns::back_for("devbox"), || Some(record(5))));
        // The window hears the other Computer's link come back late.
        assert!(returns::link("minibox", true));
        assert!(!on_devbox.take_up(returns::back_for("devbox"), || panic!("that is not its return")));
        assert_eq!(on_devbox.standing(|_| true).map(|record| record.news), Some(5), "and what it knew stands");
    }

    #[test]
    fn a_wake_that_is_told_after_the_return_of_the_link_of_its_own_computer_is_one_return_for_a_thread() {
        returns::start_over();
        let (mut on_devbox, mut on_minibox) = (Returned::new(), Returned::new());
        returns::link("devbox", false);
        assert!(returns::link("devbox", true));
        assert!(on_devbox.take_up(returns::back_for("devbox"), || Some(record(5))));
        returns::note(returns::Signal::Woke);
        assert!(!on_devbox.take_up(returns::back_for("devbox"), || panic!("the wake is the return that was told")), "the link and the wake are one return for devbox");
        assert_eq!(on_devbox.standing(|_| true).map(|record| record.news), Some(5), "and what it knew stands");
        assert!(on_minibox.take_up(returns::back_for("minibox"), || Some(record(6))), "the Thread on the Computer whose link did not tell it hears the wake");
    }

    #[test]
    fn a_wake_is_told_to_the_threads_of_every_computer_and_to_this_macs_own() {
        returns::start_over();
        let mut threads = [Returned::new(), Returned::new(), Returned::new()];
        returns::note(returns::Signal::Woke);
        for (whose, thread) in ["", "devbox", "minibox"].into_iter().zip(threads.iter_mut()) {
            assert!(thread.take_up(returns::back_for(whose), || Some(record(5))), "a Thread on {whose:?}");
        }
    }
}
