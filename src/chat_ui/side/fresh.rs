//! What the Thread said while its side was open. A fork has the Thread's session as it stood when it was made, so a reply that the Thread completes afterwards is not in it (the
//! card says so while the Thread works, `STALE`). The card lists those replies for the person to pick from, one by one: what is picked goes along with the next question, once, as
//! words that are the person's own choice, and nothing else of the Thread does. A reply is known by where it stands (the session that said it and its place among the Thread's
//! replies) and by its revision (a hash of its words), so that the same reply is never handed twice and one that was said again after the Thread went back is a new one.
//!
//! Only what the agent said to the person counts: no thought, no tool or its output, no note of the window, no file, no message of a helper, and nothing of another session. The
//! Thread's log is only read.

use crate::chat::{ChatLog, Item};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

/// How many of the newest fresh replies are listed: a side that stayed open through a long run lists the last few, and the person goes to the Thread for the rest.
pub(super) const MOST_LISTED: usize = 8;

/// Where a reply of the Thread stands: the session that said it and its place among the replies of the Thread (what the agent said, counted apart from calls and thoughts,
/// so that a row of another kind that comes or goes moves nothing).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Source {
    pub session: String,
    pub nth: usize,
}

/// A completed reply of the Thread: where it stands, its revision, and its words as the person reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reply {
    pub source: Source,
    pub revision: u64,
    pub words: String,
}

impl Reply {
    /// What makes the reply the same one wherever it is asked: its place and its words.
    pub(super) fn key(&self) -> (Source, u64) {
        (self.source.clone(), self.revision)
    }

    /// The first line of the reply, for a line of the list: its words run together, cut at a letter.
    pub(super) fn preview(&self) -> String {
        let one_line = self.words.split_whitespace().collect::<Vec<_>>().join(" ");
        let shown = crate::graphemes::head(&one_line, 90);
        if shown.len() < one_line.len() { format!("{shown}\u{2026}") } else { shown.to_string() }
    }
}

/// A hash of the words of a reply: it moves when the words do, and says nothing else.
fn revision_of(words: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

/// A completed reply as the log holds it: where it stands, its revision and its Markdown, which is read in place (nothing is copied or made plain until a reply is listed).
struct Walked<'a> {
    source: Source,
    revision: u64,
    markdown: &'a str,
}

impl Walked<'_> {
    fn reply(&self) -> Reply {
        Reply { source: self.source.clone(), revision: self.revision, words: crate::chat_msgs::plain_of(self.markdown) }
    }
}

/// The replies that the Thread has completed, oldest first. A reply is complete when something follows it in the log or the turn is over: what the agent says next after a call
/// is a message of its own, so the words of a message that has something after it do not change any more. The words of a long Thread are only hashed here.
fn walk(log: &ChatLog) -> Vec<Walked<'_>> {
    let session = log.session.clone().unwrap_or_default();
    let mut nth = 0;
    let mut found = Vec::new();
    for (at, item) in log.items.iter().enumerate() {
        let Item::Said(text) = item else { continue };
        let place = nth;
        nth += 1;
        let complete = log.working.is_none() || at + 1 < log.items.len();
        if complete && !text.trim().is_empty() {
            found.push(Walked { source: Source { session: session.clone(), nth: place }, revision: revision_of(text), markdown: text });
        }
    }
    found
}

/// What the fork has of the Thread: the session and the agent that it was made from, and every reply that the Thread had completed when the side was opened.
#[derive(Clone, Debug, Default)]
pub(super) struct Known {
    session: Option<String>,
    who: String,
    had: HashSet<(usize, u64)>,
}

impl Known {
    pub(super) fn of(log: &ChatLog) -> Known {
        Known { session: log.session.clone(), who: log.who.clone(), had: walk(log).iter().map(|reply| (reply.source.nth, reply.revision)).collect() }
    }

    /// Whether the Thread is still the one the side was made from: the same session of the same agent. After a switch of agent, a new session or another account's, what the
    /// Thread says is not what this side was made beside, and none of it is offered.
    pub(super) fn is_the_same_thread(&self, log: &ChatLog) -> bool {
        self.session == log.session && self.who == log.who
    }

    /// The replies that the Thread completed since the side was opened and that were not handed to it already, newest last, at most `MOST_LISTED` of them. None where the Thread
    /// is no longer the same one.
    pub(super) fn fresh(&self, log: &ChatLog, handed: &HashSet<(Source, u64)>) -> Vec<Reply> {
        if !self.is_the_same_thread(log) {
            return Vec::new();
        }
        let walked = walk(log);
        let fresh: Vec<&Walked> = walked.iter().filter(|reply| !self.had.contains(&(reply.source.nth, reply.revision)) && !handed.contains(&(reply.source.clone(), reply.revision))).collect();
        fresh[fresh.len().saturating_sub(MOST_LISTED)..].iter().map(|reply| reply.reply()).collect()
    }
}

