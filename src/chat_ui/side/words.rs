//! What a failed side says to a person (`fix174`, t5). A side that could not be made used to show what the agent's program wrote: «No session:
//! Invalid entry ID for forking: 01a19dcf-67d4-73f2-8379-f6fc06616d7e.», which is a word of omp's protocol and an id, and tells a person nothing
//! of what happened or what can be done. A failure that Cursio knows is now ONE plain sentence that says what could not be done and what can be
//! (try again after the Thread's next message), with the agent's own words one press away behind `Details`: they are what a person copies to look a
//! failure up. A failure that is not in the table is said as it was said (the first letter a capital and a full stop, `phase::sentence`), with
//! nothing behind `Details`.
//!
//! The table is `known`: the words of the agent's own text that tell the failure, the first that fits is the one, and each is a row of
//! `words_tests.rs`. A new way for a side to fail is a new row in both. What `Phase::Failed` holds stays the agent's own text, so that a script, a
//! test and the `Details` read what it said; only what is drawn is the sentence.

use super::phase::sentence;

/// What the card says of a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    /// One plain sentence: what could not be done, and what can be.
    pub line: String,
    /// The agent's own words, as it said them, when the sentence is not them; empty when the sentence is all there is.
    pub details: String,
}

/// The failures that a side is told in a sentence of Cursio's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Known {
    /// The copy of the Thread's session that a fork is made from could not be made, or the agent would not go to it; and the word of omp's protocol for
    /// a session id given as the id of a message (`Invalid entry ID for forking`).
    Copy,
    /// The agent has no session by that id.
    Find,
    /// The agent has no way of its own to only read, so a side of it is never run.
    NoWay,
    /// The session could not be opened for the side, and no row knows why.
    Open,
}

impl Known {
    fn line(self, who: &str) -> String {
        let who = who.trim();
        let who = if who.is_empty() { tr!("The agent") } else { who };
        match self {
            Known::Copy => tr_f!("{who} could not copy this Thread. Try again after its next message.", who = who),
            Known::Find => tr_f!("{who} could not find the session of this Thread. Try again after its next message.", who = who),
            Known::NoWay => tr_f!("{who} cannot be asked on the side: it has no way to only read.", who = who),
            Known::Open => tr_f!("{who} could not open a session for this side. Try again after its next message.", who = who),
        }
    }
}

/// Which known failure `raw`, the text that the agent or the engine gave, is, if any. The case of the words does not matter.
fn known(raw: &str) -> Option<Known> {
    let low = raw.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    if has(&["invalid entry id", "could not copy the session", "could not go to the copy"]) {
        return Some(Known::Copy);
    }
    if has(&["cannot be asked on the side"]) {
        return Some(Known::NoWay);
    }
    if low.contains("session") && has(&["not found", "no such", "does not exist", "doesn't exist", "unknown session"]) {
        return Some(Known::Find);
    }
    // The engine words every failure to open the session `no session: ...`; one that no row above knows is still about the session.
    low.trim_start().starts_with("no session").then_some(Known::Open)
}

/// What `raw`, the reason that a side failed for, is to a person, and `who` is the agent as the Thread names it.
pub(crate) fn said(who: &str, raw: &str) -> Said {
    match known(raw) {
        Some(failure) => Said { line: failure.line(who), details: raw.trim().to_string() },
        None => Said { line: sentence(raw), details: String::new() },
    }
}

/// The same for the line of the window (`WorkspaceEvent::Tell`): a reason that is a failure of the table is the sentence, in the place of the words
/// of the program, and every other reason is as it was (the reasons that a Thread gives for having no side to offer, `Why::words`, are plain
/// already).
pub(crate) fn in_a_toast(who: &str, why: &str) -> String {
    match known(why) {
        Some(failure) => failure.line(who),
        None => why.to_string(),
    }
}
