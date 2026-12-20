//! The computer coming back: what tells that it woke from sleep, or that the link to its server is up again after the network went, and the ONE return that the Threads hear.
//!
//! One wake is told three times within seconds: by the system, by the session's own watch (the clock that stood still while the wall clock went on, `session::watch`) and, where the
//! link to the server broke in the sleep, by the link that is mended after it. A network that comes and goes says `Online` each time it comes. A Thread must hear one return and not
//! three, and a link that flaps must not make it say so again and again: signals that come within `ONE_RETURN` of the one that began a return are part of it.
//!
//! A wake is this Mac's own, so every Thread hears it. A link is one Computer's: the network that went away for one of them did not take the link of another, so a Thread hears the return of its
//! own Computer's link and of no other (`Returns::back_for`), and each link is lost and found by itself.
//!
//! A return is dated when it is told. The session of a Computer counts its link at the moment that it says what the link does (`session::tell`, `session::say_quiet`), and not the window that
//! shows it, which hears the news later: a turn that began in between is a new turn and none of that return's business. Whatever needs the returns of a Computer (the Thread at work on it, a
//! message that waits to be sent later) asks `back_for` with that Computer's name, so that the return of another Computer's link is never its own.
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
    /// The last return that began, whoever it was for. It numbers them all, so that a number is never given twice and a Thread that was made after a return can tell that it is none of its business.
    back: Option<Back>,
    /// The last return that every Thread hears: the system woke.
    woke: Option<Back>,
    /// The last return of the link of each Computer by itself, by whose it is (a Computer's name as its session keeps it, and none for this Mac's own server): the Threads of that Computer hear it,
    /// and no others do.
    own: Vec<(String, Back)>,
    /// The links that were lost and have not been up again, each by whose it is: the next `Up` of one of them is a return. A link is lost and found by itself, so that a Computer that comes back after
    /// another did is a return of its own and not one that the other's had used up.
    lost: Vec<String>,
}

impl Returns {
    pub const fn new() -> Returns {
        Returns { back: None, woke: None, own: Vec::new(), lost: Vec::new() }
    }

    /// The return that begins at `now`, numbered after the last of any.
    fn begin(&mut self, signal: Signal, now: Instant) -> Back {
        let number = self.back.map_or(1, |back| back.number + 1);
        let back = Back { number, at: now, first: signal };
        self.back = Some(back);
        back
    }

    /// A signal at `now` that every Thread hears (the system woke, or the clock of the watch stood still). Whether it began a return: one that comes within `ONE_RETURN` of the beginning of the last
    /// one of its kind is part of that one.
    pub fn note(&mut self, signal: Signal, now: Instant) -> bool {
        if self.woke.is_some_and(|woke| now.saturating_duration_since(woke.at) < ONE_RETURN) {
            return false;
        }
        self.woke = Some(self.begin(signal, now));
        true
    }

    /// The state of the link of `whose` at `now`. A link that is up with none lost before it is no return (it is the first connection, or one more word of a link that never went); a link that
    /// was lost and is up is a return of that Computer's own, whatever the other links did meanwhile. Whether it began a return.
    pub fn link(&mut self, whose: &str, up: bool, now: Instant) -> bool {
        let whose = whose.trim();
        let lost = self.lost.iter().position(|one| one == whose);
        if !up {
            if lost.is_none() {
                self.lost.push(whose.to_string());
            }
            return false;
        }
        let Some(at) = lost else { return false };
        self.lost.swap_remove(at);
        self.note_own(whose, now)
    }

    /// The link of `whose` is up again at `now`: a return of its own, unless it comes within `ONE_RETURN` of the beginning of the last return that its Threads heard (a wake that the link was
    /// mended after, or a return of the link that has flapped since).
    fn note_own(&mut self, whose: &str, now: Instant) -> bool {
        if self.back_for(whose).is_some_and(|back| now.saturating_duration_since(back.at) < ONE_RETURN) {
            return false;
        }
        let back = self.begin(Signal::Online, now);
        match self.own.iter_mut().find(|entry| entry.0 == whose) {
            Some(entry) => entry.1 = back,
            None => self.own.push((whose.to_string(), back)),
        }
        true
    }

