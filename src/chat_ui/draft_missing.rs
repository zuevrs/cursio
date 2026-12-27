//! A file that a draft names and that is not there when the draft comes back. A draft keeps the paths of its files and no more, and a file that was gone when the draft was read again was let go of: the
//! next save wrote the draft without it, and the message that came of that went without a file that its writer had put on it, with no word of it. The system tidies its temporary folder, where the
//! words of a quote of a Terminal and of a pasted text are kept, so a restart is when a chip of that kind goes.
//!
//! The chip stays in the field now, in its place, as a card that says it is not there (`missing_card`), and the draft keeps its path, so that a second restart finds it too. The words and the
//! other files come back whole. It is taken off as any card is (its x, or a press on it), and a file that is back is attached over it where it stood (`replace_missing`): one that is picked or dropped
//! again, and the words of a quote or a mention that are kept again under the same name (`keep_context_as`). A message does not go while
//! one is in the field (`refuses_missing`): it says which file is not there and the field stays as it was. The card takes no room of the message (`plain_files`): the files that are there never
//! wait for one that is not.
//!
//! What a press on Send said of a file stands in the Thread for as long as its card is in the field, and no longer: once the card is taken off, or the file is back, the Thread does not go on saying
//! that it is not there (`settle_refusals`). Only the words that this field said of a file that is settled are taken out, and where nothing but notes stand after them: the Thread's other notes, and what
//! the agent and the person said after a refusal, are what happened in it and stay.

use super::*;

/// The paths of the files of the field that were not there when the draft came back, and have not come back or been taken off since, and what the field has said of them in the Thread.
#[derive(Default)]
pub(super) struct Missing {
    paths: Vec<String>,
    /// The refusals that a press on Send put in the Thread and that stand there, each with the path of the file it is about and the words it was said in: one for a file, the last that was said.
    refused: Vec<(String, String)>,
}

impl Missing {
    /// Whether the chip of `path` stands for a file that is not there.
    pub(super) fn has(&self, path: &str) -> bool {
        self.paths.iter().any(|kept| kept == path)
    }

    fn add(&mut self, path: &str) {
        if !self.has(path) {
            self.paths.push(path.to_string());
        }
    }

