//! An element that was picked on a page with the Annotate button of the browser, as the field of a Thread takes it: ONE chip for each element,
//! `Annotation 1`, `Annotation 2`, numbered after the annotations that the field has already. What a chip stands for is the file that goes
//! along with the message: the element as `browser::annotate` read it (every field of it bounded) written as JSON, which the program that tells
//! the agent reads back and puts in ONE block of data after the person's words (`acp::engine`, `prompt_of`), under the same numbers.
//!
//! The chip is a card as the ones of an attached file and of an `@` mention are (`files_row`): its x takes it off, and what it says when it is
//! rested on is the element, its size and the first lines of its HTML. Elements are not files of the project, so they do not count among the
//! `MOST_FILES` that a message holds (`plain_files`); they have their own most, `annotate::MOST_PICKS`.
//!
//! What is decided (the tip, what the file of a sent message says, the number of the next chip) is a plain function with a test; the window's
//! side is `ChatView::add_annotation`, which the browser calls.

use super::context::{Kind, Snapshot};
use super::*;
use crate::browser::annotate::{self, Annotation};

/// What a chip says when it is rested on, from the words of its file.
pub(super) fn tip(words: &str) -> Option<String> {
    Annotation::from_file_text(words).map(|annotation| annotate::tip_of(&annotation))
}

/// The number that the next chip is given, when the chips of the field have `held`: one more than the greatest, so that a number that was
/// given is never given to another element while the first is in the field (the agent reads the number that the person sees), and the
/// numbers start again from 1 when the field is empty.
pub(super) fn next_number(held: &[u32]) -> u32 {
    held.iter().max().map_or(1, |most| most.saturating_add(1))
}

/// What a card says for a file: its name with its number, and what it said when it was rested on (none where the file is not one of ours).
type Said = Option<(String, Option<String>)>;

std::thread_local! {
    /// What the file of an annotation says for a card, by the file's path: a file is read once (as `thread_refs` reads the blocks of its own),
    /// and a window is one thread.
    static KNOWN: std::cell::RefCell<std::collections::HashMap<String, Said>> = Default::default();
}

/// What the card of an annotation says when it is drawn from its file (a draft that was kept, a message that was sent): its name with its
/// number, and what it said when it was rested on. None where the file is not one that this window made.
pub fn sent_words(path: &str) -> Option<(String, Option<String>)> {
    if let Some(known) = KNOWN.with(|seen| seen.borrow().get(path).cloned()) {
        return known;
    }
    let read = annotate::read_file(path).map(|annotation| (annotation.label(), Some(annotate::tip_of(&annotation))));
    KNOWN.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() >= 256 {
            seen.clear();
        }
        seen.insert(path.to_string(), read.clone());
    });
    read
}

/// The number that the chip of `file` is called by: from its pill while the field has it, from its file for a draft that was kept.
fn number_of(file: &Attached) -> Option<u32> {
    let label = match &file.pill {
        Some(pill) => Some(pill.label.clone()),
        None => sent_words(&file.path).map(|(label, _)| label),
    };
    label.and_then(|label| annotate::number_of_label(&label))
}

impl ChatView {
    /// The files of the field that are elements: they are not counted among the files of the project that go along with a message.
    pub(super) fn annotation_files(&self) -> impl Iterator<Item = &Attached> {
        let dir = context_dir();
        self.files.iter().filter(move |file| annotate::is_file(&file.path, &dir))
    }

    /// How many files of the field are the project's own: the ones that `MOST_FILES` counts. The card of a file that is not there is none of them: nothing goes along for it, and the files that are
    /// there do not wait for it (`draft_missing`).
    pub(super) fn plain_files(&self) -> usize {
        let dir = context_dir();
        self.files.iter().filter(|file| !annotate::is_file(&file.path, &dir) && !self.is_missing(&file.path)).count()
    }

    /// Whether the field has room for one more file, which is `path`: the files of the project are counted against `MOST_FILES`, and the
    /// elements, which are not files of the project, against `annotate::MOST_PICKS`.
    pub(super) fn room_for(&self, path: &str) -> bool {
        if annotate::is_file(path, &context_dir()) { annotate::room(self.annotation_files().count()) } else { self.plain_files() < MOST_FILES }
    }

    /// The numbers of the annotation chips that stand in the field, the least first (what the browser keeps its outlines by).
    pub fn annotation_numbers(&self) -> Vec<u32> {
        let mut numbers: Vec<u32> = self.annotation_files().filter_map(number_of).collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }

    /// Whether the field holds an element that the Browser's page gave it: one picked with Select an element (`Annotation N`) or one inspected (a chip named by the element). What is said while the
    /// keyboard is in the Browser is a comment on what was pointed at, so a Thread that holds one is where those words go (`Workspace::browser_note_for`).
    pub fn holds_browser_pick(&self) -> bool {
        let dir = context_dir();
        self.files.iter().any(|file| annotate::is_file(&file.path, &dir) || super::context::kind_of_file(&file.path, &dir) == Some(Kind::Element))
    }

    /// Whether an element may be added now, and when it may not, why, in the words that the browser says in its foot. The box that edits an
    /// earlier message has the words of one message and no chips of its own; a Thread on another computer cannot read a file of this one; and
    /// a message holds `annotate::MOST_PICKS` elements.
    pub fn takes_annotation(&self) -> Result<(), String> {
        if self.editing.is_some() {
            return Err(tr!("Finish editing the message first, then pick an element").to_string());
        }
        if !self.local {
            return Err(tr!("This Thread runs on another computer, which cannot read an element picked here").to_string());
        }
        if !annotate::room(self.annotation_files().count()) {
            return Err(annotate::full_words());
        }
        Ok(())
    }

    /// An element that was picked on a page goes along with the message as a chip, `Annotation N` with the next number, and the file under the
    /// chip is the element, bounded again. Nothing is said to the agent: it is told when the message is sent. The chip's number is what comes
    /// back, which the browser draws on the element's outline; the refusal is what the browser says (see `takes_annotation`).
    pub fn add_annotation(&mut self, annotation: &Annotation, cx: &mut Context<Self>) -> Result<u32, String> {
        self.takes_annotation()?;
        let n = next_number(&self.annotation_numbers());
        let numbered = Annotation { n, ..annotation.clone() }.bounded();
        let snapshot = Snapshot { kind: Kind::Annotation, label: numbered.label(), text: numbered.file_text() };
        if !self.keep_context(snapshot, cx) {
            return Err(tr!("The element could not be kept for the message").to_string());
        }
        cx.notify();
        Ok(n)
    }
}

#[cfg(all(test, unix))]
impl ChatView {
    /// The chip `Annotation N` taken off, as its x does it: the tests of the browser's window have no hand to press the x with. Only those tests call it, and they are for a Unix (they
    /// hold a socket of a Unix for the page's side), so it is built where they are.
    pub fn take_off_annotation(&mut self, n: u32, cx: &mut Context<Self>) {
        let dir = context_dir();
        if let Some(at) = self.files.iter().position(|file| annotate::is_file(&file.path, &dir) && number_of(file) == Some(n)) {
            self.detach(at, cx);
        }
    }
}

#[cfg(test)]
mod tests;