/// Of the replies that were picked, those that are still what the Thread says: the same reply in the same place with the same words, in the same session. A reply that was said
/// again after the Thread went back, or that the Thread no longer has, is left out: the person picked those words, and what stands there now is other words.
pub(super) fn still_standing(picked: &[Reply], known: &Known, log: &ChatLog) -> Vec<Reply> {
    if !known.is_the_same_thread(log) {
        return Vec::new();
    }
    let now: HashSet<(Source, u64)> = walk(log).iter().map(|reply| (reply.source.clone(), reply.revision)).collect();
    picked.iter().filter(|reply| now.contains(&reply.key())).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Event, How};

    fn log_with(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
        for event in events {
            log.apply(event);
        }
        log
    }

    fn said(text: &str) -> Event {
        Event::Said { text: text.into(), fresh: true }
    }

    fn user(text: &str) -> Event {
        Event::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn done() -> Event {
        Event::Done { how: How::Fine, words: String::new(), secs: 1 }
    }

    fn words(replies: &[Reply]) -> Vec<&str> {
        replies.iter().map(|reply| reply.words.as_str()).collect()
    }

    #[test]
    fn the_replies_that_came_after_the_side_was_opened_are_fresh_and_the_ones_before_it_are_not() {
        let mut log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        assert!(known.fresh(&log, &HashSet::new()).is_empty(), "everything the Thread had is in the fork");
        for event in [user("two"), Event::Started, said("second"), done()] {
            log.apply(event);
        }
        assert_eq!(words(&known.fresh(&log, &HashSet::new())), ["second"]);
    }

    #[test]
    fn a_reply_that_is_still_being_written_is_not_offered_until_something_comes_after_it() {
        let mut log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        for event in [user("two"), Event::Started, Event::Working { doing: None, secs: 0 }, said("being writ")] {
            log.apply(event);
        }
        assert!(known.fresh(&log, &HashSet::new()).is_empty(), "the last message of a turn that goes on may still grow");
        log.apply(Event::Thought { text: "hm".into() });
        assert_eq!(words(&known.fresh(&log, &HashSet::new())), ["being writ"], "a row after it closes it");
    }

    #[test]
    fn thoughts_calls_notes_and_helpers_are_never_offered() {
        let mut log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        for event in [
            user("two"),
            Event::Started,
            Event::Thought { text: "a private thought".into() },
            Event::ToolBegan { id: "t1".into(), title: "Read main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "t1".into(), title: "Read main.rs".into(), ok: true, details: Vec::new(), stopped: false },
            Event::Note { text: "a note".into(), bad: false },
            said("the reply"),
            done(),
        ] {
            log.apply(event);
        }
        assert_eq!(words(&known.fresh(&log, &HashSet::new())), ["the reply"]);
    }

    #[test]
    fn what_was_handed_is_not_offered_again_and_a_reply_said_again_is_a_new_one() {
        let mut log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        for event in [user("two"), Event::Started, said("second"), done()] {
            log.apply(event);
        }
        let fresh = known.fresh(&log, &HashSet::new());
        let handed: HashSet<_> = fresh.iter().map(Reply::key).collect();
        assert!(known.fresh(&log, &handed).is_empty(), "handed once, not twice");
        // The Thread goes back and says another second reply in the same place: the place is the same, the words are not.
        let mut again = log_with(vec![user("one"), Event::Started, said("first"), done(), user("two"), Event::Started, said("second, said otherwise"), done()]);
        let _ = &mut again;
        let new = known.fresh(&again, &handed);
        assert_eq!(words(&new), ["second, said otherwise"], "another revision of the same place is a new reply");
    }

    #[test]
    fn nothing_is_offered_once_the_thread_is_another_session_or_another_agent() {
        let log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        let mut other = ChatLog::default();
        other.apply(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
        for event in [user("one"), Event::Started, said("first"), done(), user("two"), Event::Started, said("second"), done()] {
            other.apply(event);
        }
        assert!(known.fresh(&other, &HashSet::new()).is_empty(), "another session of the Thread is not the one this side was made beside");
        let mut switched = log_with(vec![user("one"), Event::Started, said("first"), done(), user("two"), Event::Started, said("second"), done()]);
        switched.who = "Codex".into();
        assert!(known.fresh(&switched, &HashSet::new()).is_empty(), "nor is another agent's");
    }

    #[test]
    fn a_picked_reply_stands_only_while_the_thread_still_says_those_words_there() {
        let mut log = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        let known = Known::of(&log);
        for event in [user("two"), Event::Started, said("second"), done()] {
            log.apply(event);
        }
        let picked = known.fresh(&log, &HashSet::new());
        assert_eq!(still_standing(&picked, &known, &log), picked);
        let changed = log_with(vec![user("one"), Event::Started, said("first"), done(), user("two"), Event::Started, said("not that"), done()]);
        assert!(still_standing(&picked, &known, &changed).is_empty(), "the words changed under the pick: it is dropped, not sent");
        let gone = log_with(vec![user("one"), Event::Started, said("first"), done()]);
        assert!(still_standing(&picked, &known, &gone).is_empty(), "and so is a reply that the Thread no longer has");
    }

    #[test]
    fn the_list_keeps_the_newest_few() {
        let mut log = log_with(vec![user("go"), Event::Started]);
        let known = Known::of(&log);
        for n in 0..12 {
            log.apply(Event::Said { text: format!("reply {n}"), fresh: true });
            log.apply(Event::ToolBegan { id: format!("t{n}"), title: "Read".into(), kind: "read".into(), parent: None, agent: None, args: None });
        }
        log.apply(done());
        let fresh = known.fresh(&log, &HashSet::new());
        assert_eq!(fresh.len(), MOST_LISTED);
        assert_eq!(fresh.last().map(|reply| reply.words.as_str()), Some("reply 11"));
    }
}
