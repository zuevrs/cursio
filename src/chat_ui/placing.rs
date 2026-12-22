//! Pictures in the words of the field, on the window's side: where a picture that is pasted, dropped or picked goes in the words, and what the field says of the files that stand in them.
//!
//! The plain part (the labels, the order of the files, the places that wait for a slow picture) is `inline_media.rs`. Here the field is asked where the caret is, a chip is written there for
//! each picture that went along (`write_place`), and the files that a chip names are told from the others, so that the row over the field and its list hold only the files that no chip names
//! (`unplaced`): a file is never drawn twice. Whether a file is placed is read from the chips that the words hold, never kept apart from them, so a chip that Undo brings back brings the picture
//! back to its place, and a chip that is taken out of the words leaves its file in the row.

use super::*;
use crate::inline_media::{self, Anchors, Place};
use gpui_kit::component::input::InlineToken;
use std::collections::HashSet;
use std::ops::Range;

/// What a Thread keeps of the pictures that are to stand in its words.
pub(super) struct Placing {
    /// The window that the Thread is in, for the pictures that come when no press is going on (a photo that was being made into one that agents take).
    window: gpui_kit::AnyWindowHandle,
    /// Where the pictures that are on their way are to go.
    anchors: Anchors,
    /// The words as they stood when the places last looked at them: what changed since is what the places move by. Kept only while a place waits.
    words: Option<String>,
    /// The place that each file of the gesture that is attaching them holds, by the path it was given as, until `attach_judged` takes the ones that are being made.
    held: HashMap<PathBuf, u64>,
    /// The files that are attached and have a place that is not written yet: the row does not draw them for the moment between, or they would be drawn there and then jump.
    waiting: HashSet<String>,
    /// How many drafts have gone from the field (`forget`): a picture that is being made is of the draft that was there when it was asked for, and is not put on another that came after.
    drafts_gone: u64,
    /// The pictures that the x took off while they stood in the words, each with the place it had among the files: the field's Undo gives the chip back, and the file has to come with it
    /// (`pictures_return`). Let go of with the draft.
    taken_off: Vec<Off>,
    /// The pictures that the field's Undo gave back after the x, until the next step of the field that is not their Redo: Redo takes the chip out of the words again, and the file goes off with it
    /// (`redo_returned`), to be given back by the Undo after that. Let go of with the draft.
    returned: Vec<Off>,
    /// The files that the field's Undo gave back to the row after their x, the last one last, each with the files and the words as that Undo left them: Redo takes the last off again
    /// (`take_off_again`) while the draft is still so, and a letter or a paste ends them (an Undo or a Redo of the field does not: `step_of_history`). Let go of with the draft.
    row_returned: Vec<RowBack>,
    /// An Undo or a Redo is on its way to the field, and the change that it makes is a step of the field's history and not a new edit, until the effects of the press are over.
    stepping: bool,
    /// What was last cut from the words with pictures standing in them (`remember_cut`), until it is pasted or the draft goes.
    cut: Option<Cut>,
    /// The files that the x took off the message that the box edits, with the words that stood before and after it: the box's own Undo gives the labels back and its Redo takes them out again, and
    /// the files go with them (`edit_files_follow`). Let go of with the box.
    edit_taken: Vec<EditTaken>,
    /// The chips that were written over words that the field took as a step of its own, which took a step each after it (`chips_written`), while nothing else was done to the field: Undo and Redo
    /// take or give all of them in one press (`undo_together`, `redo_together`).
    together: Option<Together>,
}

/// Words that were cut with pictures in them: the words as the clipboard was given them, and where in them each picture stood.
#[derive(Clone)]
struct Cut {
    words: String,
    pictures: Vec<(Range<usize>, String)>,
}

/// The words of the field and where the chips stand in them.
type Doc = (String, Vec<crate::scrollsave::SavedChip>);

/// The steps of the field that a paragraph and its chips took (a paragraph that was pasted, a message that came back to the field): one for the words, and one for each chip that was written over
/// them. The field's Undo takes one step, which would leave the words with the picture a word that says `[Attachment]`, so the press takes them all.
struct Together {
    /// How many steps the chips took, after the step of the words.
    chips: usize,
    /// The field as the last chip left it.
    after: Doc,
    /// The field as the Undo of all of them left it, once it did: the field that Redo gives them back to.
    before: Option<Doc>,
    /// Whether the presses of an Undo or a Redo of them are under way. The field changes while they are, and that is not an edit of anyone's.
    going: bool,
}

/// A picture that the x took off the field while its chip stood in the words.
struct Off {
    /// Where the file stood among the files.
    at: usize,
    file: Attached,
    /// The field with the chip in its words, and as the x left it without the chip: the steps of Undo and Redo are told from the fields that they leave.
    with: Doc,
    without: Doc,
}

