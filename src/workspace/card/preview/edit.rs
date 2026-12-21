//! The text of a file of the project changed where it is read, in the panel (`Edit here`, in the three dots of the head). What is read and what is written is `quick_edit`'s: a file is taken
//! whole, as text that a save puts back as it is (its encoding, its line ends, its mode), or not at all; a save is checked against what the disk holds, and a file that is not what was read comes
//! back as a comparison that the person decides. This file is the window's side of it: the field, the saves, the looks at the disk, and the text that is kept while the file is put away. What is
//! drawn is `edit_view.rs`.
//!
//! The person's text is never dropped by the window's own doing. A file that is put away with changes that were not saved keeps them (`Drafts`): the field itself is kept, so that the cursor, the
//! selection, the place scrolled to and the undo history come back with the text when the file is opened again. A conflict keeps both versions, and what is carried from the person's text onto the
//! disk's is one step of the undo. A text that was not changed follows the file when something else writes it.

use super::*;
use crate::quick_edit::{self, Base, Carry, Changed, Gone, Look, Refusal, Saved};
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, Subscription};

/// How many changes of the person's are set against the disk's one by one: a text that was rewritten past this is chosen whole.
pub(super) const MOST_SHARES: usize = 200;

/// What the person is doing with the text.
pub(super) enum Stage {
    /// The file is being read, whole and strictly, to be changed.
    Reading,
    /// The text is in the field.
    Editing,
    /// The text is being written, out of the way of the window.
    Saving,
    /// The disk is not what the text was made from: nothing is written until the person says what to do.
    Apart(Apart),
}

/// Why the text cannot be written where it was read from.
pub(super) enum Apart {
    /// Another program wrote the file. `theirs` is what it holds now as a text that can be changed, where it is one.
    Changed { disk: Changed, theirs: Option<Base>, compare: Compare },
    /// Nothing is at the path now: the file was deleted, or it has another name.
    Gone(Gone),
    /// There is a file, and it is not for this any more.
    Refused(Refusal),
}

/// The person's changes set against the disk's.
pub(super) enum Compare {
    /// Not asked for.
    Closed,
    /// Being worked out, out of the way of the window.
    Working,
    /// Each change of the person's, and which of them are carried onto the disk's text.
    Ready { carry: Carry, picked: Vec<bool> },
    /// It cannot be done: why.
    Cannot(String),
}

/// How a line of the foot is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    Plain,
    Good,
    Bad,
}

/// What the last act came to, in the foot. It goes when the text is changed.
pub(super) struct Said {
    pub(super) words: String,
    pub(super) mood: Mood,
    /// A hash of the text when it was said: the same text keeps it, whatever the field says of a change.
    on: u64,
}

/// What a second press is asked for before it is done, because it lets the person's own text go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sure {
    Discard,
    Reload,
}

/// How many texts a window keeps for the undo and the redo to find the file that each was made from: the two sides of a carry, a few carries deep.
const MOST_PINNED: usize = 6;

/// A text that stood in the field, and the file that it was made from.
struct Pinned {
    text: String,
    base: Base,
}

/// The text of a file that is being changed, and what it stands on.
pub(super) struct Edit {
    pub(super) field: Entity<TextareaState>,
    /// The file as it was read, or as it was after the last save: what the next save is checked against. None until it is read.
    pub(super) base: Option<Base>,
    pub(super) stage: Stage,
    /// The text is not what the file held when it was read.
    pub(super) dirty: bool,
    pub(super) said: Option<Said>,
    pub(super) sure: Option<Sure>,
    /// The window that the field is in, for what is found out when nothing of the window is at hand.
    window: AnyWindowHandle,
    /// Counts the saves and what they made of `base`: a look at the disk that began before a save is not taken for what the disk is after it.
    epoch: u64,
    _typing: Subscription,
    /// The read, the save, the look or the comparison that is out of the way of the window; one at a time.
    work: Option<Task<()>>,
    /// A look at the disk was asked for while the comparison was being worked out or while the file was first read, or was let go with the work that it was: it is made as soon as the
    /// comparison is over or left, or the text has landed, so that a write that came after that work began is not left unsaid.
    look_owed: bool,
    /// The texts that a carry took the place of and the ones that it made, each with the file that it was made from, the oldest first. An undo or a redo that brings one of them back puts the
    /// file that it stands on back with it: the text was made from that file and not from the one that the carry took, and a save is checked against the file that a text was made from.
    pinned: Vec<Pinned>,
}

impl Edit {
    /// A text that is worth keeping when the file is put away: it was changed, it is being written, or it waits for the person's choice.
    pub(super) fn worth_keeping(&self) -> bool {
        self.dirty || matches!(self.stage, Stage::Apart(_) | Stage::Saving)
    }

    /// The comparison is open, in any of its states.
    pub(super) fn comparing(&self) -> bool {
        matches!(&self.stage, Stage::Apart(Apart::Changed { compare, .. }) if !matches!(compare, Compare::Closed))
    }

