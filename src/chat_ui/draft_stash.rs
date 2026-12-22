//! A draft put aside with Control-S in the field of a Thread, whatever agent the Thread is of (the key began as Claude Code's own, `chat:stash`): the words, the chips in them, where the caret or
//! the selection stood, the files that stand with them and the pictures that were offered as their paths go into ONE slot and the field is empty, so that what has to be said first can be said.
//! The draft comes back into the field once that message is sent, or at Control-S on an empty field, as it was put aside. The slot has no control of its own and draws nothing: a person who put a
//! draft aside knows it. Its files can be more than a message carries (the files of messages that waited come into it past the most, `ChatView::attach_what_fits`): the field takes what it has room for and the
//! rest stays in the slot, to come at the next message that is sent, so that however many were put aside, every one reaches the field in its turn.
//!
//! Three things wait for words in a Thread and none of them is another's. The slot is the person's own draft. A message that the line lost after the field had let go of it waits in the pane's book
//! and comes back by the Up arrow in an empty field (`send_recovery`). A queued message or a goal that is being changed has the field to itself while it is (`edit_session`, `edit_apart`):
//! the key is not taken then and the slot stays as it is. What the field holds while the draft is aside is a message of its own: it goes with its own files and no file of the draft, and the draft
//! comes back after it, whole. A message that the line did not take stays in the field and the draft stays in the slot.
//!
//! The words in the slot are part of the Thread's saved draft too, in front of the words of the field, as what waits for the agent is (`with_held`): a window that closes finds them in the
//! field again, and the slot is not a place where words are lost. Where the files of both are more than a message carries, the draft comes back aside, whole, and the field has its own (`draft_front`).

use std::ops::Range;

use super::*;
use crate::scrollsave::SavedChip;

/// What is put aside: the words as they were in the field, the chips that stood in them (`prompt_chips::kept`), where the caret stood or what was selected, the files that went along and the
/// pictures that were offered as their paths (`path_offers`).
#[derive(Default, Clone)]
pub(super) struct Stash {
    pub(super) text: String,
    pub(super) chips: Vec<SavedChip>,
    pub(super) files: Vec<Attached>,
    /// Where the caret stood, or what was selected, as bytes of `text`.
    pub(super) selected: Range<usize>,
    pub(super) offers: Vec<String>,
}

/// What a Thread that is put back in its pane (a restart, a switch of agent, a new session that goes on from a summary) takes along of the draft that was put aside in it: the slot, as it is, or none.
/// It is a copy, read before the pane is let go of (`ChatView::carry_over`), so that a start that does not come leaves the slot of the Thread that stays where it was, and it is put in the new Thread's
/// slot as it is, whole (`ChatView::restore_after_restart`): the draft that a person put aside is not one of the messages that waited, and is not let go of with the Thread that held it.
#[derive(Clone, Default)]
pub(crate) struct PutAside(pub(super) Option<Stash>);

/// What Control-S does in the field of a Thread, from what the field and the slot hold.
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
    /// `more` goes in after what the slot holds, in a paragraph of its own: the older words come first, the chips of `more` stand as far on as those words went, a file or a picture that is
    /// there is not there twice, and the caret stands where the newer draft's did (as far on as the older words went), or where the older one's did when the newer has no words.
    pub(super) fn then(self, more: Stash) -> Stash {
        let Stash { mut text, mut chips, mut files, mut selected, mut offers } = self;
        if !text.trim().is_empty() && !more.text.trim().is_empty() {
            text.push_str("\n\n");
        }
        let shift = text.len();
        text.push_str(&more.text);
        chips.extend(more.chips.into_iter().map(|chip| SavedChip { start: chip.start + shift, end: chip.end + shift, ..chip }));
        if !more.text.trim().is_empty() {
            selected = more.selected.start + shift..more.selected.end + shift;
        }
        for file in more.files {
            if !files.iter().any(|kept| kept.path == file.path) {
                files.push(file);
            }
        }
        for path in more.offers {
            if !offers.contains(&path) {
                offers.push(path);
            }
        }
        Stash { text, chips, files, selected, offers }
    }
}

/// Whether the keymap has a command of someone else on the key of the stash where the keyboard is. `bind_keys_with` binds the key of the field after the keys of the table and of the person, and
/// in a place that is deeper than theirs, so it would win over a key that a person gave to a command of their own: they keep it, and the draft is not put aside by it. The keymap is asked as the
/// dispatch asks it, with the keys that the stash is bound to in the field (the ones that a swap of Control and Command made are those: the field's own handle is asked, as the window's
/// own list is of the place that was drawn last) and the places that the keyboard stands in.
fn another_holds_the_key(window: &Window, field: &FocusHandle, cx: &App) -> bool {
    let places = window.context_stack();
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    window.bindings_for_action_in(&crate::actions::StashDraft, field).iter().any(|ours| {
        let (found, _) = keymap.bindings_for_input(ours.keystrokes(), &places);
        found.iter().any(|other| !other.action().partial_eq(&crate::actions::StashDraft))
    })
}

