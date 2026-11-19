//! The window that a key took the picture of, as the field of a Thread takes it (b2604): ONE chip, `Window`, beside the picture that is attached, called by the app and the title of
//! the window (`Notes · Shopping list`). What the chip stands for is the file that goes along with the message: the words of `glimpse::Glimpse`, a text that the program that tells the
//! agent hands over as it does the words of any `@` mention, so that what the agent reads is what the chip says. The chip's x takes it off and the picture stays.
//!
//! What is decided (the name, what the chip says when it is rested on, what a file says for a card) is a plain function with a test; the window's side is `ChatView::add_window`, which the
//! window's hand-over of a capture calls (`workspace::send`).

use super::context::{Kind, Snapshot};
use super::*;
use crate::glimpse::Glimpse;

/// The most of a chip's file that is read for a card: its words are bounded (`glimpse::MOST_TEXT`), and a file that is longer than this is not one of ours.
const MOST_FILE: u64 = 64 * 1024;

/// What the chip says when it is rested on: the app, the title of the window, and how much of its text goes along.
pub(super) fn tip(glimpse: &Glimpse) -> String {
    let mut lines = vec![if glimpse.app.is_empty() { tr!("Window").to_string() } else { tr_f!("Window of {app}", app = glimpse.app) }];
    if !glimpse.title.is_empty() {
        lines.push(glimpse.title.clone());
    }
    if let Some(chars) = glimpse.text_chars() {
        lines.push(tr_n!(chars, "Its text goes along: {n} character", "Its text goes along: {n} characters"));
    }
    lines.join("\n")
}

/// What a chip says when it is rested on, from the words that go along: none where they are not a window's.
pub(super) fn tip_of(words: &str) -> Option<String> {
    Glimpse::read(words).map(|glimpse| tip(&glimpse))
}

/// What a card says for a window's file: its name and what it says when it is rested on.
type Said = Option<(String, String)>;

std::thread_local! {
    /// What the file of a window says for a card, by the file's path: a file is read once (as `review_chip` and `annotation_chip` read theirs), and a window is one thread.
    static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Said>> = Default::default();
}

/// The name that a chip is called by and what it says when it is rested on, from its file (a draft that was kept, a message that was sent). None where the file is not a window's.
pub fn sent_words(path: &str) -> Option<(String, String)> {
    if let Some(known) = KNOWN.with(|seen| seen.borrow().get(path).cloned()) {
        return known;
    }
    let read = read_file(path).and_then(|words| Glimpse::read(&words)).map(|glimpse| (name_of(&glimpse), tip(&glimpse)));
    KNOWN.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() >= 256 {
            seen.clear();
        }
        seen.insert(path.to_string(), read.clone());
    });
    read
}

/// The words of a file, bounded: the first `MOST_FILE` bytes, and none where it is not text.
fn read_file(path: &str) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MOST_FILE).read_to_end(&mut bytes).ok()?;
    String::from_utf8(bytes).ok()
}

/// What the chip is called: the label of the window, or the kind where the window has neither an app nor a title.
fn name_of(glimpse: &Glimpse) -> String {
    let label = glimpse.label();
    if label.is_empty() { Kind::Window.title().to_string() } else { label }
}

impl ChatView {
    /// Whether the window can be a chip here: the box that edits an earlier message has the words of one message and no chips of its own, and a Thread on another computer cannot read
    /// a file of this one (the picture is put there as a path, as it is for a terminal).
    pub fn takes_window(&self) -> bool {
        self.local && self.editing.is_none()
    }

    /// The window that a key took the picture of goes along with the message as ONE chip, `Window`, and the file under it is what the agent reads of it. Nothing is said to the agent: it
    /// is told when the message is sent. False where it cannot be a chip (see `takes_window`), or where the file could not be kept or the message has all the files it takes (a line says so).
    pub fn add_window(&mut self, glimpse: &Glimpse, cx: &mut Context<Self>) -> bool {
        if !self.takes_window() {
            return false;
        }
        let snapshot = Snapshot { kind: Kind::Window, label: name_of(glimpse), text: glimpse.words() };
        let kept = self.keep_context(snapshot, cx);
        cx.notify();
        kept
    }

    /// The chips of the field, each as `kind: name`, for a test to read.
    #[cfg(test)]
    pub fn chips(&self) -> Vec<String> {
        self.files.iter().filter_map(|file| file.pill.as_ref()).map(|pill| format!("{}: {}", pill.kind.word(), pill.label)).collect()
    }
}

#[cfg(test)]
mod tests;
