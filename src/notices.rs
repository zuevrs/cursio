//! The notices of a window (build240, item 4; his A709: "all that is said while something loads may go to the notices", and his word of A710 that says what the
//! list holds): one list, kept in the window and not on disk, of what is told that is not the Thread's own business. Each notice has a time, the Thread and the
//! agent it came from, one sentence, the raw words behind a `Details` toggle, and a kind.
//!
//! What is here: the result of the MCP servers a Thread was given (connected, or one that did not start), what the line at the foot of the window said, what a
//! command that ran long came to, an agent's own update. What is NOT here: what stops an agent (a start that was too slow or failed, a sign-in that waits: those
//! are cards in the Thread and stay there), what waits for an answer, and starting and loading.
//!
//! A `Fact` is something that is only to be known (an MCP server was connected). A `Problem` is something that went wrong that a person may have to act on (a
//! tool server that did not start, an update that failed, a line of the foot that said something was wrong). Only a problem is counted, and only an unseen problem
//! makes a number in the menu's row and a dot on the `...`: a fact never does, however many come, because a number that rises for every harmless line is a
//! number nobody reads.
//!
//! The list is plain data: no window, no clock (the caller says what time it is), so every rule is a unit test. The newest `MOST` are kept.

use std::collections::VecDeque;

/// How many notices the list keeps. The oldest go first; the number is bb's (its `Notifications` popover keeps 200) and is more than a person reads in a session.
pub const MOST: usize = 200;

/// What a notice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Only to be known. Never counted.
    Fact,
    /// Went wrong. Counted until the list is opened.
    Problem,
}

/// One notice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// Its number, rising for the life of the window: a row of the list is named by it.
    pub id: u64,
    /// Seconds since the epoch, as the caller said when it was told.
    pub when: u64,
    /// The pane it is about, when it is about one (a press on its row goes there, if the pane is still there).
    pub pane: Option<u32>,
    /// The name of the Thread (its tab's title), empty where it is of no Thread.
    pub thread: String,
    /// The agent, as the person knows it (`pi`, `Claude Code`), empty where it is of none.
    pub agent: String,
    /// One sentence, in plain words.
    pub words: String,
    /// What the agent or the program said, raw, shown only behind `Details`.
    pub details: Option<String>,
    pub kind: Kind,
    /// Seen: the list was opened after it came.
    pub seen: bool,
    /// A notice that is told again with the same key replaces the old one (the servers of a Thread are said again at every load of its session).
    pub key: Option<String>,
}

impl Notice {
    fn new(kind: Kind, words: impl Into<String>) -> Self {
        Notice { id: 0, when: 0, pane: None, thread: String::new(), agent: String::new(), words: words.into(), details: None, kind, seen: false, key: None }
    }

    /// A fact, with only its words; the rest is added with `about`, `with_details` and `keyed`.
    pub fn fact(words: impl Into<String>) -> Self {
        Self::new(Kind::Fact, words)
    }

    /// A problem, with only its words.
    pub fn problem(words: impl Into<String>) -> Self {
        Self::new(Kind::Problem, words)
    }

    /// Which Thread it came from: its pane, the name of its tab and the agent in it.
    pub fn about(mut self, pane: u32, thread: impl Into<String>, agent: impl Into<String>) -> Self {
        self.pane = Some(pane);
        self.thread = thread.into();
        self.agent = agent.into();
        self
    }

    /// Which agent it is about, when it is of no Thread (an agent's own update).
    pub fn of_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = agent.into();
        self
    }

    /// The raw words behind `Details`; words that say nothing are no details.
    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        let details: String = details.into();
        self.details = (!details.trim().is_empty()).then_some(details);
        self
    }

    pub fn keyed(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
}

/// The list: the oldest first in memory, read newest first.
#[derive(Default, Debug)]
pub struct Notices {
    items: VecDeque<Notice>,
    next: u64,
}

