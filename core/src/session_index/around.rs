//! The messages that stand next to a hit, for the preview that the one search shows under the row that is lit: what was said just before the message that was found and just after it, in
//! the same Thread. They are read from the index in memory and from nothing else, so the preview needs no file, no agent and no wait, and it can only say what the search itself could have
//! found: the words of the person and of the agent, never what a tool printed, never what was thought, never what was added in front of a message (`said_in` keeps none of those).
//!
//! A preview is made for one hit and no other. Where the Thread is not in this index as the hit saw it (the file changed, the Thread is gone) or this window may not look through it
//! any more (`Scope::allows`: another account is in use, the project was taken out of the lists), there is no preview, and not a preview of something else.

use super::*;

/// How many letters of a neighbouring message the preview keeps: a line or two of the card, and a whole file that was pasted into a message is not what a preview is for.
const LETTERS: usize = 240;

/// A message that stands next to the one that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Near {
    pub who: Who,
    /// When it was said, in seconds, where its line says; none where it does not (`Said::at`).
    pub said_at: Option<u64>,
    /// What was said, on one line and cut.
    pub text: String,
}

/// What stands before the found message (the oldest first, so that the last is the one next to it), the found message itself as it begins, and what stands after it (the nearest first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Around {
    pub before: Vec<Near>,
    pub found: Near,
    pub after: Vec<Near>,
}

impl Around {
    /// Nothing stands next to the found message: it is the one message of its Thread.
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.after.is_empty()
    }
}

/// The words of a message on one line: every run of white space (a new line among them) is one space, and what is longer than `LETTERS` is cut at whole letters with an ellipsis.
fn on_one_line(text: &str) -> String {
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        if line.len() > LETTERS * 4 {
            break;
        }
    }
    let head = graphemes::head(&line, LETTERS);
    if head.len() < line.len() { format!("{}\u{2026}", head.trim_end()) } else { line }
}

impl Index {
    /// The `each` messages before the message of `hit` and the `each` after it, when the hit is of a Thread that this index still holds as the hit saw it and that `scope` lets through. None
    /// otherwise: the Thread was written to since (its size or its time are not what the hit saw), or is not here, or the message at that place is not the one the hit says, or this window
    /// may not look through it now.
    pub fn around(&self, hit: &Hit, scope: Option<&Scope>, each: usize) -> Option<Around> {
        let record = self.records.iter().find(|record| record.product == hit.product && record.id == hit.id)?;
        if record.file != hit.file || (record.len, record.stamp) != hit.seen || scope.is_some_and(|scope| !scope.allows(record)) {
            return None;
        }
        if record.messages.get(hit.place).is_none_or(|said| said.who != hit.who || anchor_of(&said.text) != hit.anchor) {
            return None;
        }
        let near = |said: &Said| Near { who: said.who, said_at: said.at.map(|at| u64::from(at.get())), text: on_one_line(&said.text) };
        let from = hit.place.saturating_sub(each);
        let after_to = (hit.place + 1 + each).min(record.messages.len());
        Some(Around {
            before: record.messages[from..hit.place].iter().map(near).collect(),
            found: near(&record.messages[hit.place]),
            after: record.messages[hit.place + 1..after_to].iter().map(near).collect(),
        })
    }

    /// How many messages before the one of `hit`, in its Thread, begin as it does (`anchor_of`) and say its words: which of the messages that were said the same way is the one that was found, for the
    /// Thread to take the person to that one and not to another that says it too. None where the Thread is not held as the hit saw it.
    pub fn occurrence(&self, hit: &Hit) -> Option<usize> {
        let record = self.records.iter().find(|record| record.product == hit.product && record.id == hit.id)?;
        if record.file != hit.file || (record.len, record.stamp) != hit.seen {
            return None;
        }
        let said = record.messages.get(hit.place)?;
        if said.who != hit.who || anchor_of(&said.text) != hit.anchor {
            return None;
        }
        Some(record.messages[..hit.place].iter().filter(|earlier| anchor_of(&earlier.text) == hit.anchor && hit.words.say(&earlier.text)).count())
    }
}
