//! A file that a draft names and that is not there when the draft comes back. A draft keeps the paths of its files and no more, and a file that was gone when the draft was read again was let go of: the
//! next save wrote the draft without it, and the message that came of that went without a file that its writer had put on it, with no word of it. The system tidies its temporary folder, where the
//! words of a quote of a Terminal and of a pasted text are kept, so a restart is when a chip of that kind goes.
//!
//! The chip stays in the field now, in its place, as a card that says it is not there (`missing_card`), and the draft keeps its path, so that a second restart finds it too. The words and the
//! other files come back whole. It is taken off as any card is (its x, or a press on it), and a file that is back is attached over it where it stood (`replace_missing`): one that is picked or dropped
//! again, and the words of a quote or a mention that are kept again under the same name (`keep_context_as`). A message does not go while
//! one is in the field (`refuses_missing`): it says which file is not there and the field stays as it was. The card takes no room of the message (`plain_files`): the files that are there never
//! wait for one that is not.

use super::*;

/// The paths of the files of the field that were not there when the draft came back, and have not come back or been taken off since.
#[derive(Default)]
pub(super) struct Missing(Vec<String>);

impl Missing {
    /// Whether the chip of `path` stands for a file that is not there.
    pub(super) fn has(&self, path: &str) -> bool {
        self.0.iter().any(|kept| kept == path)
    }

    fn add(&mut self, path: &str) {
        if !self.has(path) {
            self.0.push(path.to_string());
        }
    }

    /// The chip of `path` is no chip of a file that is not there any more: it was taken off, or the file is back.
    pub(super) fn forget(&mut self, path: &str) {
        self.0.retain(|kept| kept != path);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What a file that is not there is called where it is spoken of: its name, and for the words of a quote or a pasted text, which are in a file that is called by a number, what it was (`The excerpt`).
fn called_missing(path: &str) -> String {
    match context::kind_of_file(path, &context_dir()) {
        Some(kind) => kind.lead(),
        None => called_in_words(Path::new(path)),
    }
}

/// What is said of a file that is not there, as its card says it when it is rested on: `report.txt is not there`.
pub(super) fn missing_words(path: &str) -> String {
    tr_f!("{name} is not there", name = called_missing(path))
}

/// What a message that does not go says of a file that is not there: which it is, and what to do now (its card comes off, or the file is attached again).
pub(super) fn refusal_words(path: &str) -> String {
    crate::io_words::with_next(&missing_words(path), tr!("Take its card off, or attach the file again"))
}

/// The card of a file that is not there: its name as every card has it, and under it the word that says so, on the picture of its kind in the tone of a warning. It weighs nothing, as there is
/// nothing to weigh. Its press and its x are the card's own and the caller's: they take it off.
pub(super) fn missing_card(path: &str, id: (&'static str, usize), theme: Theme) -> Attachment {
    let (name, icon) = match context::kind_of_file(path, &context_dir()) {
        Some(kind) => (kind.title().to_string(), kind.icon()),
        None => (media_row::name_on_chip(path, None), crate::files_list::icon_of(path, false, false)),
    };
    let media = AttachmentMedia::new().child(glyph(icon, crate::controls::ICON, theme.warn));
    cards::attachment_card(name, missing_words(path), media, tr!("Not found").to_string(), None, None, id, theme)
}

impl ChatView {
    /// A file that the draft names and that is not there is put in the field as the chip that it was, with no size, and is told apart from the files that are there (`is_missing`). It is
    /// no file of the project that the message carries (`plain_files`), so it takes no room that a file that is there needs. Whether it is in the field already is looked at first.
    pub(super) fn keep_missing(&mut self, path: String) {
        if self.files.iter().any(|file| file.path == path) {
            return;
        }
        self.missing.add(&path);
        self.files.push(Attached { path, size: 0, lines: None, pill: None });
    }

    /// Whether the chip of `path` is the card of a file that is not there.
    pub(super) fn is_missing(&self, path: &str) -> bool {
        self.missing.has(path)
    }

    /// The chip of a file that is not there becomes the file, in the place it stood, with the size and the lines that the file has now. Whether `path` was such a chip.
    pub(super) fn replace_missing(&mut self, path: &str, size: u64, lines: Option<usize>) -> bool {
        if !self.missing.has(path) {
            return false;
        }
        let Some(file) = self.files.iter_mut().find(|file| file.path == path) else { return false };
        (file.size, file.lines) = (size, lines);
        self.missing.forget(path);
        true
    }

    /// What a message that does not go says of the first file of the field that is not there, or none where every file is.
    pub(super) fn first_refusal(&self) -> Option<String> {
        self.files.iter().find(|file| self.missing.has(&file.path)).map(|file| refusal_words(&file.path))
    }

    /// Whether the message of the field does not go, because a file that it names is not there. The disk is asked again, for all of them in one question (`draft_weights`): a folder that did not
    /// answer when the draft came back may have by now, and a file that is back is the file again, with the size it has. What is still not there is told by name (the first few, as every refusal of
    /// the field is), and the words, the files and the chips stay where they are.
    pub(super) fn refuses_missing(&mut self, cx: &mut Context<Self>) -> bool {
        if self.missing.is_empty() {
            return false;
        }
        let held: Vec<String> = self.files.iter().filter(|file| self.missing.has(&file.path)).map(|file| file.path.clone()).collect();
        if held.is_empty() {
            return false;
        }
        let weights = view_draft::draft_weights(&held);
        for path in &held {
            if let Some(&(size, lines)) = weights.get(path) {
                self.replace_missing(path, size, lines);
            }
        }
        cx.notify();
        let still: Vec<&String> = held.iter().filter(|path| self.missing.has(path)).collect();
        for path in still.iter().take(view_offers::REFUSALS_SAID) {
            let words = refusal_words(path);
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
        !still.is_empty()
    }
}
