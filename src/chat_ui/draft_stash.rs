//! A draft put aside with Control-S in the field of a Thread of Claude Code (the stash key of its own screen): the words, the chips in them and the files that stand with them go into ONE
//! slot and the field is empty, so that what has to be said first can be said. The draft comes back into the field once that message is sent, or at Control-S on an empty field. The slot
//! has no control of its own and draws nothing: a person who put a draft aside knows it.
//!
//! The words in the slot are part of the Thread's saved draft too, in front of the words of the field, as what waits for the agent is (`with_held`): a window that closes finds them in the
//! field again, and the slot is not a place where words are lost.

use super::*;
use crate::scrollsave::SavedChip;
use crate::vendors::VendorId;

/// What is put aside: the words as they were in the field, the chips that stood in them (`prompt_chips::kept`) and the files that went along.
pub(super) struct Stash {
    pub(super) text: String,
    pub(super) chips: Vec<SavedChip>,
    pub(super) files: Vec<Attached>,
}

/// What Control-S does in the field of a Thread of Claude Code, from what the field and the slot hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// What is in the field goes to the slot, after what is there already, and the field is emptied.
    Put,
    /// The field is empty and the slot is not: what is in the slot comes back.
    Bring,
    /// Nothing is in the field and nothing is in the slot: the key is not taken.
    Nothing,
}

/// The step that Control-S is, where `drafted` is whether the field has words or files and `stashed` whether the slot has a draft.
pub(super) fn step(drafted: bool, stashed: bool) -> Step {
    match (drafted, stashed) {
        (true, _) => Step::Put,
        (false, true) => Step::Bring,
        (false, false) => Step::Nothing,
    }
}

impl Stash {
    /// `more` goes in after what the slot holds, in a paragraph of its own: the older words come first, the chips of `more` stand as far on as those words went, and a file that is there is
    /// not there twice.
    pub(super) fn then(self, more: Stash) -> Stash {
        let Stash { mut text, mut chips, mut files } = self;
        if !text.trim().is_empty() && !more.text.trim().is_empty() {
            text.push_str("\n\n");
        }
        let shift = text.len();
        text.push_str(&more.text);
        chips.extend(more.chips.into_iter().map(|chip| SavedChip { start: chip.start + shift, end: chip.end + shift, ..chip }));
        for file in more.files {
            if !files.iter().any(|kept| kept.path == file.path) {
                files.push(file);
            }
        }
        Stash { text, chips, files }
    }
}

impl ChatView {
    /// Whether the agent of this Thread is Claude Code: the key is its own, and the Thread of another agent leaves Control-S to the window.
    fn is_claude_thread(&self, cx: &App) -> bool {
        let term = self.terminal.read(cx);
        term.chat().and_then(|log| live_line::card_of(log, term.chat_command())).is_some_and(|card| card.id == VendorId::Claude)
    }

    /// Control-S in the field: the draft is put aside, or, where the field is empty, brought back. Whether the key was taken: it is not in the Thread of another agent, where there is nothing
    /// in the field and nothing aside, while a queued message or a goal is being changed in the field (the words are not a draft then), and while a message is being edited where it stands.
    pub(super) fn stash_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.is_claude_thread(cx) || self.edit_session.is_some() || self.editing.is_some() {
            return false;
        }
        let drafted = !self.composer.read(cx).value().trim().is_empty() || !self.files.is_empty();
        match step(drafted, self.stash.is_some()) {
            Step::Nothing => return false,
            Step::Put => self.stash_put(window, cx),
            Step::Bring => {
                self.stash_bring(window, cx);
            }
        }
        true
    }

    /// What is in the field, with its chips and its files, goes into the slot after what is there, and the field is empty.
    fn stash_put(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, chips) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0))
        };
        let aside = Stash { text, chips, files: std::mem::take(&mut self.files) };
        self.path_offers.clear();
        self.stash = Some(match self.stash.take() {
            Some(older) => older.then(aside),
            None => aside,
        });
        self.clear_field(window, cx);
        cx.notify();
    }

    /// What is in the slot comes back into the field, with its chips and its files, the caret at the end of the words. Where the keyboard is it stays. Whether there was something to bring.
    pub(super) fn stash_bring(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Stash { text, chips, files }) = self.stash.take() else { return false };
        self.composer.update(cx, |input, cx| input.set_value(prompt_chips::restored(&text, &chips), window, cx));
        self.caret_to_end_quietly(&text, window, cx);
        self.empty = text.trim().is_empty();
        self.files.extend(files);
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// The words that the draft of this Thread is saved with while a draft is put aside: what is in the slot comes first, in a paragraph of its own, then what is in the field, and the files
    /// of both (`with_held` does the same for what waits for the agent).
    pub(super) fn with_stash(&self, text: String, files: Vec<String>) -> (String, Vec<String>) {
        let Some(stash) = &self.stash else { return (text, files) };
        let mut words: Vec<&str> = Vec::new();
        if !stash.text.trim().is_empty() {
            words.push(stash.text.as_str());
        }
        if !text.trim().is_empty() {
            words.push(text.as_str());
        }
        let mut all: Vec<String> = stash.files.iter().map(|file| file.path.clone()).collect();
        for path in files {
            if !all.contains(&path) {
                all.push(path);
            }
        }
        (words.join("\n\n"), all)
    }
}