    /// What is said of the text in the foot, if anything: what the last act came to, else that there are changes that are not saved.
    pub(super) fn foot_words(&self) -> Option<(String, Mood)> {
        if matches!(self.stage, Stage::Saving) {
            return Some((tr!("Saving\u{2026}").to_string(), Mood::Plain));
        }
        match (&self.said, self.dirty) {
            (Some(said), _) => Some((said.words.clone(), said.mood)),
            (None, true) => Some((tr!("Unsaved changes").to_string(), Mood::Plain)),
            (None, false) => None,
        }
    }

    fn say(&mut self, words: String, mood: Mood, text: &str) {
        self.said = Some(Said { words, mood, on: quick_edit::hash_of(text.as_bytes()) });
    }

    /// The text is set down with the file that it was made from, for an undo or a redo that brings it back. The newest word about a text is the one that stands.
    fn pin(&mut self, text: String, base: Base) {
        self.pinned.retain(|kept| kept.text != text);
        self.pinned.push(Pinned { text, base });
        if self.pinned.len() > MOST_PINNED {
            self.pinned.remove(0);
        }
    }

    /// The field holds `text`. If it is a text that was set down, the file that it was made from is what it stands on again, so the next save of it is checked against that file and not
    /// against the one that a carry took in between. What was looked at or compared with the file as it was is let go with the work that it was, since it was for another file. True when
    /// that was done, and the disk is to be looked at again.
    fn stand_back(&mut self, text: &str) -> bool {
        // A save that is out has its own base, and a file that is being read has none yet.
        if matches!(self.stage, Stage::Reading | Stage::Saving) {
            return false;
        }
        let Some(base) = self.pinned.iter().rev().find(|kept| kept.text == text).map(|kept| kept.base.clone()) else { return false };
        if self.base.as_ref() == Some(&base) {
            return false;
        }
        self.base = Some(base);
        self.epoch += 1;
        self.work = None;
        if let Stage::Apart(Apart::Changed { compare, .. }) = &mut self.stage {
            *compare = Compare::Closed;
        }
        true
    }
}

/// The texts that were changed and not saved in files that were put away, by the path of the file. They are kept for as long as the window runs.
#[derive(Default)]
pub(in crate::workspace::card) struct Drafts(Vec<(PathBuf, Edit)>);

impl Drafts {
    fn keep(&mut self, path: PathBuf, edit: Edit) {
        if !edit.worth_keeping() {
            return;
        }
        self.0.retain(|(kept, _)| *kept != path);
        self.0.push((path, edit));
    }

    fn take(&mut self, path: &Path) -> Option<Edit> {
        let at = self.0.iter().position(|(kept, _)| kept == path)?;
        Some(self.0.remove(at).1)
    }

    fn find(&mut self, path: &Path) -> Option<&mut Edit> {
        self.0.iter_mut().find(|(kept, _)| kept == path).map(|(_, edit)| edit)
    }

    /// The paths that have a text that was not saved (what the harness says of the window).
    pub(in crate::workspace::card) fn paths(&self) -> impl Iterator<Item = &Path> {
        self.0.iter().map(|(path, _)| path.as_path())
    }
}

impl Card {
    /// The file that is read is put away. A text of it that was changed and not saved is kept (`Drafts`) and comes back with the file.
    pub(in crate::workspace::card) fn drop_preview(&mut self) {
        let Some(mut preview) = self.preview.take() else { return };
        if let Some(edit) = preview.edit.take() {
            self.drafts.keep(preview.path.clone(), edit);
        }
    }

    /// The files whose text was changed and is not saved, as this window holds them: the file that is open first, then the ones that were put away. A text that is what the file held is no
    /// loss, and neither is one that only waits for a choice with nothing of the person's in it.
    pub(in crate::workspace) fn unsaved_paths(&self) -> Vec<PathBuf> {
        let open = self.preview.as_ref().filter(|preview| preview.edit.as_ref().is_some_and(|edit| edit.dirty)).map(|preview| preview.path.clone());
        let put_away = self.drafts.0.iter().filter(|(_, edit)| edit.dirty).map(|(path, _)| path.clone());
        open.into_iter().chain(put_away).collect()
    }

    /// The same files as `unsaved_paths`, in the same order, each with the words that its text holds now: a restart compares them with the words that the person confirmed to let go.
    pub(in crate::workspace) fn unsaved_words(&self, cx: &gpui_kit::App) -> Vec<(PathBuf, String)> {
        let open = self.preview.as_ref().and_then(|preview| preview.edit.as_ref().filter(|edit| edit.dirty).map(|edit| (preview.path.clone(), edit.field.read(cx).value().to_string())));
        let put_away = self.drafts.0.iter().filter(|(_, edit)| edit.dirty).map(|(path, edit)| (path.clone(), edit.field.read(cx).value().to_string()));
        open.into_iter().chain(put_away).collect()
    }

    /// The texts that were changed and not saved are let go, because the person said so (`Workspace::ask_before_dropping_texts`): the file that is open is read as before, and the ones
    /// that were put away are forgotten.
    pub(in crate::workspace) fn give_up_texts(&mut self) {
        if let Some(preview) = self.preview.as_mut().filter(|preview| preview.edit.as_ref().is_some_and(|edit| edit.dirty)) {
            preview.edit = None;
        }
        self.drafts.0.retain(|(_, edit)| !edit.dirty);
    }
}