/// A file that the field's Undo gave back to the row after the x of its thumbnail.
struct RowBack {
    path: String,
    /// The paths of the files, and the words of the field, as the Undo left them.
    kept: Vec<String>,
    doc: Doc,
}

/// A file that the x took off the message in the box, when its label went out of the words with it.
struct EditTaken {
    /// The message that the box edits.
    ix: usize,
    /// Where the file stood among the files of the box.
    at: usize,
    path: String,
    /// The words of the box before the x took the label out of them, and after.
    before: String,
    after: String,
    /// Whether the file is among the files of the box again, as the words went back to `before`.
    back: bool,
}

impl Placing {
    pub(super) fn new(window: gpui_kit::AnyWindowHandle) -> Placing {
        Placing {
            window,
            anchors: Anchors::default(),
            words: None,
            held: HashMap::new(),
            waiting: HashSet::new(),
            drafts_gone: 0,
            taken_off: Vec::new(),
            returned: Vec::new(),
            row_returned: Vec::new(),
            stepping: false,
            cut: None,
            edit_taken: Vec::new(),
            together: None,
        }
    }

    /// The box that edits a message is gone: what its x took off is final.
    pub(super) fn forget_edit(&mut self) {
        self.edit_taken.clear();
    }

    /// The count of drafts that have gone from the field, to be read when a picture is asked for and again when it is made.
    pub(super) fn drafts_gone(&self) -> u64 {
        self.drafts_gone
    }

    /// The place that the file given as `path` holds, taken out of the gesture: the picture is being made, and its place goes with it.
    pub(super) fn take_held(&mut self, path: &Path) -> Option<u64> {
        self.held.remove(path)
    }

    /// A place that waited for a picture that did not come, or that is no use now.
    pub(super) fn give_up(&mut self, id: u64) {
        self.anchors.release(id);
        if self.anchors.is_empty() {
            self.words = None;
        }
    }

    /// The words that the places were for are gone (the field was emptied, a draft was brought back): no picture that is on its way has a place in them.
    pub(super) fn forget(&mut self) {
        self.anchors.clear();
        self.held.clear();
        self.waiting.clear();
        self.words = None;
        self.drafts_gone += 1;
        self.taken_off.clear();
        self.returned.clear();
        self.row_returned.clear();
        self.cut = None;
        self.together = None;
    }
}

/// What a request that was kept says to the agent when it is sent again: its words with the chips it was kept with (`unsent.rs`), as `ChatView::said_now` tells them from the field.
pub(super) fn said_by_chips(words: &str, chips: &[crate::scrollsave::SavedChip], files: &[String]) -> inline_media::Said {
    let places: Vec<Place> = chips.iter().filter_map(|chip| Some(Place { range: chip.start..chip.end, path: inline_media::path_of(&chip.id)?.to_string() })).collect();
    inline_media::said(words, &places, files)
}

/// The chips to write into the words that `inline_media::back_to_draft` made of a message that is taken back: where each picture stood, by the id of its token.
pub(super) fn chips_of(places: &[Place]) -> Vec<crate::scrollsave::SavedChip> {
    places
        .iter()
        .map(|place| crate::scrollsave::SavedChip { start: place.range.start, end: place.range.end, id: inline_media::token_id(&place.path), label: inline_media::CHIP_WORDS.to_string() })
        .collect()
}

/// Whether the file at `path` is one that stands in the words: a picture, which the row draws as a thumbnail. A file that is drawn as a card, or what a mention read, stays in the row.
fn stands_in_words(path: &str) -> bool {
    media_row::look_of(path, false) == media_row::Shape::Thumb
}

/// The pictures among `files`, the files of a message that is taken back into the field, whose files are not there any more, in the order that they stand in. The disk is asked once for all of them
/// (`view_draft::draft_weights`); one that does not answer in a blink puts back none, as one that has lost them does, and the card of such a file is made whole again when the message is sent
/// (`refuses_missing`).
pub(super) fn pictures_not_there(files: &[String]) -> Vec<String> {
    let pictures: Vec<String> = files.iter().filter(|path| stands_in_words(path.as_str())).cloned().collect();
    if pictures.is_empty() {
        return pictures;
    }
    let weights = view_draft::draft_weights(&pictures);
    pictures.into_iter().filter(|path| !weights.contains_key(path)).collect()
}

impl ChatView {
    /// The chips of the field that name a file, where they stand, in the order they stand in.
    pub(super) fn placed_chips(&self, cx: &App) -> Vec<Place> {
        self.composer
            .read(cx)
            .tokens()
            .iter()
            .filter_map(|span| Some(Place { range: span.range(), path: inline_media::path_of(span.token().id())?.to_string() }))
            .collect()
    }

