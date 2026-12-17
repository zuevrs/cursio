//! The computer coming back: what tells that it woke from sleep, or that the link to its server is up again after the network went, and the ONE return that the Threads hear.
//!
//! One wake is told three times within seconds: by the system, by the session's own watch (the clock that stood still while the wall clock went on, `session::watch`) and, where the
//! link to the server broke in the sleep, by the link that is mended after it. A network that comes and goes says `Online` each time it comes. A Thread must hear one return and not
//! three, and a link that flaps must not make it say so again and again: signals that come within `ONE_RETURN` of the one that began a return are part of it.
//!
//! Nothing here touches a Thread or an agent. It only numbers returns, so that a Thread that was at work when the computer went away can see that one happened (`chat_ui::returned`),
//! once, and look at its own state. A return that no Thread looks at changes nothing.

#[cfg(not(test))]
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long what the computer says after it came back is the same return: the wake of the system, the clock of the watch a beat later and the link that is mended after that.
pub const ONE_RETURN: Duration = Duration::from_secs(20);

/// What told that the computer is back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// The system woke, by its own notice or by a clock that stood still while the wall clock went on.
    Woke,
    /// The link to a server is up again after it was lost.
    Online,
}

/// A return: which one it is (they are counted from 1), when it began and what told it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Back {
    pub number: u64,
    pub at: Instant,
    pub first: Signal,
}

#[derive(Default)]
pub struct Returns {
    back: Option<Back>,
    /// A link was lost and has not been up again: the next `Up` is a return.
    lost: bool,
}

impl Returns {
    pub const fn new() -> Returns {
        Returns { back: None, lost: false }
    }

    /// A signal at `now`. Whether it began a return: one that comes within `ONE_RETURN` of the beginning of the last is part of that one.
    pub fn note(&mut self, signal: Signal, now: Instant) -> bool {
        if self.back.is_some_and(|back| now.saturating_duration_since(back.at) < ONE_RETURN) {
            return false;
        }
        let number = self.back.map_or(1, |back| back.number + 1);
        self.back = Some(Back { number, at: now, first: signal });
        true
    }

    /// The state of a link at `now`. A link that is up with none lost before it is no return (it is the first connection, or one more word of a link that never went); a link that
    /// was lost and is up is `Online`. Whether it began a return.
    pub fn link(&mut self, up: bool, now: Instant) -> bool {
        if !up {
            self.lost = true;
            return false;
        }
        std::mem::take(&mut self.lost) && self.note(Signal::Online, now)
    }

    pub fn back(&self) -> Option<Back> {
        self.back
    }
}

#[cfg(not(test))]
static HERE: Mutex<Returns> = Mutex::new(Returns::new());

/// The one count of this program's returns, for a thread that reads or tells it.
#[cfg(not(test))]
fn with<T>(act: impl FnOnce(&mut Returns) -> T) -> T {
    act(&mut HERE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

// A test has a count of its own: the tests of a window run in turn on their own threads, and a return that one of them makes is none of another's.
#[cfg(test)]
thread_local! {
    static HERE: std::cell::RefCell<Returns> = const { std::cell::RefCell::new(Returns::new()) };
}

#[cfg(test)]
fn with<T>(act: impl FnOnce(&mut Returns) -> T) -> T {
    HERE.with(|here| act(&mut here.borrow_mut()))
}

/// The computer came back, as `signal` says. Whether that began a return.
pub fn note(signal: Signal) -> bool {
    with(|returns| returns.note(signal, Instant::now()))
}

/// The state of a link of this program's: up, or not. Whether that began a return.
pub fn link(up: bool) -> bool {
    with(|returns| returns.link(up, Instant::now()))
}

/// The last return, if the computer has come back since this program began.
pub fn back() -> Option<Back> {
    with(|returns| returns.back())
}

/// No return has been, as when the program began: a test of what a Thread does with one counts its own.
#[cfg(test)]
pub fn start_over() {
    with(|returns| *returns = Returns::new());
}

/// A return that is made now whatever came before it, for a test of what a Thread does with one.
#[cfg(test)]
pub fn make_one(signal: Signal) -> Back {
    with(|returns| {
        let number = returns.back.map_or(1, |back| back.number + 1);
        let back = Back { number, at: Instant::now(), first: signal };
        returns.back = Some(back);
        back
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64, base: Instant) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn the_three_words_of_one_wake_are_one_return() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(returns.note(Signal::Woke, base));
        assert!(!returns.note(Signal::Woke, at(1, base)), "the watch's own clock, a beat later");
        assert!(!returns.link(false, at(2, base)));
        assert!(!returns.link(true, at(6, base)), "the link mended after the sleep");
        let back = returns.back().expect("one return");
        assert_eq!((back.number, back.first, back.at), (1, Signal::Woke, base));
    }

    #[test]
    fn what_comes_after_the_time_of_one_return_is_another() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(returns.note(Signal::Woke, base));
        assert!(!returns.note(Signal::Woke, at(19, base)));
        assert!(returns.note(Signal::Woke, at(20, base)));
        assert_eq!(returns.back().map(|back| back.number), Some(2));
    }

    #[test]
    fn a_link_that_flaps_makes_one_return_for_the_time_that_a_return_is_one() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(!returns.link(true, base), "a first connection is no return");
        let mut began = 0;
        for beat in 0..10 {
            let down = returns.link(false, at(beat * 2, base));
            let up = returns.link(true, at(beat * 2 + 1, base));
            began += usize::from(down) + usize::from(up);
        }
        assert_eq!(began, 1, "ten losses and ten returns of the link within the time of one: one return");
        assert!(!returns.link(false, at(100, base)));
        assert!(returns.link(true, at(101, base)), "and the next loss, long after, is a return of its own");
        assert_eq!(returns.back().map(|back| back.number), Some(2));
    }

    #[test]
    fn a_link_that_is_up_again_without_having_been_lost_is_no_return() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(!returns.link(true, base));
        assert!(!returns.link(true, at(30, base)));
        assert_eq!(returns.back(), None);
    }

    #[test]
    fn a_return_that_began_with_the_network_says_so() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link(false, base);
        assert!(returns.link(true, at(5, base)));
        assert_eq!(returns.back().map(|back| back.first), Some(Signal::Online));
    }
}