impl ChatView {
    /// Control-S in the field: the draft is put aside, or, where the field is empty, brought back. Whether the key was taken. It is in the field of any Thread; it is not where there is nothing in
    /// the field and nothing aside, while a queued message or a goal is being changed in the field (the words are not a draft then), while a message is being edited where it stands, and where a
    /// person gave the key to a command of their own.
    pub(super) fn stash_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.terminal.read(cx).chat().is_none() || self.edit_session.is_some() || self.editing.is_some() || another_holds_the_key(window, &self.focus, cx) {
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

    /// What Undo and Redo of the field's chips keep (`detached`, `pasted`, `taken_paste`) belongs to the words that stood in the field, and is let go of when they leave it (`take_apart` does
    /// the same): a draft that goes aside takes its marks with it, and one that comes back is not given the marks of what was written meanwhile, so that no chip of one message is put back
    /// into the other.
    fn let_go_of_chip_marks(&mut self) {
        self.detached.clear();
        self.pasted = None;
        self.taken_paste = None;
    }

    /// What is in the field, with its chips, its files, its pictures and its caret, goes into the slot after what is there, and the field is empty. The keyboard stays in the field.
    fn stash_put(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, chips, selected) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), prompt_chips::kept(field.tokens(), 0), field.selected_range())
        };
        let aside = Stash { text, chips, files: std::mem::take(&mut self.files), selected, offers: std::mem::take(&mut self.path_offers) };
        self.let_go_of_chip_marks();
        self.offering = None;
        self.stash = Some(match self.stash.take() {
            Some(older) => older.then(aside),
            None => aside,
        });
        self.clear_field(window, cx);
        // The cards of files that are not there went aside with the draft: what a press on Send said of them is no word of this field (`draft_missing`).
        self.settle_refusals(cx);
        cx.notify();
    }

    /// What is in the slot comes back into the field, with its chips, its files, its pictures and its caret or selection as they stood. Where the keyboard is it stays. A file that is gone since is
    /// not put back as a chip of no size (the agent could not read it): it is told in the words that attaching a file that is gone has. The files past what a message carries stay in the slot
    /// (`stash_files_back`), so that none is let go of for want of room and the slot is empty only once every file has been in the field. Whether there was something to bring.
    pub(super) fn stash_bring(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Stash { text, chips, files, selected, offers }) = self.stash.take() else { return false };
        self.let_go_of_chip_marks();
        self.offering = None;
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt_chips::restored(&text, &chips), window, cx);
            input.set_selected_range(selected, cx);
        });
        self.empty = text.trim().is_empty();
        self.stash_files_back(files, cx);
        for path in offers {
            if self.path_offers.len() < MOST_FILES && !self.path_offers.contains(&path) {
                self.path_offers.push(path);
            }
        }
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// The files that were put aside join the files of the field in their order, each as it was (a chip of an `@` mention keeps its pill). What is gone since, or cannot be opened, is not put
    /// back and is told as attaching it would tell it (the first few by name, the rest counted). The files that the field has no room for (a message carries `MOST_FILES`, the elements their own
    /// most) are not let go of: they are told as attaching them would tell it, and they stay in the slot, in their order, with no words of their own (the words are in the field now), to come
    /// into the field once the message that is written is sent, as the rest of the draft did. A file that the field has already is one, and takes no second place. A file whose folder does not
    /// answer in a moment (`metadata_in_time`) is not known to be gone: it was attached once, and it comes back as it was put aside, so that a share that is away does not cost the draft its files.
    fn stash_files_back(&mut self, files: Vec<Attached>, cx: &mut Context<Self>) {
        let (mut said, mut more, mut no_room, mut no_room_elements) = (0, 0, 0, 0);
        // What the field has no room for waits here: the slot was taken for this transfer, so these files are in no other place until it is done.
        let mut left: Vec<Attached> = Vec::new();
        for file in files {
            if self.files.iter().any(|kept| kept.path == file.path) {
                continue;
            }
            let path = Path::new(&file.path);
            let gone = match metadata_in_time(path) {
                Ok(meta) if !meta.is_file() => continue,
                Ok(_) => std::fs::File::open(path).err(),
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => None,
                Err(error) => Some(error),
            };
            if let Some(error) = gone {
                if said < view_offers::REFUSALS_SAID {
                    said += 1;
                    let words = not_attached_words(&called_in_words(path), &crate::io_words::why_at(path, &error));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                } else {
                    more += 1;
                }
                continue;
            }
            if self.room_for(&file.path) {
                // It is there: no card of a file that was not is left standing for it (`draft_missing`).
                self.missing.forget(&file.path);
                self.files.push(file);
            } else {
                if crate::browser::annotate::is_file(&file.path, &crate::chat::context_dir()) {
                    no_room_elements += 1;
                } else {
                    no_room += 1;
                }
                left.push(file);
            }
        }
        if !left.is_empty() {
            let waits = Stash { files: left, ..Stash::default() };
            self.stash = Some(match self.stash.take() {
                Some(older) => older.then(waits),
                None => waits,
            });
        }
        if more > 0 {
            let words = tr_n!(more, "{shown} more file was not attached", "{shown} more files were not attached", shown = crate::diff::thousands(more));
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
        if no_room > 0 {
            let words = tr_n!(
                no_room,
                "{shown} file was not attached: a message can carry up to {most} files",
                "{shown} files were not attached: a message can carry up to {most} files",
                shown = crate::diff::thousands(no_room),
                most = MOST_FILES
            );
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
        if no_room_elements > 0 {
            let words = crate::browser::annotate::full_words();
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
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