    /// The pictures of a message that is taken back whose files are not there (`gone`, from `pictures_not_there`) are put among the files as the card of a file that is not there (`draft_missing`),
    /// each in the place that it had among the files of the message, which begin at `from` among the files of the field. Its chip is written into the words after them (`write_chips_over`)
    /// where it stood, and the message does not go until the card is taken off or the file is attached again.
    pub(super) fn keep_gone_pictures(&mut self, files: &[String], gone: &[String], from: usize) {
        for (at, path) in files.iter().enumerate() {
            if !gone.contains(path) || self.files.iter().any(|file| file.path == *path) {
                continue;
            }
            self.keep_missing(path.clone());
            if let Some(card) = self.files.pop() {
                self.files.insert((from + at).min(self.files.len()), card);
            }
        }
    }

    /// A chip of a picture that no file of the field stands behind (a draft that an earlier build kept after it let go of a file that was gone): the file is asked of the disk, and it is attached
    /// again where it is back and there is room for it, or stands as the card of a file that is not there where it is not (`draft_missing`). The words and the places of the chips stay as they are.
    pub(super) fn heal_chips_without_files(&mut self, cx: &App) {
        // A file that the slot of `draft_stash` holds is the slot's, not the field's: it is not asked for here.
        let aside: Vec<String> = self.stash.iter().flat_map(|stash| stash.files.iter().map(|file| file.path.clone())).collect();
        let mut wanted: Vec<String> = Vec::new();
        for place in self.placed_chips(cx) {
            if !self.files.iter().any(|file| file.path == place.path) && !aside.contains(&place.path) && !wanted.contains(&place.path) {
                wanted.push(place.path);
            }
        }
        if wanted.is_empty() {
            return;
        }
        let weights = view_draft::draft_weights(&wanted);
        for path in wanted {
            match weights.get(&path) {
                Some(&(size, lines)) => {
                    if self.room_for(&path) {
                        self.files.push(Attached { path, size, lines, pill: None });
                    }
                }
                None => self.keep_missing(path),
            }
        }
    }

    /// The places, among the files that go along, of the files that no chip of the words names: the ones that the row over the field and its list hold. A file whose chip is in the words is in
    /// the words and nowhere else.
    pub(super) fn unplaced(&self, cx: &App) -> Vec<usize> {
        let placed = self.placed_chips(cx);
        (0..self.files.len()).filter(|&at| !placed.iter().any(|place| place.path == self.files[at].path) && !self.picture_places.waiting.contains(&self.files[at].path)).collect()
    }

    /// What the field says to the agent: its words with a label where a picture stands, and the files in the order that the labels count (`inline_media::said`). `raw` is the field's words as
    /// they are in the field, not cut or indented, for the places of the chips are places in them.
    pub(super) fn said_now(&self, raw: &str, cx: &App) -> inline_media::Said {
        let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        inline_media::said(raw, &self.placed_chips(cx), &files)
    }

    /// Where a picture that goes along with this gesture is written: the end of what is selected, on whole letters. None where the field has no words, which is where a picture has no words to
    /// stand beside, and goes in the row over the field as it always did.
    fn spot_for_pictures(&self, cx: &App) -> Option<usize> {
        let field = self.composer.read(cx);
        let text = field.value();
        (!text.trim().is_empty()).then(|| inline_media::snap(&text, field.selected_range().end))
    }

    /// `attach`, for a paste or a drop: the pictures that go along are written into the words at the caret, one after the other in the order they were given, where the field has words
    /// (`spot_for_pictures`). What goes along is as `attach` says; only where it stands is new.
    pub(super) fn attach_in_words(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) -> Taken {
        let spot = self.spot_for_pictures(cx);
        self.attach_at(paths, spot, window, cx)
    }

    /// A pick of files is asked for: the place that the caret is at now is held, so that what is picked goes there whatever the person does while the list of files is open (`attach_picked`).
    pub(super) fn begin_pick(&mut self, cx: &App) -> Option<u64> {
        let spot = self.spot_for_pictures(cx)?;
        let now = self.composer.read(cx).value().to_string();
        self.picture_places.words.get_or_insert(now);
        Some(self.picture_places.anchors.hold(spot))
    }

    /// The files that a pick gave, with the place that `begin_pick` held: where the words were left, that place is where the pictures go.
    pub(super) fn attach_picked(&mut self, paths: &[PathBuf], held: Option<u64>, window: &mut Window, cx: &mut Context<Self>) -> Taken {
        let now = self.composer.read(cx).value().to_string();
        let spot = held.and_then(|id| {
            let at = self.picture_places.anchors.place_of(id, &now);
            self.picture_places.give_up(id);
            at
        });
        let spot = spot.filter(|_| !now.trim().is_empty());
        self.attach_at(paths, spot, window, cx)
    }