impl Preview {
    /// Whether the text that is shown is a file of this computer that can be changed here: its own text (not a page, a table, a plugin's document, a file that is cut or an older
    /// revision of it), and not yet being changed.
    pub(super) fn can_edit(&self) -> bool {
        !self.far && self.at.is_none() && self.edit.is_none() && self.opened().is_none() && matches!(self.file(), Shown::Text { cut: false, .. })
    }

    /// What the harness says of the text that is being changed: where it stands, and whether there is a change that is not saved.
    pub(super) fn edit_describe(&self, out: &mut String) {
        let Some(edit) = self.edit.as_ref() else { return };
        let mut said = vec![match &edit.stage {
            Stage::Reading => "reading",
            Stage::Editing => "editing",
            Stage::Saving => "saving",
            Stage::Apart(Apart::Changed { .. }) => "the file changed",
            Stage::Apart(Apart::Gone(_)) => "the file is gone",
            Stage::Apart(Apart::Refused(_)) => "the file is refused",
        }];
        if let Stage::Apart(Apart::Changed { compare, .. }) = &edit.stage {
            match compare {
                Compare::Closed => {}
                Compare::Working => said.push("comparing"),
                Compare::Ready { .. } => said.push("compared"),
                Compare::Cannot(_) => said.push("cannot be compared"),
            }
        }
        let said = said.join(", ");
        if edit.dirty {
            out.push_str(&format!("preview edit: {said}, not saved\n"));
        } else {
            out.push_str(&format!("preview edit: {said}\n"));
        }
    }
}

/// What the disk holds now, as the person is told of it.
fn apart_of(changed: Changed) -> Apart {
    let theirs = Base::of(&changed);
    Apart::Changed { disk: changed, theirs, compare: Compare::Closed }
}

/// Why the changes cannot be set against the disk's one by one, if they cannot.
fn cannot_words(theirs: &Option<Base>, shares: usize) -> Option<String> {
    if theirs.is_none() {
        Some(tr!("The file on the disk is not text that can be changed here now.").to_string())
    } else if shares > MOST_SHARES {
        Some(tr!("There are too many changes to choose them one by one.").to_string())
    } else {
        None
    }
}

impl Workspace {
    /// Whether the file in front can be changed here.
    pub(in crate::workspace) fn preview_can_edit(&self) -> bool {
        self.machine.is_none() && self.files.card.preview.as_ref().is_some_and(Preview::can_edit)
    }

