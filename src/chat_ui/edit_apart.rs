//! The draft that stood in the field when a queued message was taken back into it to be changed (`edit_session.rs`). The field of that session is the message's own: its words and its files, and what
//! the field holds is what is told to the agent when it is sent, so nothing of the draft can go along with the message and nothing of the message stays with the draft. What was written there
//! before, with its files, the chips in its words, where its caret stood and the pictures that were offered for it, is held here, whole, until the session is over, and then it comes back as it was:
//! after Send, as the message goes on, and after Cancel and Escape, as the message is put back where it stood. A file that both have is two files, one in each place, and taking it off one leaves
//! the other.
//!
//! A draft that was put aside with Control-S (`draft_stash`) is a third place and is not touched: it stays aside, and comes back after a send only where the field had no draft to give back.

use std::ops::Range;

use super::*;
use crate::scrollsave::SavedChip;

/// What stood in the field before the message came into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Apart {
    text: String,
    /// The chips that stood in the words (`prompt_chips::kept`), which come back as chips where their words are the same.
    chips: Vec<SavedChip>,
    /// Where the caret stood, or what was selected, as bytes of the words.
    selected: Range<usize>,
    files: Vec<Attached>,
    /// The pictures that were offered as their paths for this draft (`path_offers`).
    offers: Vec<String>,
}

impl Apart {
    /// Whether the draft had nothing in it: no words, no files and no pictures offered.
    pub(super) fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty() && self.offers.is_empty()
    }
}

impl ChatView {
    /// The draft is taken out of the field with its files and its offers and held apart, and the field is left to the message. What the field kept of the chips that were taken off it (Undo)
    /// belonged to the draft, and is let go of: it must not put a file of the draft into the message.
    pub(super) fn take_apart(&mut self, cx: &mut Context<Self>) -> Apart {
        let (text, chips, selected) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0), field.selected_range())
        };
        self.detached.clear();
        self.pasted = None;
        self.taken_paste = None;
        let apart = Apart { text, chips, selected, files: std::mem::take(&mut self.files), offers: std::mem::take(&mut self.path_offers) };
        // The cards of files that are not there went aside with the draft: what a press on Send said of them is no word of the field that holds the message now (`draft_missing`).
        self.settle_refusals(cx);
        apart
    }

    /// The draft comes back into the field, with its files, its chips and its caret as they were; what the field and its files held for the message is gone from it. Where the keyboard is it stays: the
    /// caret is put back, and the field is not given the keyboard.
    pub(super) fn bring_apart_back(&mut self, apart: Apart, window: &mut Window, cx: &mut Context<Self>) {
        let Apart { text, chips, selected, files, offers } = apart;
        self.files = files;
        self.path_offers = offers;
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt_chips::restored(&text, &chips), window, cx);
            input.set_selected_range(selected, cx);
        });
        self.empty = text.trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// The draft displaced by an edit is the last part of the saved prefix, after any stashed or waiting words.
    pub(super) fn save_apart_chips(&self, prefix: &str, chips: &mut Vec<SavedChip>) {
        let Some(apart) = self.edit_session.as_ref().and_then(|session| session.apart.as_ref()) else { return };
        if !apart.text.trim().is_empty()
            && let Some(before) = prefix.strip_suffix(&apart.text)
        {
            chips.extend(apart.chips.iter().map(|chip| SavedChip {
                start: before.len() + chip.start,
                end: before.len() + chip.end,
                ..chip.clone()
            }));
        }
    }

    /// The words and the files that the draft of this Thread is saved with while a message is being changed: what stood in the field before it came is in front of the message's own, in a paragraph of its
    /// own (`with_stash` does the same for a draft that is put aside), so that a window that closes in the middle of the change finds both in the field again and loses neither.
    pub(super) fn with_apart(&self, text: String, files: Vec<String>) -> (String, Vec<String>) {
        let Some(apart) = self.edit_session.as_ref().and_then(|session| session.apart.as_ref()) else { return (text, files) };
        let mut words: Vec<&str> = Vec::new();
        if !apart.text.trim().is_empty() {
            words.push(apart.text.as_str());
        }
        if !text.trim().is_empty() {
            words.push(text.as_str());
        }
        let mut all: Vec<String> = apart.files.iter().map(|file| file.path.clone()).collect();
        for path in files {
            if !all.contains(&path) {
                all.push(path);
            }
        }
        (words.join("\n\n"), all)
    }
}