    /// `attach` with the place in the words (`spot`) that the pictures among the files go to, in the order that the files were given. A picture that has to be made first (`make_pictures`) takes its
    /// place when it is done, wherever the caret is by then; a file that is no picture, or is refused, takes none.
    fn attach_at(&mut self, paths: &[PathBuf], spot: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> Taken {
        let Some(spot) = spot.filter(|_| !paths.is_empty()) else {
            return self.attach_judged(paths, true, cx);
        };
        // A place for each, asked for now and in order, so that two of them at one spot stand in the order they were given whichever is ready first.
        let now = self.composer.read(cx).value().to_string();
        self.picture_places.words.get_or_insert(now);
        let asked: Vec<(PathBuf, u64)> = paths.iter().map(|path| (path.clone(), self.picture_places.anchors.hold(spot))).collect();
        self.picture_places.held = asked.iter().cloned().collect();
        let before = self.files.len();
        let taken = self.attach_judged(paths, true, cx);
        let mut still = std::mem::take(&mut self.picture_places.held);
        for (path, id) in asked {
            // The picture that is being made has taken its place with it (`take_held`).
            if still.remove(&path).is_none() {
                continue;
            }
            match path.to_str() {
                Some(text) if self.files[before..].iter().any(|file| file.path == text) && stands_in_words(text) => self.write_place(id, text, window, cx),
                _ => self.picture_places.give_up(id),
            }
        }
        taken
    }

    /// The chip of the file at `path` is written at the place `id`, which holds where the caret was. A field that cannot hold a chip now (a composition is marked in it) leaves the file where it
    /// is, in the row: nothing is lost for want of a place.
    fn write_place(&mut self, id: u64, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.picture_places.waiting.remove(path);
        let token_id = inline_media::token_id(path);
        let (text, standing) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.tokens().iter().any(|span| **span.token().id() == *token_id))
        };
        // A file is in one place: a chip of it that stands already keeps it.
        let at = if standing || !self.files.iter().any(|file| file.path == path) { None } else { self.picture_places.anchors.place_of(id, &text) };
        let Some(at) = at else {
            self.picture_places.give_up(id);
            cx.notify();
            return;
        };
        let token = InlineToken::new(token_id, inline_media::CHIP_WORDS);
        // What this writes is not a change for the other places to be told of: `settle` moves them as far as it goes. The words that the places look back at are the words as they will be, so that
        // the field's own word that it changed (which comes now or after this) finds nothing to move by.
        let predicted = format!("{}{}{}", &text[..at], inline_media::CHIP_WORDS, &text[at..]);
        let kept = self.picture_places.words.replace(predicted);
        let written = self.composer.update(cx, |composer, cx| composer.replace_range_with_token(at..at, token, window, cx));
        if written.is_ok() {
            self.picture_places.anchors.settle(id, at, inline_media::CHIP_WORDS.len());
            let now = self.composer.read(cx).value().to_string();
            self.picture_places.words = (!self.picture_places.anchors.is_empty()).then_some(now);
            self.draft_edited = true;
            self.draft_touch(cx);
        } else {
            self.picture_places.words = kept;
            self.picture_places.give_up(id);
        }
        cx.notify();
    }

    /// A picture that was being made is ready and goes along: it takes the place that was held for it when it was asked for, where the window is up to write it. A picture that did not come
    /// gives its place up (`give_up`).
    pub(super) fn place_when_ready(&mut self, id: Option<u64>, ready: &Path, cx: &mut Context<Self>) {
        let Some(id) = id else { return };
        let Some(path) = ready.to_str().filter(|path| stands_in_words(path) && self.files.iter().any(|file| file.path == *path)).map(str::to_string) else {
            self.picture_places.give_up(id);
            return;
        };
        self.picture_places.waiting.insert(path.clone());
        self.with_window(cx, move |this, window, cx| this.write_place(id, &path, window, cx));
    }

    /// Runs `job` with the window that this Thread is in, a moment after, for what comes when no press of the window is going on.
    fn with_window(&self, cx: &mut Context<Self>, job: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static) {
        let (handle, this) = (self.picture_places.window, cx.weak_entity());
        cx.spawn(async move |_, cx| {
            handle
                .update(cx, move |_, window, cx| {
                    this.update(cx, |this, cx| job(this, window, cx)).ok();
                })
                .ok();
        })
        .detach();
    }

    /// The words of the field changed: the places that wait for a picture move as the change says. Nothing is read where no place waits.
    pub(super) fn placing_follows(&mut self, cx: &App) {
        if self.picture_places.anchors.is_empty() {
            self.picture_places.words = None;
            return;
        }
        let now = self.composer.read(cx).value();
        let before = self.picture_places.words.get_or_insert_with(|| now.to_string());
        if let Some((replaced, len)) = inline_media::change_between(before, &now) {
            self.picture_places.anchors.changed(replaced, len);
        }
        *before = now.to_string();
    }

    /// The file at `path` is not to go along: the chip that stands for it in the words goes out of them too, where the window is up to take it out. A file that has no chip is left alone.
    pub(super) fn unplace_chip_of(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.placed_chips(cx).iter().any(|place| place.path == path) {
            return;
        }
        let path = path.to_string();
        self.with_window(cx, move |this, window, cx| {
            this.take_chip_out_of_words(&path, window, cx);
        });
    }

    /// The chip of the file at `path` is taken out of the words as a Backspace after it would take it, and the keyboard stays where it was.
    fn take_chip_out_of_words(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = self.composer.read(cx);
        let Some(range) = field.tokens().iter().find(|span| inline_media::path_of(span.token().id()) == Some(path)).map(|span| span.range()) else { return false };
        // The editor counts in UTF-16 units.
        let text = field.value().to_string();
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(range.start)..units(range.end);
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), "", window, cx));
        cx.notify();
        true
    }

    /// The x of a picture that stands in the words: the picture is taken off, and its chip is taken out of the words as a Backspace after it would take it. The field's Undo gives the chip back,
    /// and the picture comes with it (`pictures_return`): what the x took off is what the person had.
    pub(super) fn detach_placed(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.files.iter().position(|file| file.path == path).map(|at| (at, self.files[at].clone()));
        let with = self.doc_of(cx);
        let out = self.take_chip_out_of_words(path, window, cx);
        if let Some((at, file)) = was {
            self.detach(at, cx);
            if out {
                let without = self.doc_of(cx);
                // As many as a message carries are kept, as `detach` keeps the files of the row: the oldest goes first.
                if self.picture_places.taken_off.len() >= MOST_FILES {
                    self.picture_places.taken_off.remove(0);
                }
                // This x is a step of its own: what an Undo gave back before it is not what a Redo takes off now.
                self.picture_places.returned.retain(|off| off.file.path != file.path);
                self.picture_places.taken_off.push(Off { at, file, with, without });
            }
        }
        // The keyboard is the field's, as after the x of any chip.
        window.focus(&self.focus, cx);
    }

    /// The field gave a chip back that the x had taken out of the words (its Undo): the file that the x took off goes among the files again, in the place it had, so that the chip is the picture and
    /// not a word that says `[Attachment]` while nothing goes along. A file that is not there any more comes back as the card of one that is not (`draft_missing`), as it does in a draft that is
    /// read again: the words and the picture's place are kept, and the message does not go until the card is taken off or the file is back. What was taken off is let go of once its chip is not to come
    /// back (a new draft, a message that was sent), and a file that was attached again in the meantime is not put twice.
    pub(super) fn pictures_return(&mut self, cx: &mut Context<Self>) {
        if self.picture_places.taken_off.is_empty() {
            return;
        }
        let standing: Vec<String> = self.placed_chips(cx).into_iter().map(|place| place.path).collect();
        let all = std::mem::take(&mut self.picture_places.taken_off);
        let mut returned = false;
        // From the last that was taken off, so that two that come back together are among the files as they were.
        for off in all.into_iter().rev() {
            if !standing.contains(&off.file.path) {
                self.picture_places.taken_off.insert(0, off);
                continue;
            }
            if self.files.iter().any(|kept| kept.path == off.file.path) || !self.room_for(&off.file.path) {
                continue;
            }
            let at = off.at.min(self.files.len());
            if crate::stuck_disk::is_file_in("undo", Path::new(&off.file.path)) == Some(false) {
                // The card of a file that is not there, as a draft that is read again has it, put in the place the file had.
                self.keep_missing(off.file.path.clone());
                if let Some(card) = self.files.pop() {
                    self.files.insert(at, card);
                }
            } else {
                self.files.insert(at, off.file.clone());
            }
            // The Redo after this Undo takes the chip out of the words again, and the picture has to go off with it (`redo_returned`).
            self.picture_places.returned.retain(|kept| kept.file.path != off.file.path);
            if self.picture_places.returned.len() >= MOST_FILES {
                self.picture_places.returned.remove(0);
            }
            self.picture_places.returned.push(off);
            returned = true;
        }
        if returned {
            self.draft_save_now(cx);
            cx.notify();
        }
    }

    /// Redo, where the field is as the Undo of an x left it (`returned`): the key is the field's own and takes the chip out of the words again, and the picture goes off with it as soon as that is
    /// done (`pictures_go_again`), as it did at the x. Where the field is not so, a letter was typed since, or the words are another draft's, the key is the field's own and nothing else.
    pub(super) fn redo_returned(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picture_places.returned.is_empty() {
            return;
        }
        let now = self.doc_of(cx);
        let paths: Vec<String> = self.picture_places.returned.iter().filter(|off| off.with == now).map(|off| off.file.path.clone()).collect();
        if !paths.is_empty() {
            cx.defer_in(window, move |this, _, cx| this.pictures_go_again(&paths, cx));
        }
    }

    /// The field's Redo of an x is done: where the field is as the x left it, the picture whose chip went out of the words goes off the message again, in the place it had for the Undo after this one. A
    /// field that is not so (the key did something else) leaves the picture where it is.
    fn pictures_go_again(&mut self, paths: &[String], cx: &mut Context<Self>) {
        let now = self.doc_of(cx);
        let mut gone = false;
        for path in paths {
            let Some(ix) = self.picture_places.returned.iter().position(|off| off.file.path == *path && off.without == now) else { continue };
            let off = self.picture_places.returned.remove(ix);
            let Some(at) = self.files.iter().position(|file| file.path == *path) else { continue };
            self.files.remove(at);
            // The card of a file that was not there goes with it (`draft_missing`).
            self.missing.forget(path);
            if self.picture_places.taken_off.len() >= MOST_FILES {
                self.picture_places.taken_off.remove(0);
            }
            self.picture_places.taken_off.push(Off { at, ..off });
            gone = true;
        }
        if gone {
            self.draft_edited = true;
            self.draft_save_now(cx);
            self.settle_refusals(cx);
            cx.notify();
        }
    }

    /// The field's Undo gave the file at `path` back to the row after the x of its thumbnail (`put_back_chip`): Redo, straight after it, takes the file off again (`take_off_again`).
    pub(super) fn row_picture_back(&mut self, path: &str, cx: &App) {
        let kept: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let doc = self.doc_of(cx);
        if self.picture_places.row_returned.len() >= MOST_FILES {
            self.picture_places.row_returned.remove(0);
        }
        self.picture_places.row_returned.push(RowBack { path: path.to_string(), kept, doc });
    }

    /// Redo, straight after the Undo that gave a file back to the row after its x (`row_picture_back`): the file goes off again as it did at the x, and the Undo after it gives it back once more. Where the
    /// draft is not as that Undo left it (another file was put on or taken off, the words are another draft's) the key is the field's own and nothing else.
    pub(super) fn take_off_again(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(back) = self.picture_places.row_returned.last() else { return false };
        let as_left = {
            let now: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
            now == back.kept && self.doc_of(cx) == back.doc
        };
        let at = self.files.iter().position(|file| file.path == back.path);
        match at {
            Some(at) if as_left => {
                self.picture_places.row_returned.pop();
                self.detach(at, cx);
                true
            }
            // The key is the field's own: it may take the draft to the place where the file waits for its Redo.
            _ => false,
        }
    }

    /// An Undo or a Redo goes on to the field: the change that it makes is told from a letter that is typed (`together_follows`) until the effects of the press are over. The change is told after the
    /// first of the two steps below and the flag is let go of after the second, so a press that changes nothing leaves nothing behind.
    pub(super) fn step_of_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picture_places.stepping = true;
        cx.defer_in(window, |_, window, cx| cx.defer_in(window, |this, _, _| this.picture_places.stepping = false));
    }

    /// Words are about to be cut out of the field. The field puts the words alone on the clipboard, and a picture that stood in them is a chip that goes out of them (its file stays among the files, and
    /// the row draws it). What is kept here is which pictures stood where in those words, until the same words are pasted (`paste_cut_pictures`): a paragraph that is moved takes its pictures with it.
    pub(super) fn remember_cut(&mut self, cx: &App) {
        let field = self.composer.read(cx);
        let selected = field.selected_range();
        let pictures: Vec<(Range<usize>, String)> = self
            .placed_chips(cx)
            .into_iter()
            .filter(|place| selected.start <= place.range.start && place.range.end <= selected.end)
            .map(|place| (place.range.start - selected.start..place.range.end - selected.start, place.path))
            .collect();
        let words = field.value().get(selected).map(str::to_string);
        self.picture_places.cut = words.filter(|_| !pictures.is_empty()).map(|words| Cut { words, pictures });
    }

    /// Words are about to be pasted. When they are the words that were cut with pictures in them, and those pictures are still among the files with no chip of their own, the field pastes the words as it
    /// always does and the pictures are written into them where they stood (`put_pictures_back`), so that each is the picture it was and the labels count them where they are now. Any other paste is
    /// the field's alone.
    pub(super) fn paste_cut_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cut) = self.picture_places.cut.clone() else { return };
        if cx.read_from_clipboard().and_then(|item| item.text()).as_deref() != Some(cut.words.as_str()) {
            return;
        }
        let at = self.composer.read(cx).selected_range().start;
        cx.defer_in(window, move |this, window, cx| this.put_pictures_back(at, cut, window, cx));
    }

    /// The pictures of `cut` are written as chips into the words that were pasted at `at`, each in its own place and only where the field did paste those words. A picture whose file was taken off
    /// since, or that stands in the words already, stays a word that says `[Attachment]`, as it was pasted: a file is in one place.
    fn put_pictures_back(&mut self, at: usize, cut: Cut, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.composer.read(cx).value().to_string();
        if now.get(at..at + cut.words.len()) != Some(cut.words.as_str()) {
            return;
        }
        let mut put = 0;
        // A chip is written with the caret after it, and the words were pasted with the caret at their end: it goes back there.
        let caret = self.composer.read(cx).selected_range();
        for (range, path) in &cut.pictures {
            let standing = self.placed_chips(cx).iter().any(|place| place.path == *path);
            if standing || !self.files.iter().any(|file| file.path == *path) || cut.words.get(range.clone()) != Some(inline_media::CHIP_WORDS) {
                continue;
            }
            let token = InlineToken::new(inline_media::token_id(path), inline_media::CHIP_WORDS);
            let place = at + range.start..at + range.end;
            put += usize::from(self.composer.update(cx, |composer, cx| composer.replace_range_with_token(place, token, window, cx)).is_ok());
        }
        if put > 0 {
            self.composer.update(cx, |composer, cx| composer.set_selected_range(caret, cx));
            self.chips_written(put, cx);
            self.draft_edited = true;
            self.draft_touch(cx);
            cx.notify();
        }
    }

    /// `chips` chips were written over words that the field took as a step of its own, each a step of its own after it: the press that takes them back is to take the words with them
    /// (`undo_together`), and the one that gives them back, all of them (`redo_together`), for as long as nothing else is done to the field.
    fn chips_written(&mut self, chips: usize, cx: &App) {
        self.picture_places.together = Some(Together { chips, after: self.doc_of(cx), before: None, going: false });
    }

    /// The words of the field and where its chips stand in them, as they are now.
    fn doc_of(&self, cx: &App) -> Doc {
        let field = self.composer.read(cx);
        (field.value().to_string(), prompt_chips::kept(field.tokens(), 0))
    }

    /// The field changed, and the steps that were to be taken together are not the last ones unless it is they that changed it: the presses of their Undo or Redo are under way, or the field is as one of
    /// them left it.
    pub(super) fn together_follows(&mut self, cx: &App) {
        // A letter or a paste is the last step now, and not the file that an Undo gave back to the row (`row_picture_back`); a step of Undo or Redo is not a new edit, and the file waits for its Redo.
        if !self.picture_places.stepping {
            self.picture_places.row_returned.clear();
        }
        let Some(together) = self.picture_places.together.as_ref().filter(|together| !together.going) else { return };
        let now = self.doc_of(cx);
        if now != together.after && Some(&now) != together.before.as_ref() {
            self.picture_places.together = None;
        }
    }

    /// Undo, where the last steps of the field are the ones that a paragraph and its chips took and the field is as they left it (`Together`): this press is the field's own and takes the last chip back,
    /// and the presses that follow it take the other chips and the words, so that no word that says `[Attachment]` is left where a picture stood. Whether the field is as they left it is read when the
    /// key is pressed, so that a paste that was followed by a letter, or by the words of a draft that came in, is the field's own Undo and nothing else.
    pub(super) fn undo_together(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(together) = self.picture_places.together.as_ref().filter(|together| !together.going) else { return };
        let chips = together.chips;
        if together.after != self.doc_of(cx) {
            return;
        }
        self.press_together(chips, true, window, cx);
    }

    /// Redo, where the field is as the Undo of such steps left it: the press is the field's own and gives back the words, and the presses that follow it give the chips, so that the paragraph is back
    /// with its pictures in it in one press.
    pub(super) fn redo_together(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(together) = self.picture_places.together.as_ref().filter(|together| !together.going) else { return };
        let chips = together.chips;
        if together.before.as_ref() != Some(&self.doc_of(cx)) {
            return;
        }
        self.press_together(chips, false, window, cx);
    }

    /// `chips` more presses of the key that is down, after this one, each as its own (they come when this one is over, in the order that they were asked for), and then the field is read as they left it.
    fn press_together(&mut self, chips: usize, undo: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(together) = self.picture_places.together.as_mut() {
            together.going = true;
        }
        for _ in 0..chips {
            let key: Box<dyn gpui_kit::Action> = if undo { Box::new(Undo) } else { Box::new(Redo) };
            window.dispatch_action(key, cx);
        }
        cx.defer_in(window, move |this, _, cx| this.together_done(undo, cx));
    }

    /// The presses of an Undo (or a Redo) of steps that were taken together are over: the field as they left it is the one that the next press is read against.
    fn together_done(&mut self, undone: bool, cx: &mut Context<Self>) {
        let now = self.doc_of(cx);
        let Some(together) = self.picture_places.together.as_mut() else { return };
        together.going = false;
        if undone {
            together.before = Some(now);
        } else if now != together.after {
            self.picture_places.together = None;
        }
    }

    /// Chips are written over the words that stand for them, each as a step of the field of its own, with the caret where it was. It is for words that came in as an edit of the field
    /// (`replace_all`, whose step gives the draft that was there back to its Undo), which cannot bring chips with them. A chip is written where the words at its place are the words it stood for and,
    /// for a picture, where its file is among the files: a chip without its file would say `[Attachment]` while nothing goes along. The others stay the words that they are.
    pub(super) fn write_chips_over(&mut self, chips: &[crate::scrollsave::SavedChip], window: &mut Window, cx: &mut Context<Self>) {
        if chips.is_empty() {
            return;
        }
        let (text, caret) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let mut put = 0;
        for chip in chips {
            let Some(words) = text.get(chip.start..chip.end).filter(|words| !words.is_empty()) else { continue };
            if inline_media::path_of(&chip.id).is_some_and(|path| !self.files.iter().any(|file| file.path == path)) {
                continue;
            }
            let token = InlineToken::new(chip.id.clone(), words.to_string()).with_label(chip.label.clone());
            put += usize::from(self.composer.update(cx, |composer, cx| composer.replace_range_with_token(chip.start..chip.end, token, window, cx)).is_ok());
        }
        if put > 0 {
            self.composer.update(cx, |composer, cx| composer.set_selected_range(caret, cx));
            self.chips_written(put, cx);
            self.draft_edited = true;
            self.draft_touch(cx);
            cx.notify();
        }
    }

    /// A file of the message that the box at `ix` changes was taken off (`edit_drop`): the words of the box say it no more. They are put back with the label of that file out of them, where the window
    /// is up to write them. The file is remembered with the words as they stood before and after, for the Undo and the Redo of the box (`edit_files_follow`).
    pub(super) fn edit_unlabel(&mut self, ix: usize, files: usize, file: usize, path: String, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.as_ref().filter(|edit| edit.ix == ix) else { return };
        let words = edit.field.read(cx).value().to_string();
        let after = inline_media::without_label(&words, files, file);
        if after == words {
            return;
        }
        self.with_window(cx, move |this, window, cx| {
            let Some(edit) = this.editing.as_ref().filter(|edit| edit.ix == ix) else { return };
            // Only the words that were looked at are changed: a letter typed in between leaves them as they are.
            if &*edit.field.read(cx).value() != words.as_str() {
                return;
            }
            edit.field.update(cx, |field, cx| field.replace_all(after.clone(), window, cx));
            this.picture_places.edit_taken.push(EditTaken { ix, at: file, path, before: words, after, back: false });
            this.edit_changed(cx);
        });
    }

    /// The words of the box are as they were before the x took the label of a file out of them (its Undo), or as they were after it (its Redo): the file goes back among the files, in the place it had,
    /// or off them again, so that each label names the file that it named. Only words that are the same as those of the x do it: a letter typed in between leaves the files as they are.
    pub(super) fn edit_files_follow(&mut self, cx: &mut Context<Self>) {
        if self.picture_places.edit_taken.is_empty() {
            return;
        }
        let Some((ix, now)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.read(cx).value().to_string())) else { return };
        let Some(edit) = self.editing.as_mut() else { return };
        let mut moved = false;
        // From the last x, so that two that come back together are among the files as they were.
        for taken in self.picture_places.edit_taken.iter_mut().rev().filter(|taken| taken.ix == ix) {
            let present = edit.files.iter().any(|file| *file == taken.path);
            if !taken.back && !present && now == taken.before {
                edit.files.insert(taken.at.min(edit.files.len()), taken.path.clone());
                taken.back = true;
                moved = true;
            } else if taken.back && present && now == taken.after {
                edit.files.retain(|file| *file != taken.path);
                taken.back = false;
                moved = true;
            }
        }
        if moved {
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            cx.notify();
        }
    }

    /// The picture at `was` was drawn on and its copy at `now` took its place among the files (`replace_attached`): the chip that stood for it stands for the copy, in the same place of the words.
    pub(super) fn swap_place(&mut self, was: &str, now: &str, cx: &mut Context<Self>) {
        if !self.placed_chips(cx).iter().any(|place| place.path == was) {
            return;
        }
        let (was, now) = (was.to_string(), now.to_string());
        self.with_window(cx, move |this, window, cx| {
            let found = this.composer.read(cx).tokens().iter().find(|span| inline_media::path_of(span.token().id()) == Some(was.as_str())).map(|span| span.range());
            let Some(range) = found else { return };
            // The copy is told as a picture that stands in the words already, or the row would draw it again.
            let token = InlineToken::new(inline_media::token_id(&now), inline_media::CHIP_WORDS);
            if this.composer.update(cx, |composer, cx| composer.replace_range_with_token(range, token, window, cx)).is_ok() {
                this.draft_edited = true;
                this.draft_touch(cx);
            }
            cx.notify();
        });
    }
}