impl Notices {
    /// Puts a notice in, at `now`, and gives its number. One that has the key of a notice already there takes its place at the end (it is told again, so it is
    /// new again); the oldest go when there are more than `MOST`.
    pub fn tell(&mut self, mut notice: Notice, now: u64) -> u64 {
        if let Some(key) = &notice.key {
            self.items.retain(|old| old.key.as_ref() != Some(key));
        }
        self.next += 1;
        notice.id = self.next;
        notice.when = now;
        notice.seen = false;
        self.items.push_back(notice);
        while self.items.len() > MOST {
            self.items.pop_front();
        }
        self.next
    }

    /// The notices, the newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Notice> {
        self.items.iter().rev()
    }

    pub fn get(&self, id: u64) -> Option<&Notice> {
        self.items.iter().find(|notice| notice.id == id)
    }

    /// How many problems have not been seen, in the whole list. Facts are never in it.
    pub fn unseen_problems(&self) -> usize {
        self.items.iter().filter(|notice| notice.kind == Kind::Problem && !notice.seen).count()
    }

    /// The unseen problems that a pane's `...` is to wear a dot for: the ones that came from that pane, and the ones that came from none (the line at the foot of
    /// the window) when `front` says the pane is the one in front, so that the dot of a problem of the window is on one head and not on all of them.
    pub fn unseen_problems_at(&self, pane: u32, front: bool) -> usize {
        let there = |notice: &&Notice| notice.pane == Some(pane) || (front && notice.pane.is_none());
        self.items.iter().filter(|notice| notice.kind == Kind::Problem && !notice.seen).filter(there).count()
    }

    /// The list is open: everything in it is seen.
    pub fn see_all(&mut self) {
        for notice in &mut self.items {
            notice.seen = true;
        }
    }

    /// One notice was in front of the person as it came (a failed update, while the list of updates that says the same words was open): it stays in the list and is not counted.
    pub fn see(&mut self, id: u64) {
        if let Some(notice) = self.items.iter_mut().find(|notice| notice.id == id) {
            notice.seen = true;
        }
    }

    /// Takes one away. Whether it was there.
    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|notice| notice.id != id);
        self.items.len() != before
    }

    /// A pane was closed: the notices that came from it go, seen or not, since a press on one would come to nothing. The notices of no pane (the line at the foot of the window, an
    /// agent's own update) stay. How many went.
    pub fn forget_pane(&mut self, pane: u32) -> usize {
        let before = self.items.len();
        self.items.retain(|notice| notice.pane != Some(pane));
        before - self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_problem_that_is_not_seen_is_counted_and_a_fact_never_is() {
        let mut list = Notices::default();
        list.tell(Notice::fact("Connected to MCP server: docs"), 10);
        list.tell(Notice::fact("Session ID copied"), 11);
        assert_eq!(list.unseen_problems(), 0, "facts do not count, however many");
        list.tell(Notice::problem("docs did not start. Continuing without it.").about(3, "main", "omp"), 12);
        assert_eq!(list.unseen_problems(), 1);
        list.see_all();
        assert_eq!(list.unseen_problems(), 0, "the list was opened");
        assert_eq!(list.len(), 3, "and nothing is lost by being seen");
    }

    #[test]
    fn one_notice_can_be_seen_alone_and_stays_in_the_list() {
        let mut list = Notices::default();
        let first = list.tell(Notice::problem("a"), 1);
        list.tell(Notice::problem("b"), 2);
        list.see(first);
        list.see(999);
        assert_eq!(list.unseen_problems(), 1, "only the one that was in front of the person is not counted");
        assert_eq!(list.len(), 2, "and it is not taken out");
    }

    #[test]
    fn a_notice_told_again_with_its_key_replaces_the_old_one_and_is_new_again() {
        let mut list = Notices::default();
        let first = list.tell(Notice::problem("a").keyed("mcp-3"), 10);
        list.see_all();
        let second = list.tell(Notice::problem("b").keyed("mcp-3"), 20);
        assert_ne!(first, second);
        assert_eq!(list.len(), 1);
        assert_eq!(list.unseen_problems(), 1, "told again, so it is new again");
        assert_eq!(list.newest_first().next().map(|notice| notice.words.as_str()), Some("b"));
        list.tell(Notice::fact("c").keyed("mcp-4"), 21);
        assert_eq!(list.len(), 2, "another key is another notice");
    }

    #[test]
    fn the_newest_two_hundred_are_kept() {
        let mut list = Notices::default();
        for at in 0..(MOST as u64 + 25) {
            list.tell(Notice::fact(format!("n{at}")), at);
        }
        assert_eq!(list.len(), MOST);
        assert_eq!(list.newest_first().next().map(|notice| notice.words.clone()), Some(format!("n{}", MOST + 24)));
        assert_eq!(list.newest_first().last().map(|notice| notice.words.clone()), Some("n25".to_string()), "the oldest went");
    }

    #[test]
    fn a_row_is_taken_away_alone_and_the_list_is_cleared_whole() {
        let mut list = Notices::default();
        let one = list.tell(Notice::fact("a"), 1);
        list.tell(Notice::fact("b"), 2);
        assert!(list.dismiss(one) && !list.dismiss(one));
        assert_eq!(list.len(), 1);
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn details_that_say_nothing_are_none() {
        assert_eq!(Notice::problem("x").with_details("   \n").details, None);
        let mut list = Notices::default();
        let id = list.tell(Notice::fact("x").about(7, "t", "pi").with_details("raw"), 5);
        assert_eq!(list.get(id).and_then(|notice| notice.details.as_deref()), Some("raw"));
    }

    #[test]
    fn the_dot_of_a_head_is_for_the_problems_of_its_pane_and_the_ones_of_the_window_on_the_pane_in_front_only() {
        let mut list = Notices::default();
        list.tell(Notice::problem("here").about(3, "a", "omp"), 1);
        list.tell(Notice::problem("elsewhere").about(4, "b", "omp"), 2);
        list.tell(Notice::problem("of the window"), 3);
        list.tell(Notice::fact("only a fact").about(3, "a", "omp"), 4);
        assert_eq!((list.unseen_problems_at(3, false), list.unseen_problems_at(3, true)), (1, 2));
        assert_eq!((list.unseen_problems_at(4, false), list.unseen_problems_at(4, true)), (1, 2));
        assert_eq!(list.unseen_problems_at(9, false), 0, "a pane that nothing was said of wears none");
        assert_eq!(list.unseen_problems(), 3, "the row of the menu counts the whole list");
        list.see_all();
        assert_eq!(list.unseen_problems_at(3, true), 0);
    }

    #[test]
    fn the_notices_of_a_pane_that_is_closed_leave_the_list_and_the_others_stay() {
        let mut list = Notices::default();
        list.tell(Notice::problem("docs did not start").about(3, "a", "omp"), 1);
        list.tell(Notice::fact("connected").about(3, "a", "omp").keyed("mcp-3"), 2);
        list.tell(Notice::problem("elsewhere").about(4, "b", "omp"), 3);
        list.tell(Notice::problem("of the window"), 4);
        list.tell(Notice::fact("an agent's update").of_agent("pi"), 5);
        assert_eq!(list.forget_pane(3), 2, "the problem and the fact of the pane, seen or not");
        assert_eq!(list.len(), 3);
        assert_eq!(list.unseen_problems(), 2, "the pane's problem is no longer counted; the window's and the other pane's are");
        assert_eq!(list.unseen_problems_at(3, false), 0, "a pane that is gone wears no dot");
        assert_eq!(list.forget_pane(3), 0, "a pane that has nothing in the list loses nothing");
        assert_eq!(list.forget_pane(9), 0);
        assert_eq!(list.len(), 3);
    }
}
