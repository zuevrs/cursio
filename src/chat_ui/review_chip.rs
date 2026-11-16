//! The comments that were put on lines of a change (`workspace::peek`), as the field of a Thread takes them (b2077, N22): ONE chip, `Review`, over
//! `3 comments · 2 files`, and the same chip in the message once it is sent. What the chip stands for is the file that goes along with the message: the
//! very words that `diff::review_for_agent` wrote, which were put in the field as text before. The program that tells the agent reads the file back and
//! puts it in ONE text block after the person's own words (`acp::engine`, `prompt_of`), so that what the agent reads is the same whatever the chip says;
//! what the chip says when it is rested on is each comment: `file:line`, the side of the change, and the person's words.
//!
//! What is decided (the words under the name, the list of comments) is a plain function with a test; the window's side is `ChatView::add_review`, which the
//! window's hand-over of a review calls (`workspace::send`).

use super::context::{Kind, Snapshot};
use super::*;
use crate::diff::{self, Reading};

/// The most comments that the list of a chip names; the rest are told as a number.
const MOST_LISTED: usize = 12;
/// The most characters of a person's words in that list: the words of a comment may be a paragraph and the list is read at a glance.
const MOST_WORDS: usize = 90;

/// What stands under the chip's name: how many comments, in how many files.
pub(super) fn under(reading: &Reading) -> String {
    format!("{} \u{b7} {}", tr_n!(reading.total(), "{n} comment", "{n} comments"), tr_n!(reading.files(), "{n} file", "{n} files"))
}

/// One comment of the list: `src/diff.rs:118 · R · Use the constant here.`. `R` says that the number is a line of the file as it is now (the right side
/// of the change) and `L` one of the file as it was (the left); where the words give no number there is none.
fn row(told: &diff::Told) -> String {
    let place = match told.number {
        Some(number) => format!("{}:{number} \u{b7} {}", told.path, if told.old { "L" } else { "R" }),
        None => told.path.clone(),
    };
    let said = crate::graphemes::head(&told.said, MOST_WORDS);
    let cut = if said.len() < told.said.len() { "\u{2026}" } else { "" };
    format!("{place} \u{b7} {said}{cut}")
}

/// What the chip says when it is rested on: how many comments the review has, on the changes that are not committed, and each of them as a row.
pub(super) fn tip(reading: &Reading) -> String {
    let mut lines = vec![tr_n!(reading.total(), "{n} review comment on the uncommitted changes", "{n} review comments on the uncommitted changes")];
    lines.extend(reading.told.iter().take(MOST_LISTED).map(row));
    let left = reading.total().saturating_sub(MOST_LISTED.min(reading.told.len()));
    if left > 0 {
        lines.push(tr_n!(left, "\u{2026} and {n} more", "\u{2026} and {n} more"));
    }
    lines.join("\n")
}

/// What a chip says when it is rested on, from the words that go along: none where they are not a review's.
pub(super) fn tip_of(words: &str) -> Option<String> {
    diff::read_review(words).map(|reading| tip(&reading))
}

/// What a card says for a review's file: what it says when it is rested on, and what stands under its name.
type Said = Option<(String, String)>;

std::thread_local! {
    /// What the file of a review says for a card, by the file's path: a file is read once (as `annotation_chip` and `thread_refs` read theirs), and a
    /// window is one thread.
    static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Said>> = Default::default();
}

/// What the card of a review says when it is drawn from its file (a draft that was kept, a message that was sent): what it says when it is rested on,
/// and what stands under its name. None where the file is not a review's.
pub fn sent_words(path: &str) -> Option<(String, String)> {
    if let Some(known) = KNOWN.with(|seen| seen.borrow().get(path).cloned()) {
        return known;
    }
    let read = diff::read_review_file(path).map(|reading| (tip(&reading), under(&reading)));
    KNOWN.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() >= 256 {
            seen.clear();
        }
        seen.insert(path.to_string(), read.clone());
    });
    read
}

impl ChatView {
    /// Whether the comments of a review can be a chip here: the box that edits an earlier message has the words of one message and no chips of its own,
    /// and a Thread on another computer cannot read a file of this one (the words are put in its field as text, as they always were).
    pub fn takes_review(&self) -> bool {
        self.local && self.editing.is_none()
    }

    /// The comments of a review go along with the message as ONE chip, `Review`, and the file under it is the words that tell them to the agent. Nothing
    /// is said to the agent: it is told when the message is sent. False where they cannot be a chip (see `takes_review`), where the words are no
    /// review's, or where the file could not be kept or the message has all the files it takes (a line says so): the caller then puts the words in
    /// the field as text.
    pub fn add_review(&mut self, words: &str, cx: &mut Context<Self>) -> bool {
        if !self.takes_review() || diff::read_review(words).is_none() {
            return false;
        }
        let snapshot = Snapshot { kind: Kind::Review, label: Kind::Review.title().to_string(), text: words.to_string() };
        let kept = self.keep_context(snapshot, cx);
        cx.notify();
        kept
    }
}

#[cfg(test)]
mod tests;