    /// The chip of `path` is no chip of a file that is not there any more: it was taken off, or the file is back.
    pub(super) fn forget(&mut self, path: &str) {
        self.paths.retain(|kept| kept != path);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// The Thread says `words` of the file `path` now: the refusal that stood for it before is no longer the one that stands.
    fn refused(&mut self, path: &str, words: String) {
        self.refused.retain(|(kept, _)| kept != path);
        self.refused.push((path.to_string(), words));
    }

    /// The words of the refusal that stands for `path`, which are said again at the end of the Thread, so that it is not told twice. None where it said nothing.
    fn unsaid(&mut self, path: &str) -> Option<String> {
        let at = self.refused.iter().position(|(kept, _)| kept == path)?;
        Some(self.refused.remove(at).1)
    }

    /// Whether a refusal that stands is said in these words.
    fn says(&self, words: &str) -> bool {
        self.refused.iter().any(|(_, kept)| kept == words)
    }

    /// The words of the refusals whose files are none of `cards`, the paths of the cards of files that are not there that the field holds. They are no refusal that stands any more, unless the refusal of a file that
    /// still stands is said in the same words: the note names the file and not its folder, so two files of one name in two folders are one note, which goes with the last of them.
    fn settled(&mut self, cards: &[&str]) -> Vec<String> {
        let (stand, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.refused).into_iter().partition(|(path, _)| cards.iter().any(|card| *card == path.as_str()));
        self.refused = stand;
        let mut over: Vec<String> = Vec::new();
        for (_, words) in gone {
            if !self.says(&words) && !over.contains(&words) {
                over.push(words);
            }
        }
        over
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
    /// the field is), and the words, the files and the chips stay where they are. What an earlier press said of a file that is settled by now is taken out of the Thread first (`settle_refusals`), and what
    /// it said of one that is still not there is said again at the end, so that the Thread tells it once for each file.
    pub(super) fn refuses_missing(&mut self, cx: &mut Context<Self>) -> bool {
        if self.missing.is_empty() {
            self.settle_refusals(cx);
            return false;
        }
        let held: Vec<String> = self.files.iter().filter(|file| self.missing.has(&file.path)).map(|file| file.path.clone()).collect();
        if held.is_empty() {
            self.settle_refusals(cx);
            return false;
        }
        // A path may now point to a different file or the agent may
        // have changed. Reuse normal attachment checks before replacing
        // a missing card. Stop at capacity in the original draft order.
        let weights = view_draft::draft_weights(&held);
        for path in &held {
            if self.room_for(path) && weights.contains_key(path) {
                self.attach(&[PathBuf::from(path)], cx);
            }
        }
        cx.notify();
        let still: Vec<String> = held.into_iter().filter(|path| self.missing.has(path)).collect();
        let said: Vec<&String> = still.iter().take(view_offers::REFUSALS_SAID).collect();
        let mut over = self.refusals_over();
        for words in said.iter().filter_map(|path| self.missing.unsaid(path)) {
            if !over.contains(&words) {
                over.push(words);
            }
        }
        self.take_back_refusals(&over, cx);
        for path in said {
            self.say_refusal(path, cx);
        }
        !still.is_empty()
    }

    /// Takes out of the Thread what a press on Send said of the files whose cards are no longer in the field as cards of files that are not there: the card was taken off, or put aside with the draft, or the file is back. It is
    /// called where the field changes that way, and says nothing and touches nothing where no refusal stands. What is said of a file that is still not there stays.
    pub(super) fn settle_refusals(&mut self, cx: &mut Context<Self>) {
        let over = self.refusals_over();
        self.take_back_refusals(&over, cx);
    }

    /// The words of the refusals in the Thread whose files are no card of a file that is not there in the field now, which are no refusal that stands any more.
    fn refusals_over(&mut self) -> Vec<String> {
        if self.missing.refused.is_empty() {
            return Vec::new();
        }
        let cards: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).filter(|path| self.missing.has(path)).collect();
        self.missing.settled(&cards)
    }

    /// Takes these words out of the Thread, each as a red note that only notes stand after (`ChatLog::take_back_red_note`), and lets the rows that are drawn follow, as they do when the note of a hunk is put right
    /// (`retracted`): what is open stays open, and the Thread does not read as if it began again. A refusal that something else came after is history, stays, and is not asked for again.
    fn take_back_refusals(&mut self, words: &[String], cx: &mut Context<Self>) {
        let mut gone = 0;
        for said in words {
            if self.terminal.update(cx, |terminal, cx| terminal.take_back_note(said, cx)) {
                gone += 1;
            }
        }
        if gone > 0 {
            self.retracted += gone;
            self.sync(cx);
            self.retracted = 0;
        }
    }

    /// Says in the Thread that the file `path` is not there, and keeps what it said for as long as its card is in the field (`Missing::refused`). A note is kept only where the Thread took a new row: the same
    /// words said straight after themselves are one note (`say_here`), and what the field did not put there is none of its to take back.
    fn say_refusal(&mut self, path: &str, cx: &mut Context<Self>) {
        let words = refusal_words(path);
        let before = self.rows_of_the_thread(cx);
        self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        // A note that stands already in these words (a file of the same name in another folder, said just before) is the note of this file as well.
        if self.rows_of_the_thread(cx) > before || self.missing.says(&words) {
            self.missing.refused(path, words);
        }
    }

    /// How many items the Thread holds, or none where there is no conversation.
    fn rows_of_the_thread(&self, cx: &App) -> usize {
        self.terminal.read(cx).chat().map_or(0, |chat| chat.items.len())
    }
}
