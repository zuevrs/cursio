//! Words that the Markdown library fails on are set as they were written, and are never given to it.
//!
//! The library that reads Markdown for the text view (`markdown` 1.0.0) does not answer `Err` for every text: for some it panics on an assertion that the container it closes is the one it
//! opened (a list item that holds a code fence, a block of HTML or a formula that nothing closes, with an item of the other kind of list after it; a line of dashes under a line of dashes
//! under a word; a table with a bullet or a quotation right after it). The view reads a short text in the window's own thread, and a long one or one that is being added to in a thread of
//! the executor, and a panic in either takes the whole program with it: GPUI has no way to take one. The words that come to the view are other people's (an answer, a plan, a note, a file
//! of the project), so none of them may be able to do that. What the library would fail on is found here by reading it once with the panic taken, and it is set as plain lines in its
//! place (`as_said`: every mark of Markdown escaped), which shows every word and every line as it was written, only not as Markdown.

use gpui_kit::SharedString;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::panic::AssertUnwindSafe;

/// How many verdicts are kept: the texts of the views on the screen, and a good few more.
const MOST_KEPT: usize = 256;

thread_local! {
    /// What `verdict` found for a text, by its length and its hash: none where the library reads it, and the words to give in its place where it does not. A text is read once, and not at each frame.
    static KEPT: RefCell<HashMap<(usize, u64), Option<SharedString>>> = RefCell::new(HashMap::new());
}

/// Whether a text can hold a block that the library may fail on: it has a line that begins with anything but a letter (a mark, a digit, a space, a tab, a quotation, a fence) or a pipe
/// anywhere (a table). Lines that all begin with a letter are paragraphs, which open no container and no block, and which the library has not been seen to fail on.
fn may_fail(text: &str) -> bool {
    text.contains('|') || text.split(['\n', '\r']).any(|line| line.chars().next().is_some_and(|first| !first.is_alphabetic()))
}

/// Whether the library reads `text` without a panic, as the text view reads it: with the formulas of the Thread, and then the words of each formula that nothing draws once more without
/// them, as the view does for a formula that it keeps as words.
fn reads(text: &str) -> bool {
    crate::window_log::catch_quietly(AssertUnwindSafe(|| {
        let mut options = ParseOptions::gfm();
        options.constructs.math_text = true;
        options.constructs.math_flow = true;
        let Ok(tree) = to_mdast(text, &options) else { return };
        let prose = ParseOptions::gfm();
        let mut open = vec![&tree];
        while let Some(node) = open.pop() {
            if matches!(node, Node::InlineMath(_))
                && let Some(words) = node.position().and_then(|at| text.get(at.start.offset..at.end.offset))
            {
                let _ = to_mdast(words, &prose);
            }
            open.extend(node.children().into_iter().flatten());
        }
    }))
    .is_ok()
}

/// What is given to the library in place of `text`: none where it reads `text`, and `text` as plain lines where it would panic on it. A text is read at most once in a while (`KEPT`).
fn verdict(text: &str) -> Option<SharedString> {
    if !may_fail(text) {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    let key = (text.len(), hasher.finish());
    if let Some(kept) = KEPT.with(|kept| kept.borrow().get(&key).cloned()) {
        return kept;
    }
    // A lone carriage return ends a line for the library, so every line end is the same one before the lines are set.
    let made = (!reads(text)).then(|| SharedString::from(crate::controls::as_said(&text.replace("\r\n", "\n").replace('\r', "\n"))));
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        if kept.len() >= MOST_KEPT {
            kept.clear();
        }
        kept.insert(key, made.clone());
    });
    made
}

/// The words to give the library in place of `text`: none where it reads `text`, and `text` set as plain lines where it would panic.
pub(crate) fn instead(text: &str) -> Option<String> {
    verdict(text).map(|words| words.to_string())
}

/// `instead` for words that are held as a `SharedString`: the very words where the library reads them, and the same new string at each frame where it does not (a view that is given a
/// string that is not the one it had reads it again).
pub(crate) fn shared(words: SharedString) -> SharedString {
    verdict(&words).unwrap_or(words)
}

#[cfg(test)]
mod tests;