    /// Whether the file in front is the one at `path` and can be changed here.
    pub(in crate::workspace) fn preview_can_edit_at(&self, path: &Path) -> bool {
        self.preview_can_edit() && self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path)
    }

    /// `Edit here`: the file is read again, whole and strictly, out of the way of the window, and its text comes into a field that takes the place of the lines. A file that a save could
    /// not write back as it is (it is not text, mixes line ends, is a link out of the project, is read-only) is not taken: the corner says why.
    pub(in crate::workspace) fn preview_edit_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview_can_edit() {
            return;
        }
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let (root, rel, path) = (preview.root.clone(), preview.rel.clone(), preview.path.clone());
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).submit_on_enter(false));
        let typing = cx.subscribe_in(&field, window, |this, field, event: &InputEvent, _, cx| this.edit_heard(field, event, cx));
        let task = cx.spawn_in(window, async move |this, cx| {
            let read = crate::read_later::off_the_window(cx.background_executor(), move || quick_edit::read(&root, &rel)).await;
            let _ = this.update_in(cx, |this, window, cx| this.edit_read(&path, read, window, cx));
        });
        if let Some(preview) = self.files.card.preview.as_mut() {
            preview.edit = Some(Edit {
                field,
                base: None,
                stage: Stage::Reading,
                dirty: false,
                said: None,
                sure: None,
                window: window.window_handle(),
                epoch: 0,
                _typing: typing,
                work: Some(task),
                look_owed: false,
                pinned: Vec::new(),
            });
        }
        self.files_menu = None;
        cx.notify();
    }

    /// The edit of the file at `path`: the one of the file that is open, or the text that was kept when it was put away.
    fn edit_at(&mut self, path: &Path) -> Option<&mut Edit> {
        if self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path && preview.edit.is_some()) {
            return self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut());
        }
        self.files.card.drafts.find(path)
    }

    /// The edit whose field is `field`, wherever it is kept.
    fn edit_with_field(&mut self, field: &Entity<TextareaState>) -> Option<&mut Edit> {
        if self.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).is_some_and(|edit| edit.field == *field) {
            return self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut());
        }
        self.files.card.drafts.0.iter_mut().map(|(_, edit)| edit).find(|edit| edit.field == *field)
    }

    /// The text that the field holds, with LF at every line end.
    fn edit_text(edit: &Edit, cx: &gpui_kit::App) -> String {
        quick_edit::normalized(&edit.field.read(cx).value()).into_owned()
    }

    /// The file has been read for the field: its text goes in, with the cursor at the top, or the corner says why it could not be taken and the field is let go.
    fn edit_read(&mut self, path: &Path, read: Result<Base, Refusal>, window: &mut Window, cx: &mut Context<Self>) {
        let in_front = self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path);
        let Some(edit) = self.edit_at(path) else { return };
        if !matches!(edit.stage, Stage::Reading) {
            return;
        }
        edit.work = None;
        let mut owed = false;
        match read {
            Ok(base) => {
                let text = base.text.clone();
                edit.base = Some(base);
                edit.stage = Stage::Editing;
                edit.dirty = false;
                owed = edit.look_owed;
                let field = edit.field.clone();
                field.update(cx, |field, cx| field.set_value(text, window, cx));
                if in_front {
                    let focus = field.focus_handle(cx);
                    window.focus(&focus, cx);
                }
            }
            Err(why) => {
                if let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) {
                    preview.edit = None;
                }
                self.say_here(why.words(), true, cx);
            }
        }
        cx.notify();
        // The file was seen by the read before the write that the viewer heard of while it was out: the look that was owed is made now, so the text is not left on what the disk held then.
        if owed && in_front {
            self.preview_edit_look(cx);
        }
    }

    /// The field says that its text changed: whether it is the file's text still is worked out, and what was said of the last act goes.
    fn edit_heard(&mut self, field: &Entity<TextareaState>, event: &InputEvent, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let typed = field.read(cx).value();
        let Some(edit) = self.edit_with_field(field) else { return };
        let text = quick_edit::normalized(&typed);
        // A text that stood in the field before comes back by an undo or a redo: it stands on the file that it was made from again (`Edit::stand_back`).
        let back = edit.stand_back(&text);
        let dirty = edit.base.as_ref().is_some_and(|base| base.text != *text);
        let gone = edit.said.as_ref().is_some_and(|said| said.on != quick_edit::hash_of(text.as_bytes()));
        // A second press that was asked for is let go once the text is changed: it was for the text as it was.
        let sure = edit.sure.take().is_some();
        if dirty != edit.dirty || gone || sure || back {
            edit.dirty = dirty;
            if gone {
                edit.said = None;
            }
            cx.notify();
        }
        // The disk is looked at for the file that the text stands on now: a file that another program wrote since the carry is a conflict again. A text that is put away is looked at when it
        // comes back (`preview_edit_restore`).
        if back && self.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).is_some_and(|edit| edit.field == *field) {
            self.preview_edit_look(cx);
        }
    }

    /// Command-S and the button `Save`: the text is written over the file, out of the way of the window, if the file is still what it was read as. What the disk holds when it is not comes
    /// back as `Apart`, and nothing is written.
    pub(in crate::workspace) fn preview_edit_save(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let path = preview.path.clone();
        let Some(edit) = preview.edit.as_mut() else { return };
        if !matches!(edit.stage, Stage::Editing) {
            return;
        }
        let Some(base) = edit.base.clone() else { return };
        let edited = Self::edit_text(edit, cx);
        edit.stage = Stage::Saving;
        edit.said = None;
        edit.sure = None;
        edit.epoch += 1;
        let epoch = edit.epoch;
        let (put, text) = (path.clone(), edited.clone());
        edit.work = Some(cx.spawn(async move |this, cx| {
            let saved = crate::read_later::off_the_window(cx.background_executor(), move || quick_edit::save(&put, &base, &text)).await;
            let _ = this.update(cx, |this, cx| this.edit_saved(&path, &edited, saved, epoch, cx));
        }));
        cx.notify();
    }

    /// The text is put back at a path where there is no file now (the file was deleted or moved), with the mode that the file had.
    pub(in crate::workspace) fn preview_edit_write_again(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let path = preview.path.clone();
        let Some(edit) = preview.edit.as_mut() else { return };
        if !matches!(edit.stage, Stage::Apart(Apart::Gone(_))) {
            return;
        }
        let Some(base) = edit.base.clone() else { return };
        let edited = Self::edit_text(edit, cx);
        edit.stage = Stage::Saving;
        edit.said = None;
        edit.sure = None;
        edit.epoch += 1;
        let epoch = edit.epoch;
        let (put, text) = (path.clone(), edited.clone());
        edit.work = Some(cx.spawn(async move |this, cx| {
            let saved = crate::read_later::off_the_window(cx.background_executor(), move || quick_edit::write_again(&put, &base, &text)).await;
            let _ = this.update(cx, |this, cx| this.edit_saved(&path, &edited, saved, epoch, cx));
        }));
        cx.notify();
    }

    /// What a save came to. A write that went through is what the next save is checked against; every other answer leaves the file as it was, and the text where it is.
    fn edit_saved(&mut self, path: &Path, edited: &str, saved: Saved, epoch: u64, cx: &mut Context<Self>) {
        let in_front = self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path);
        let Some(edit) = self.edit_at(path) else { return };
        if edit.epoch != epoch || !matches!(edit.stage, Stage::Saving) {
            return;
        }
        edit.work = None;
        edit.epoch += 1;
        let typed = Self::edit_text(edit, cx);
        let (mut look, mut refresh) = (false, false);
        match saved {
            Saved::Written(base) => {
                edit.dirty = base.text != typed;
                edit.base = Some(base);
                edit.stage = Stage::Editing;
                edit.say(tr!("Saved").to_string(), Mood::Good, &typed);
                // The disk is what the person wrote now: a text that comes back by an undo stands on this file, not on one from before the save.
                edit.pinned.clear();
                refresh = true;
            }
            Saved::Nothing => {
                edit.stage = Stage::Editing;
                edit.dirty = edit.base.as_ref().is_some_and(|base| base.text != typed);
                edit.say(tr!("Saved").to_string(), Mood::Good, &typed);
                edit.pinned.clear();
            }
            Saved::Conflict(changed) => match &changed.now {
                // The disk already has the very text that was being saved (an agent wrote the same words): that is a file that is saved.
                Ok(now) if now.text == edited => {
                    edit.base = Base::of(&changed);
                    edit.dirty = edit.base.as_ref().is_some_and(|base| base.text != typed);
                    edit.stage = Stage::Editing;
                    edit.say(tr!("Saved").to_string(), Mood::Good, &typed);
                    edit.pinned.clear();
                    refresh = true;
                }
                _ => edit.stage = Stage::Apart(apart_of(changed)),
            },
            Saved::Gone(gone) => edit.stage = Stage::Apart(Apart::Gone(gone)),
            Saved::Refused(why) => {
                edit.stage = Stage::Editing;
                edit.say(why.words(), Mood::Bad, &typed);
            }
            Saved::Raced => {
                edit.stage = Stage::Editing;
                edit.say(tr!("The file changed while it was being saved. Nothing was written.").to_string(), Mood::Bad, &typed);
                look = true;
            }
            Saved::Failed(why) => {
                edit.stage = Stage::Editing;
                edit.say(tr_f!("The file was not saved: {why}. Your text is kept.", why = why), Mood::Bad, &typed);
            }
        }
        // An undo that came while the save was out, and the save wrote nothing: the text is one that was made from another file than the one that it stands on.
        look |= edit.stand_back(&typed) && in_front;
        // A text that is kept, and is clean now, is no draft.
        if !in_front && !edit.worth_keeping() {
            self.files.card.drafts.take(path);
        }
        // A way out of the window that asked about this text (`edit_leave.rs`) is answered by a save, whatever it said: the line does not say `discard` over a text that is written, and over one
        // that was refused the next press asks anew, so that a press which comes after the refusal cannot let the text go unseen.
        self.texts_question_over(cx);
        if refresh {
            // What the lines show is what was written.
            self.preview_follow(true, cx);
        }
        if look {
            self.preview_edit_look(cx);
        }
        cx.notify();
    }

    /// The disk is looked at against what the text was made from: when the file was seen to change, when a file that was kept comes back, and when the person asks. A text that was not
    /// changed follows the file; one that was changed is held until the person says what to do.
    pub(in crate::workspace) fn preview_edit_look(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let path = preview.path.clone();
        let Some(edit) = preview.edit.as_mut() else { return };
        // Not while the file is first read, since the read may have seen it before the write that is heard of: the look is owed, and is made when the text lands (`edit_read`). The
        // viewer has taken the write for told, so nothing would ask again.
        if matches!(edit.stage, Stage::Reading) {
            edit.look_owed = true;
            return;
        }
        // Not while a save is out: the save says what the disk is.
        if !matches!(edit.stage, Stage::Editing | Stage::Apart(_)) {
            return;
        }
        // Nor while the comparison is being worked out, since its work would be let go: the look is owed, and is made when the comparison is over, so that the write is not lost.
        if matches!(&edit.stage, Stage::Apart(Apart::Changed { compare: Compare::Working, .. })) {
            edit.look_owed = true;
            return;
        }
        let Some(was) = edit.base.as_ref().map(|base| base.revision) else { return };
        edit.look_owed = false;
        let (epoch, handle, looked_at) = (edit.epoch, edit.window, path.clone());
        edit.work = Some(cx.spawn(async move |this, cx| {
            let looked = crate::read_later::off_the_window(cx.background_executor(), move || quick_edit::look(&looked_at, &was)).await;
            let _ = cx.update_window(handle, |_, window, cx| {
                this.update(cx, |this, cx| this.edit_looked(&path, epoch, looked, window, cx)).ok();
            });
        }));
    }

    /// What the look at the disk found.
    fn edit_looked(&mut self, path: &Path, epoch: u64, looked: Look, window: &mut Window, cx: &mut Context<Self>) {
        let in_front = self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path);
        let Some(edit) = self.edit_at(path) else { return };
        if edit.epoch != epoch || matches!(edit.stage, Stage::Reading | Stage::Saving) {
            return;
        }
        let comparing = edit.comparing();
        edit.work = None;
        match looked {
            Look::Same(revision) => {
                if let Some(base) = edit.base.as_mut() {
                    base.revision = revision;
                }
                if matches!(edit.stage, Stage::Apart(_)) {
                    edit.stage = Stage::Editing;
                }
            }
            Look::Changed(changed) => {
                // What the person has been told of already is left as it is, the comparison and all.
                let known = matches!(&edit.stage, Stage::Apart(Apart::Changed { disk, .. }) if disk.revision.hash == changed.revision.hash);
                if !known {
                    match Base::of(&changed) {
                        Some(theirs) if !edit.dirty => Self::edit_follow(edit, theirs, window, cx),
                        _ => edit.stage = Stage::Apart(apart_of(changed)),
                    }
                }
            }
            Look::Gone(gone) => {
                if !matches!(&edit.stage, Stage::Apart(Apart::Gone(was)) if *was == gone) {
                    edit.stage = Stage::Apart(Apart::Gone(gone));
                }
            }
            Look::Refused(why) => edit.stage = Stage::Apart(Apart::Refused(why)),
        }
        // A comparison that stood in the place of the field is over, because the disk went back to what the text was made from or on to something else: the keyboard goes back to the field.
        if in_front && comparing && !edit.comparing() {
            let focus = edit.field.focus_handle(cx);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// A text that the person did not change takes what the file holds now, with the cursor and the place scrolled to kept where the text still has them.
    fn edit_follow(edit: &mut Edit, theirs: Base, window: &mut Window, cx: &mut Context<Self>) {
        let field = edit.field.clone();
        let (cursor, scroll) = field.read_with(cx, |field, _| (field.cursor(), field.scroll_offset()));
        let text = theirs.text.clone();
        let (len, shown) = (text.len(), text.clone());
        field.update(cx, |field, cx| {
            field.set_value(text, window, cx);
            field.set_selected_range(cursor.min(len)..cursor.min(len), cx);
            field.set_scroll_offset(scroll, cx);
        });
        edit.base = Some(theirs);
        edit.stage = Stage::Editing;
        edit.dirty = false;
        // The text was put in with no history: nothing can be undone to a text that stood on another file.
        edit.pinned.clear();
        edit.say(tr!("Updated: the file changed on the disk.").to_string(), Mood::Plain, &shown);
    }

    /// The button `Compare`: the person's changes are set against the disk's, out of the way of the window. The field is not drawn while the comparison stands in its place, and a key goes to
    /// nothing when the keyboard is on a handle that is not in the frame, so the keyboard goes to the handle of the file itself, which is: Esc steps back from the comparison (`preview_edit_key`).
    pub(in crate::workspace) fn preview_edit_compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let path = preview.path.clone();
        let Some(edit) = preview.edit.as_mut() else { return };
        let Edit { stage: Stage::Apart(Apart::Changed { theirs, compare, .. }), base: Some(base), .. } = &mut *edit else { return };
        let Some(their_text) = theirs.as_ref().map(|theirs| theirs.text.clone()) else {
            *compare = Compare::Cannot(cannot_words(theirs, 0).unwrap_or_default());
            window.focus(&self.peek_focus.clone(), cx);
            cx.notify();
            return;
        };
        *compare = Compare::Working;
        let was = base.text.clone();
        let mine = Self::edit_text(edit, cx);
        let epoch = edit.epoch;
        // A look at the disk that is out is let go with the work that it is: it is made again when the comparison is done.
        edit.look_owed |= edit.work.is_some();
        edit.work = Some(cx.spawn(async move |this, cx| {
            let carry = crate::read_later::off_the_window(cx.background_executor(), move || Carry::new(&was, &mine, &their_text)).await;
            let _ = this.update(cx, |this, cx| this.edit_compared(&path, epoch, carry, cx));
        }));
        window.focus(&self.peek_focus.clone(), cx);
        cx.notify();
    }

    /// The comparison is worked out. A look at the disk that was asked for meanwhile is made now, and what it finds takes the place of a comparison with the file as it was.
    fn edit_compared(&mut self, path: &Path, epoch: u64, carry: Carry, cx: &mut Context<Self>) {
        let in_front = self.files.card.preview.as_ref().is_some_and(|preview| preview.path == path);
        let Some(edit) = self.edit_at(path) else { return };
        if edit.epoch != epoch {
            return;
        }
        edit.work = None;
        let owed = edit.look_owed;
        if let Stage::Apart(Apart::Changed { theirs, compare, .. }) = &mut edit.stage
            && matches!(compare, Compare::Working)
        {
            *compare = match cannot_words(theirs, carry.shares.len()) {
                Some(why) => Compare::Cannot(why),
                None => {
                    let picked = carry.clean();
                    Compare::Ready { carry, picked }
                }
            };
        }
        cx.notify();
        // A text that was put away meanwhile is looked at when it comes back (`preview_edit_restore`).
        if owed && in_front {
            self.preview_edit_look(cx);
        }
    }

    /// `Back` in the comparison, and Esc: the text is shown again, with the keyboard in it, and what was worked out is let go. A look at the disk that was out is let go with it, and is made
    /// again: the bar that comes back says what the disk is now.
    pub(in crate::workspace) fn preview_edit_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        if let Stage::Apart(Apart::Changed { compare, .. }) = &mut edit.stage {
            *compare = Compare::Closed;
            let owed = edit.work.take().is_some() || edit.look_owed;
            edit.epoch += 1;
            let focus = edit.field.focus_handle(cx);
            window.focus(&focus, cx);
            if owed {
                self.preview_edit_look(cx);
            }
            cx.notify();
        }
    }

    /// A press on a change of the person's in the comparison: it is carried, or it is left out. A change that clashes with the disk's cannot be carried.
    pub(in crate::workspace) fn preview_edit_pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        if let Stage::Apart(Apart::Changed { compare: Compare::Ready { carry, picked }, .. }) = &mut edit.stage
            && carry.shares.get(ix).is_some_and(|share| !share.clash)
            && let Some(on) = picked.get_mut(ix)
        {
            *on = !*on;
            cx.notify();
        }
    }

    /// How many of the changes would be carried now.
    pub(super) fn carried_now(carry: &Carry, picked: &[bool]) -> usize {
        picked.iter().zip(carry.clean()).filter(|(on, clean)| **on && *clean).count()
    }

    /// The button `Carry`: the disk's text with the changes that were picked put onto it comes into the field, as a step that the undo takes back, and what is written next is checked against
    /// what the disk holds now.
    pub(in crate::workspace) fn preview_edit_carry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        let ready = matches!(&edit.stage, Stage::Apart(Apart::Changed { theirs: Some(_), compare: Compare::Ready { .. }, .. }));
        if !ready {
            return;
        }
        let Stage::Apart(Apart::Changed { theirs: Some(theirs), compare: Compare::Ready { carry, picked }, .. }) = std::mem::replace(&mut edit.stage, Stage::Editing) else { return };
        let carried = Self::carried_now(&carry, &picked);
        let result = carry.result(&picked);
        // Both sides of the carry are set down with the file that each was made from: the person's text as it stands (the undo brings it back, and it was made from the file as it was read) and
        // the text that the carry makes (the redo brings it back, and it was made from the file as it is now).
        let draft = Self::edit_text(edit, cx);
        if let Some(was) = edit.base.clone() {
            edit.pin(draft, was);
        }
        edit.pin(result.clone(), theirs.clone());
        let field = edit.field.clone();
        field.update(cx, |field, cx| field.replace_all(result.clone(), window, cx));
        edit.dirty = result != theirs.text;
        edit.base = Some(theirs);
        // A look at the disk that was out was for the file as it was shown: it is made again, for what the text stands on now.
        let owed = edit.work.take().is_some() || edit.look_owed;
        edit.epoch += 1;
        edit.say(
            tr_n!(
                carried,
                "Carried {n} change onto the file. Undo brings your text back.",
                "Carried {n} changes onto the file. Undo brings your text back."
            ),
            Mood::Plain,
            &result,
        );
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
        if owed {
            self.preview_edit_look(cx);
        }
        cx.notify();
    }

    /// The button `Overwrite`: the person's text is the one that is kept. The file as it is now is what the text is written over, and it is looked at again as it is written.
    pub(in crate::workspace) fn preview_edit_overwrite(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        let Stage::Apart(Apart::Changed { theirs: Some(theirs), .. }) = &edit.stage else { return };
        let theirs = theirs.clone();
        let typed = Self::edit_text(edit, cx);
        edit.dirty = theirs.text != typed;
        edit.base = Some(theirs);
        edit.stage = Stage::Editing;
        edit.work = None;
        edit.look_owed = false;
        self.preview_edit_save(cx);
    }

    /// The button `Reload`: the text that the person made is let go and the file as it is now is taken, after a second press.
    pub(in crate::workspace) fn preview_edit_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        let Stage::Apart(Apart::Changed { theirs: Some(theirs), .. }) = &edit.stage else { return };
        if edit.sure != Some(Sure::Reload) {
            edit.sure = Some(Sure::Reload);
            cx.notify();
            return;
        }
        let theirs = theirs.clone();
        let text = theirs.text.clone();
        let field = edit.field.clone();
        field.update(cx, |field, cx| field.set_value(text.clone(), window, cx));
        edit.base = Some(theirs);
        edit.stage = Stage::Editing;
        edit.dirty = false;
        edit.sure = None;
        edit.pinned.clear();
        // A look at the disk that was out was for the file as it was shown: it is made again, and a file that was written since is taken as well.
        let owed = edit.work.take().is_some() || edit.look_owed;
        edit.epoch += 1;
        edit.say(tr!("Loaded the file as it is on the disk.").to_string(), Mood::Plain, &text);
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
        if owed {
            self.preview_edit_look(cx);
        }
        cx.notify();
    }

    /// The button `Discard`: the text that was changed is let go, after a second press, and the file is read as before.
    pub(in crate::workspace) fn preview_edit_discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let Some(edit) = preview.edit.as_mut() else { return };
        if edit.sure != Some(Sure::Discard) {
            edit.sure = Some(Sure::Discard);
            cx.notify();
            return;
        }
        preview.edit = None;
        window.focus(&self.peek_focus.clone(), cx);
        self.preview_follow(true, cx);
        cx.notify();
    }

    /// The button `Done` of a text that has no change that is not saved: the file is read as before.
    pub(in crate::workspace) fn preview_edit_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        if preview.edit.as_ref().is_none_or(|edit| edit.dirty || !matches!(edit.stage, Stage::Editing)) {
            return;
        }
        preview.edit = None;
        window.focus(&self.peek_focus.clone(), cx);
        self.preview_follow(true, cx);
        cx.notify();
    }

    /// The text that was kept when this file was put away comes back with the file: the field, with its cursor, its selection, its place and its undo, takes the keyboard, and the disk is
    /// looked at again, since the file may have been written while it was away.
    pub(in crate::workspace) fn preview_edit_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.files.card.preview.as_ref().map(|preview| preview.path.clone()) else { return };
        let Some(edit) = self.files.card.drafts.take(&path) else { return };
        // A comparison stands in the place of the field, which is not drawn then, and a key goes to nothing there: the keyboard is on the viewer, as it was when the comparison was made.
        let focus = if edit.comparing() { self.peek_focus.clone() } else { edit.field.focus_handle(cx) };
        if let Some(preview) = self.files.card.preview.as_mut() {
            preview.edit = Some(edit);
        }
        window.focus(&focus, cx);
        self.preview_edit_look(cx);
    }

    /// The keys of a file whose text is being changed. The field has the rest: arrows, space and every letter are its own and are never taken here. Command-S saves; Esc steps back, from
    /// a second press that was asked for, from the comparison, and then puts the file away (a text that was changed is kept).
    pub(super) fn preview_edit_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = &event.keystroke.modifiers;
        if key == "s" && modifiers.secondary(cx) && !modifiers.shift && !modifiers.alt {
            cx.stop_propagation();
            self.preview_edit_save(cx);
            return;
        }
        if key != "escape" {
            return;
        }
        cx.stop_propagation();
        let Some(edit) = self.files.card.preview.as_mut().and_then(|preview| preview.edit.as_mut()) else { return };
        if edit.sure.take().is_some() {
            cx.notify();
        } else if edit.comparing() {
            self.preview_edit_back(window, cx);
        } else {
            self.preview_close(window, cx);
        }
    }

    /// Types as the input method would into the text that is being changed, when the keyboard is in it (what a script's `type` does, `Workspace::type_text`); false where it is not,
    /// and the words go on to the next place.
    pub(in crate::workspace) fn preview_edit_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = self.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).filter(|edit| matches!(edit.stage, Stage::Editing)).map(|edit| edit.field.clone());
        let Some(field) = field.filter(|field| field.focus_handle(cx).is_focused(window)) else { return false };
        field.update(cx, |field, cx| field.replace(text, window, cx));
        true
    }
}