    /// The computer of `whose` is told to answer, or not (`answers`), while its link is up or not (`link_up`). One that stops answering is a link that is lost. One that answers again is the network
    /// coming back, but only where its link is up: a link that is cut to be mended is told not to be quiet first (`Session::tell`) and then to be mended, which is nothing coming back, and the link
    /// coming up is. Whether it began a return.
    pub fn answering(&mut self, whose: &str, answers: bool, link_up: bool, now: Instant) -> bool {
        if answers && !link_up {
            return false;
        }
        self.link(whose, answers, now)
    }

    /// The last return that began, whoever it was for.
    pub fn back(&self) -> Option<Back> {
        self.back
    }

    /// The last return that the Threads of the Computer `whose` hear: the last wake or the last return of its own link, whichever began later, and the one that began first where the two began within
    /// `ONE_RETURN` of each other (they are one return, whichever of them was told first). The return of another Computer's link is not one of them: its Threads were never away.
    pub fn back_for(&self, whose: &str) -> Option<Back> {
        let whose = whose.trim();
        let own = self.own.iter().find(|entry| entry.0 == whose).map(|entry| entry.1);
        match (self.woke, own) {
            (Some(woke), Some(own)) => {
                let (first, later) = if woke.number < own.number { (woke, own) } else { (own, woke) };
                Some(if later.at.saturating_duration_since(first.at) < ONE_RETURN { first } else { later })
            }
            (woke, own) => woke.or(own),
        }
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

/// The computer came back, as `signal` says: a return that every Thread hears, whichever Computer it is on. Whether that began a return.
pub fn note(signal: Signal) -> bool {
    with(|returns| returns.note(signal, Instant::now()))
}

/// The state of the link of `whose` (a Computer's name; none for this Mac's own server): up, or not, as its session says it, and a return is dated now. Whether that began a return.
pub fn link(whose: &str, up: bool) -> bool {
    with(|returns| returns.link(whose, up, Instant::now()))
}

/// The computer of `whose` answers again, or does not (`answers`), while its link is up or not (`link_up`). Whether that began a return.
pub fn answering(whose: &str, answers: bool, link_up: bool) -> bool {
    with(|returns| returns.answering(whose, answers, link_up, Instant::now()))
}

/// The last return, whoever it was for, if a computer has come back since this program began: what a Thread that is made now takes as the returns that were before it.
pub fn back() -> Option<Back> {
    with(|returns| returns.back())
}

/// The last return that the Threads of the Computer `whose` hear (none for this Mac): a wake, or the return of that Computer's own link, and never the return of another Computer's. `number`
/// says whether another return came since a look, and `at` is the moment that its link said it.
pub fn back_for(whose: &str) -> Option<Back> {
    with(|returns| returns.back_for(whose))
}

/// No return has been, as when the program began: a test of what a Thread does with one counts its own.
#[cfg(test)]
pub fn start_over() {
    with(|returns| *returns = Returns::new());
}

/// A return that every Thread hears, made now whatever came before it, for a test of what a Thread does with one.
#[cfg(test)]
pub fn make_one(signal: Signal) -> Back {
    make_one_ago(signal, Duration::ZERO)
}

/// The same, which began `ago` ago: what a Thread finds that was not looked at when it came.
#[cfg(test)]
pub fn make_one_ago(signal: Signal, ago: Duration) -> Back {
    with(|returns| {
        let back = returns.begin(signal, Instant::now().checked_sub(ago).unwrap_or_else(Instant::now));
        returns.woke = Some(back);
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
        assert!(!returns.link("devbox", false, at(2, base)));
        assert!(!returns.link("devbox", true, at(6, base)), "the link mended after the sleep");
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
        assert!(!returns.link("devbox", true, base), "a first connection is no return");
        let mut began = 0;
        for beat in 0..10 {
            let down = returns.link("devbox", false, at(beat * 2, base));
            let up = returns.link("devbox", true, at(beat * 2 + 1, base));
            began += usize::from(down) + usize::from(up);
        }
        assert_eq!(began, 1, "ten losses and ten returns of the link within the time of one: one return");
        assert!(!returns.link("devbox", false, at(100, base)));
        assert!(returns.link("devbox", true, at(101, base)), "and the next loss, long after, is a return of its own");
        assert_eq!(returns.back().map(|back| back.number), Some(2));
    }

    #[test]
    fn a_link_that_is_up_again_without_having_been_lost_is_no_return() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(!returns.link("devbox", true, base));
        assert!(!returns.link("devbox", true, at(30, base)));
        assert_eq!(returns.back(), None);
    }

    #[test]
    fn a_return_that_began_with_the_network_says_so() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, base);
        assert!(returns.link("devbox", true, at(5, base)));
        assert_eq!(returns.back().map(|back| back.first), Some(Signal::Online));
    }

    #[test]
    fn a_computer_that_is_back_after_another_one_is_a_return_of_its_own() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        // One dropout of the network takes the link of two Computers. The first is back at 30 s, the second a minute after it.
        returns.link("devbox", false, at(1, base));
        returns.link("minibox", false, at(1, base));
        assert!(returns.link("devbox", true, at(30, base)));
        assert!(returns.link("minibox", true, at(90, base)), "what the first one's return used up was its own");
        assert_eq!(returns.back().map(|back| (back.number, back.at)), Some((2, at(90, base))));
    }

    // Mended to the new fact (it said that two links that come back in the same minute are one return): each Computer's Threads hear the return of their own Computer, so there is one for each.
    #[test]
    fn two_computers_that_come_back_in_the_same_minute_are_a_return_each_and_none_is_heard_twice() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, at(1, base));
        returns.link("minibox", false, at(2, base));
        assert!(returns.link("devbox", true, at(30, base)));
        assert!(returns.link("minibox", true, at(35, base)), "the link of the other Computer is a return of its own");
        assert_eq!(returns.back_for("devbox").map(|back| back.number), Some(1));
        assert_eq!(returns.back_for("minibox").map(|back| back.number), Some(2));
        assert!(!returns.link("minibox", true, at(80, base)), "and a link that is up and was told so once is not a return again");
    }

    #[test]
    fn a_link_that_never_went_makes_no_return_and_leaves_what_another_lost_to_it() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, base);
        assert!(!returns.link("minibox", true, at(30, base)), "a Computer whose link never went");
        assert_eq!(returns.back(), None);
        assert!(returns.link("devbox", true, at(40, base)), "the one that was lost is still the one whose coming back is a return");
    }

    #[test]
    fn a_computer_that_is_cut_to_be_mended_makes_no_return_until_its_link_is_up() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        // A key got no answer: the computer is quiet. A minute after, the link is cut to be mended: the chip is told it is not quiet, then that the link is being mended.
        assert!(!returns.answering("devbox", false, true, base));
        assert!(!returns.answering("devbox", true, false, at(60, base)), "the cut is not the network coming back");
        assert!(!returns.link("devbox", false, at(60, base)));
        assert_eq!(returns.back(), None, "nothing came back while the network was away");
        assert!(returns.link("devbox", true, at(100, base)));
        assert_eq!(returns.back().map(|back| (back.number, back.at, back.first)), Some((1, at(100, base), Signal::Online)));
    }

    #[test]
    fn a_computer_that_answers_again_while_its_link_is_up_is_the_network_coming_back() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(!returns.answering("devbox", false, true, base));
        assert!(returns.answering("devbox", true, true, at(8, base)));
        assert_eq!(returns.back().map(|back| back.first), Some(Signal::Online));
        assert!(!returns.answering("devbox", true, true, at(30, base)), "one more word of a computer that answers is no return");
    }

    #[test]
    fn a_link_that_comes_back_is_a_return_for_its_own_computer_and_for_no_other() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, at(1, base));
        assert!(returns.link("devbox", true, at(30, base)));
        assert_eq!(returns.back_for("devbox").map(|back| (back.number, back.first)), Some((1, Signal::Online)));
        assert_eq!(returns.back_for("minibox"), None, "a Computer whose link never went has no return to hear");
        assert_eq!(returns.back_for(""), None, "nor has this Mac's own server");
        assert_eq!(returns.back().map(|back| back.number), Some(1), "though it is the last return there was, for a Thread that is made after it");
    }

    #[test]
    fn a_wake_is_every_computers_return_and_the_link_that_is_mended_after_it_is_part_of_it() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        assert!(returns.note(Signal::Woke, base));
        returns.link("devbox", false, at(2, base));
        assert!(!returns.link("devbox", true, at(6, base)));
        for whose in ["devbox", "minibox", ""] {
            assert_eq!(returns.back_for(whose).map(|back| (back.number, back.first)), Some((1, Signal::Woke)), "heard by {whose:?}");
        }
    }

    #[test]
    fn a_link_that_is_mended_long_after_a_wake_is_a_return_that_only_its_own_computer_hears() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.note(Signal::Woke, base);
        returns.link("devbox", false, at(2, base));
        assert!(returns.link("devbox", true, at(60, base)));
        assert_eq!(returns.back_for("devbox").map(|back| (back.number, back.first)), Some((2, Signal::Online)));
        assert_eq!(returns.back_for("minibox").map(|back| back.number), Some(1), "another Computer has the wake and nothing after it");
    }

    #[test]
    fn a_return_that_is_heard_late_is_still_its_computers_and_comes_after_the_others_in_number() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, at(1, base));
        returns.link("minibox", false, at(1, base));
        assert!(returns.link("minibox", true, at(30, base)));
        // The word of the other Computer's link is heard a minute later, the way a window that was busy hears it.
        assert!(returns.link("devbox", true, at(90, base)));
        assert_eq!(returns.back_for("minibox").map(|back| back.number), Some(1), "the later return of the other Computer does not take the place of its own");
        assert_eq!(returns.back_for("devbox").map(|back| back.number), Some(2));
        assert_eq!(returns.back().map(|back| back.number), Some(2));
    }

    #[test]
    fn a_late_word_of_a_link_that_has_been_up_since_is_no_return() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, at(1, base));
        assert!(returns.link("devbox", true, at(30, base)));
        assert!(!returns.answering("devbox", true, true, at(31, base)), "that it answers again, heard after its link is up");
        assert!(!returns.answering("devbox", true, true, at(300, base)), "and long after");
        assert_eq!(returns.back_for("devbox").map(|back| back.number), Some(1));
    }

    #[test]
    fn a_name_is_the_same_name_with_blanks_round_it_as_a_session_keeps_it_without() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox ", false, base);
        assert!(returns.link("devbox", true, at(30, base)), "the link that was lost is the one that is found");
        assert_eq!(returns.back_for(" devbox").map(|back| back.number), Some(1));
        assert_eq!(returns.back_for("Devbox"), None, "a name that differs in a letter is another Computer");
    }

    #[test]
    fn a_wake_that_is_told_after_the_link_that_came_back_with_it_is_one_return_for_that_computer_and_a_return_for_the_others() {
        let (mut returns, base) = (Returns::new(), Instant::now());
        returns.link("devbox", false, at(1, base));
        assert!(returns.link("devbox", true, at(5, base)));
        assert!(returns.note(Signal::Woke, at(10, base)), "the system's word of it is a return for the Computers whose link did not tell it");
        assert_eq!(returns.back_for("devbox").map(|back| (back.number, back.first)), Some((1, Signal::Online)), "the Computer whose link came back had it already");
        assert_eq!(returns.back_for("minibox").map(|back| (back.number, back.first)), Some((2, Signal::Woke)));
        returns.link("devbox", false, at(11, base));
        assert!(!returns.link("devbox", true, at(12, base)), "and its link that goes and comes again is part of it");
        assert!(returns.note(Signal::Woke, at(40, base)), "a wake after the time of one return is another");
        assert_eq!(returns.back_for("devbox").map(|back| back.number), Some(3), "for every Computer");
    }
}