/// What the shell's tests need of a window to hold text that was changed and not saved (`shell/unsaved_text_quit_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// A text of the file at `path` that was changed and not saved, put away as a window that was closed over it would hold it. Nothing is read: the file is not what the test is about.
    pub(crate) fn unsaved_text_for_test(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).submit_on_enter(false));
        let typing = cx.subscribe_in(&field, window, |this, field, event: &InputEvent, _, cx| this.edit_heard(field, event, cx));
        let edit = Edit {
            field,
            base: None,
            stage: Stage::Editing,
            dirty: true,
            said: None,
            sure: None,
            window: window.window_handle(),
            epoch: 0,
            _typing: typing,
            work: None,
            look_owed: false,
            pinned: Vec::new(),
        };
        self.files.card.drafts.keep(path.to_path_buf(), edit);
    }

    /// A text of the file at `path` as `unsaved_text_for_test` puts it away, but standing on a file that held `base`, as a read leaves it: the field holds `words`, and the text is changed while they are
    /// not what the file held (`edit_heard`), which is what makes a change of the words that keeps their count a change. Nothing is read from a disk, and nothing is written.
    pub(crate) fn unsaved_text_on_a_base_for_test(&mut self, path: &Path, base: &str, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).submit_on_enter(false));
        field.update(cx, |field, cx| field.set_value(words.to_string(), window, cx));
        let typing = cx.subscribe_in(&field, window, |this, field, event: &InputEvent, _, cx| this.edit_heard(field, event, cx));
        let format = quick_edit::Format { encoding: quick_edit::Encoding::Utf8, newline: quick_edit::Newline::Lf };
        let revision = quick_edit::Revision { id: None, len: base.len() as u64, modified: None, hash: quick_edit::hash_of(base.as_bytes()) };
        let edit = Edit {
            field,
            base: Some(Base { text: base.to_string(), format, revision, mode: 0o644 }),
            stage: Stage::Editing,
            dirty: words != base,
            said: None,
            sure: None,
            window: window.window_handle(),
            epoch: 0,
            _typing: typing,
            work: None,
            look_owed: false,
            pinned: Vec::new(),
        };
        self.files.card.drafts.keep(path.to_path_buf(), edit);
    }

    /// The words of the text of the file at `path` that was put away are written over by `words`, as the input method does: the field says that it changed, and the text works out whether it differs from
    /// what the file held (`edit_heard`). Nothing happens for a path that holds no text.
    pub(crate) fn type_over_unsaved_text_for_test(&mut self, path: &Path, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.files.card.drafts.find(path).map(|edit| edit.field.clone()) else { return };
        field.update(cx, |field, cx| field.replace_all(words.to_string(), window, cx));
    }
}

// A carry that is taken back by an undo, and the answers that come late for a text that stands on another file.
#[cfg(all(test, feature = "offscreen"))]
mod carry_back_tests;

// A text that is open or was put away, whose file another program renamed over with one of the same size and time: the next look, the comparison, and the way back.
#[cfg(all(test, feature = "offscreen"))]
mod same_size_tests;
