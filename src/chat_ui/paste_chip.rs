//! A long text that is pasted into the field of a Thread is not put in the field: it is ONE chip over it, as Claude Code and Codex fold
//! theirs (`build15_paste_chip`; the owner, 2026-10-23, asked what a paste of 20 MB in one line should do, since the field's text area
//! costs a quarter of a second a frame and most of a second a key at that size, and a message of more than 128 KB cannot be sent at all).
//! The text is kept ONCE in a private file (`keep_file`, as the words of an `@` mention are) and the chip stands for it: the file goes along
//! with the message as an attached file does, and the agent opens it as it opens any file. It lives in the temporary folder, which a macOS
//! clears in time and a Windows does not by itself, so the folder is held to a cap (`keep_context_file`), as it is for the file of an element.
//!
//! What is decided (when a paste is long, what the chip is called and what it says, what it shows when it is rested on) is a plain function
//! with a test, at the top; the window's side is under it: `ChatView::paste_chip` (the key), `show_paste` (a press on the chip) and the
//! same two for the box that edits an earlier message.

use super::context::Kind;
use super::*;

/// A paste is folded when it is MORE than this many characters (Codex's own limit). Characters and not bytes: 600 letters of three bytes each
/// are 600 characters, and stay text.
pub(super) const MOST_CHARS: usize = 1_000;

/// Whether a text is long enough to be folded. It counts no further than the one character past the limit, so that a text of 20 MB is
/// told as quickly as one of 2 KB.
pub(super) fn is_long(words: &str) -> bool {
    words.chars().nth(MOST_CHARS).is_some()
}

/// The chip that the last long paste made, with the paths of the chips that stood beside it: while the chips are as that paste left them and no letter was typed since (`composer_changed`
/// forgets it), the paste is the last thing that was done to the draft, and Undo takes its chip away. This is the rule of the pill that Cursor makes of a long paste, which the Undo of its
/// field takes away as the last step it made, once, and the next Undo is the field's own.
#[derive(Debug, PartialEq)]
pub(super) struct Pasted {
    path: String,
    beside: Vec<String>,
}

impl Pasted {
    /// The paste that made the last of `files`, which is the chip that a paste puts after the others.
    pub(super) fn of(files: &[String]) -> Option<Pasted> {
        let (path, beside) = files.split_last()?;
        Some(Pasted { path: path.clone(), beside: beside.to_vec() })
    }

    /// Where the chip stands in `files` now, when it is still the last of them and the others are as they were: none once a chip was put on after it, or taken off, or another is taken
    /// for it.
    pub(super) fn place(&self, files: &[String]) -> Option<usize> {
        let (last, beside) = files.split_last()?;
        (*last == self.path && beside == self.beside.as_slice()).then_some(files.len() - 1)
    }

    /// Whether the chips of the field are exactly the ones that stood beside this paste's chip, so that the chip that Undo took away can stand after them again (Redo): none of them put on or
    /// taken off since, and none put in its place.
    pub(super) fn can_come_back_after(&self, files: &[String]) -> bool {
        files == self.beside.as_slice()
    }
}

/// What ⇧⌘V puts in the field as it is: up to this many bytes and this many lines, which is what the field's text area takes without a slowing
/// that a person feels (a text of 20 MB in one line costs it a quarter of a second a frame). Over either, the words are kept as a file under a
/// chip, as ⌘V keeps long words, and a line says so (`ChatView::paste_big_as_file`).
const MOST_BYTES_AS_TEXT: usize = 1 << 20;
const MOST_LINES_AS_TEXT: usize = 10_000;

/// Whether words are too many for the field to take as they are: more than a megabyte, or more than ten thousand lines (a last line that has no
/// end counts, as it does for an editor). It looks no further than the limit.
pub(super) fn too_big_for_the_field(words: &str) -> bool {
    if words.len() > MOST_BYTES_AS_TEXT {
        return true;
    }
    let ends = words.bytes().filter(|&byte| byte == b'\n').take(MOST_LINES_AS_TEXT + 1).count();
    let open_last_line = !words.is_empty() && !words.ends_with('\n');
    ends + usize::from(open_last_line) > MOST_LINES_AS_TEXT
}

/// What the line says when words that ⇧⌘V was asked to paste were kept as a file: why, and the key that forces the words, which is the same key
/// again (the keys are said as the menus say them, and on a PC as the chord that `field_keys` binds there).
pub(super) fn big_words() -> String {
    tr_f!("Too large for the field: kept as a file. {} again pastes it as text", crate::keymap::live::chord_or("\u{21e7}\u{2318}V", "ctrl-shift-v"))
}

/// The one quiet line that says how many hidden characters were left out of a paste (`graphemes::without_tags`).
pub(super) fn hidden_words(gone: usize) -> String {
    tr_n!(gone, "{n} hidden character left out of the paste", "{n} hidden characters left out of the paste")
}

/// How many bytes of words the field may hold before they are folded over a chip as a long paste is. The field lays out each byte of its words for as long as they are there (some sixty bytes of
/// layout for each, and more where they were typed key by key: 400 KB held about 25 MB, and 20 to 40 KB typed held 150 to 210 bytes for each), which a paste never costs it. A paste is a chip from
/// `MOST_CHARS`; this is for the words that come into the field some other way: a draft that comes back, a message that is taken back, a burst of keys, a dictation.
pub(super) const FIELD_FOLD_BYTES: usize = 100 * 1024;

/// What the chip of the `number`th pasted text of a message is called, counting from 1: `Pasted text`, `Pasted text 2`, `Pasted text 3`;
/// pictures say `Pasted image 2` the same way.
pub(super) fn name_of(number: usize) -> String {
    if number <= 1 { Kind::Paste.title().to_string() } else { format!("{} {number}", Kind::Paste.title()) }
}

/// What each of the files of one message is called on its card where it is a text that was pasted, by its place among them: the first is
/// `Pasted text`, the next `Pasted text 2`. Every other file is none. The names follow the files that are there: when the first is taken
/// off, the second is the first.
pub(super) fn names(paths: &[&str]) -> Vec<Option<String>> {
    let dir = context_dir();
    let mut seen = 0;
    paths
        .iter()
        .map(|path| {
            (context::kind_of_file(path, &dir) == Some(Kind::Paste)).then(|| {
                seen += 1;
                name_of(seen)
            })
        })
        .collect()
}

/// What the chip says under its name, `312 lines · 14 KB`, in the words of the other chips (`weight_words` says `1 line` for one line and
/// `figures::size_words` says the size): only what is known. The lines are not counted for a file that is read back from the disk when it is over
/// `COUNT_LINES_UP_TO`, and then the size is all there is.
pub(super) fn about(size: Option<u64>, lines: Option<usize>) -> String {
    let lines = lines.and_then(|lines| weight_words(None, Some(lines)));
    [lines, size.map(crate::figures::size_words)].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
}

/// How many lines of the text the chip shows when it is rested on, and how wide each of them may be: what the chip of an element shows.
const TIP_LINES: usize = 8;
const TIP_WIDTH: usize = 100;
/// How much of the text is looked at for those lines: a paste of 20 MB in one line must not be read for eight lines of a hundred characters.
const TIP_READ: usize = 16 << 10;

/// A text of at most `most` characters: longer is cut, with an ellipsis for the last of them, between whole clusters and never in the
/// middle of one. It counts no further than `most` (`graphemes::head` looks at one char more), so a line of 20 MB costs no more than one
/// of a hundred characters.
fn cut(text: &str, most: usize) -> String {
    if text.chars().nth(most).is_none() {
        return text.to_string();
    }
    let mut kept = crate::graphemes::head(text, most.saturating_sub(1)).to_string();
    kept.push('\u{2026}');
    kept
}

/// The first lines of the text, each cut, up to eight of them with a line of an ellipsis after them where there are more: what the person
/// sees when the pointer rests on the chip, so that two chips are told apart. Blank lines are left out and the indent of a line is kept.
/// It looks at the first `TIP_READ` bytes of the text and no more. None where there is nothing to show.
pub(super) fn tip(words: &str) -> Option<String> {
    let mut end = words.len().min(TIP_READ);
    while !words.is_char_boundary(end) {
        end -= 1;
    }
    let mut lines: Vec<String> = Vec::new();
    for line in words[..end].lines().map(str::trim_end).filter(|line| !line.is_empty()) {
        if lines.len() == TIP_LINES {
            lines.push("\u{2026}".to_string());
            break;
        }
        lines.push(cut(line, TIP_WIDTH));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// What the last line of the chip's tooltip says in the field: what a press does, and the key that pastes the same words as text, for the
/// paste with that key is not folded (unless the words are too big for the field, `too_big_for_the_field`). The keys are said as the menus say them (`⇧⌘V`, and on a PC `Ctrl+Shift+V`, the chord that `field_keys` binds there).
pub(super) fn hint() -> String {
    tr_f!("Show in field \u{b7} {} pastes as text", crate::keymap::live::chord_or("\u{21e7}\u{2318}V", "ctrl-shift-v"))
}

/// What the chip says when it is rested on in the field: the first lines of its words, where they are known, and then the hint.
pub(super) fn tip_in_field(path: &str) -> String {
    match preview(path) {
        Some(lines) => format!("{lines}\n{}", hint()),
        None => hint(),
    }
}

/// How many previews are remembered: one past it, they are read again as the chips that need them are drawn.
const MOST_PREVIEWS: usize = 64;

std::thread_local! {
    /// The first lines of a pasted text, by the path of its file (`preview`): a list draws its chips again at every frame, so the file is
    /// read on the first frame that needs its lines and never after, and the paste itself gives them at once.
    static PREVIEWS: RefCell<HashMap<String, Option<String>>> = RefCell::new(HashMap::new());
}

/// The first lines of the text that the file at `path` holds (`tip`), for the chip of a paste that was kept before (a draft that was
/// brought back) or that was sent. It reads the first `TIP_READ` bytes of the file, once.
pub(super) fn preview(path: &str) -> Option<String> {
    if let Some(known) = PREVIEWS.with(|seen| seen.borrow().get(path).cloned()) {
        return known;
    }
    let read = std::fs::File::open(path).ok().and_then(|file| {
        use std::io::Read as _;
        let mut head = Vec::new();
        file.take(TIP_READ as u64).read_to_end(&mut head).ok()?;
        tip(&String::from_utf8_lossy(&head))
    });
    note_preview(path, read.clone());
    read
}

fn note_preview(path: &str, lines: Option<String>) {
    PREVIEWS.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() >= MOST_PREVIEWS {
            seen.clear();
        }
        seen.insert(path.to_string(), lines);
    });
}

/// The chip of a text that was pasted: the glyph of a text, its name (`Pasted text`, `Pasted text 2`: `names`) and under it what is known
/// of its weight (`about`). No badge stands beside the name: the lines and the size are said once, in the line under it.
pub(super) fn paste_card(name: &str, tip: String, size: Option<u64>, lines: Option<usize>, id: (&'static str, usize), theme: Theme) -> Attachment {
    let media = AttachmentMedia::new().child(glyph(Kind::Paste.icon(), crate::controls::ICON, theme.text_dim));
    attachment_card(name.to_string(), tip, media, about(size, lines), None, None, id, theme)
}

/// What a folded paste is, once it is a file: where it is and what is known of it.
pub(super) struct Kept {
    pub path: PathBuf,
    pub size: u64,
    pub lines: Option<usize>,
}

/// The text as the private file that goes along with the message: written whole or not at all (`keep_file`), and the same text again is the
/// same file. What the chip says of it (its first lines, its weight) is remembered with the path, so that drawing it reads nothing.
pub(super) fn keep(words: String, dir: &Path) -> std::io::Result<Kept> {
    let first_lines = tip(&words);
    let bytes = words.into_bytes();
    let path = keep_context_file(&bytes, Kind::Paste.word(), Kind::Paste.extension(), dir)?;
    let (size, lines) = (bytes.len() as u64, lines_in(&bytes));
    if let Some(name) = path.to_str() {
        note_preview(name, first_lines);
        note_weight(name, size, lines);
    }
    Ok(Kept { path, size, lines })
}

std::thread_local! {
    /// Whether the next paste is to be taken as it is, whatever its length: ⇧⌘V says so and then asks for the paste that the keyboard has
    /// (`ChatView::paste_as_text`), which takes it back first (`taken_as_text`). A window is one thread, so one flag for each app.
    static AS_TEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the paste that is being handled was asked for with ⇧⌘V (it is text, never a chip). Read once: it never waits for a later paste.
pub(super) fn taken_as_text() -> bool {
    AS_TEXT.with(|flag| flag.replace(false))
}

impl ChatView {
    /// ⇧⌘V: the paste that is not a chip, which is the key that Cursor has for a paste of the words as they are. It says so and pastes as
    /// ⌘V does, and the words go into the field, or into the box that edits a message, whatever their number, except where they are too big for
    /// the field, which keeps them as a file the first time (`paste_big_as_file`). The paste is asked for as an
    /// action and runs after this one (the window hands an action over once the key is done), so the flag stands until it is there.
    pub(super) fn paste_as_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        AS_TEXT.with(|flag| flag.set(true));
        window.dispatch_action(Box::new(Paste), cx);
        // The next effect after that paste: where no field of the Thread took it (the keyboard was in an answer of the ask dock, which is
        // the kit's own field), the flag is cleared here, so that it never waits for the next ⌘V of the Thread's field.
        window.defer(cx, |_, _| AS_TEXT.with(|flag| flag.set(false)));
    }

    /// ⌘V with words on the clipboard that are long (`is_long`) while the field has the keyboard: they are not put in the field but kept as
    /// a file, under a chip over it, and the field stays as it was. Whether the key was the chip's; shorter words are the field's, and so
    /// are the words of a Thread that is on another computer, which cannot be given a file of this one.
    pub(super) fn paste_chip(&mut self, item: Option<&ClipboardItem>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.local || !self.focus.is_focused(window) {
            return false;
        }
        let Some(words) = item.and_then(ClipboardItem::text).filter(|words| is_long(words)) else { return false };
        self.chip_of_long_words(words, cx).is_none()
    }

    /// ⌘V (or ⇧⌘V, `as_text`) with words on the clipboard that carry hidden characters (`graphemes::without_tags`: the tag block draws nothing and can spell a sentence that no person sees and a
    /// model reads) while the field has the keyboard: the words go in without them, as they would have gone in were they all that there was (a chip where they are long, the field's own words
    /// where they are not), and ONE quiet line says how many characters went. Whether the key was this one's: words with none of them are the field's own, here and on another computer alike.
    pub(super) fn paste_cleaned(&mut self, item: Option<&ClipboardItem>, as_text: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.focus.is_focused(window) {
            return false;
        }
        let Some(words) = item.and_then(ClipboardItem::text) else { return false };
        let (clean, gone) = crate::graphemes::without_tags(&words);
        if gone == 0 {
            return false;
        }
        let clean = clean.into_owned();
        let chipped = {
            let kept = ClipboardItem::new_string(clean.clone());
            if as_text { self.paste_big_as_file(Some(&kept), window, cx) } else { self.paste_chip(Some(&kept), window, cx) }
        };
        if !chipped {
            self.composer.update(cx, |input, cx| input.insert(clean, window, cx));
        }
        self.quiet_once(&hidden_words(gone), cx);
        true
    }

    /// ⇧⌘V with words on the clipboard that are too big for the field (`too_big_for_the_field`) while the field has the keyboard: they are kept as a file under a chip, as ⌘V keeps long
    /// words, and a line says so with the key that forces the words, which is ⇧⌘V again. That second press finds the words kept already (`chip_of`): the chip goes and the words go into
    /// the field as the key asked, which is slow and is the person's to choose. Whether the key was the chip's; a Thread on another computer cannot be given a file of this one, so its
    /// words are the field's, whatever their number.
    pub(super) fn paste_big_as_file(&mut self, item: Option<&ClipboardItem>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.local || !self.focus.is_focused(window) {
            return false;
        }
        let Some(words) = item.and_then(ClipboardItem::text).filter(|words| too_big_for_the_field(words)) else { return false };
        if let Some(at) = self.chip_of(&words) {
            self.detach(at, cx);
            return false;
        }
        let before = self.files.len();
        self.chip_of_long_words(words, cx);
        // Where no chip came (the words are larger than any file that goes along, or could not be kept) the line that says why is there already, and this one would be untrue.
        if self.files.len() > before {
            let said = big_words();
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
        }
        true
    }

    /// Which chip of the field stands for exactly these words, if one does: a pasted text of the same size and the same bytes.
    fn chip_of(&self, words: &str) -> Option<usize> {
        let dir = context_dir();
        self.files.iter().position(|file| {
            file.size == words.len() as u64
                && context::kind_of_file(&file.path, &dir) == Some(Kind::Paste)
                && std::fs::read(&file.path).is_ok_and(|kept| kept == words.as_bytes())
        })
    }

    /// Words that reach the field some other way than by its paste key (the page of a new tab starts the Thread with what was pasted on it): where they are long they are the paste that
    /// they were, ONE chip over the field, and nothing comes back. Where they are not long, or the Thread is on another computer (which cannot be given a file of this one), they are the
    /// field's and come back for it to take.
    pub(super) fn chip_of_long_words(&mut self, words: String, cx: &mut Context<Self>) -> Option<String> {
        if !self.local || !is_long(&words) {
            return Some(words);
        }
        let held: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        if let Some(kept) = self.fold(words, &held, cx)
            && let Some(path) = kept.path.to_str().map(str::to_string)
        {
            self.files.push(Attached { path, size: kept.size, lines: kept.lines, pill: None });
            self.pasted = Pasted::of(&self.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>());
            // A paste is a step of its own: what Undo took away before it is not what Redo brings back.
            self.taken_paste = None;
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        cx.notify();
        None
    }

    /// Undo with a long paste the last thing done to the draft (`Pasted`): its chip is taken away, and not put back by the next Undo, which is the field's own. The text stays kept as a file
    /// (a paste of it again is the same file), and Redo brings the chip back (`put_pasted_chip_back`). Whether the key was this one's.
    pub(super) fn take_pasted_chip(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pasted) = self.pasted.take() else { return false };
        let paths: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let Some(at) = pasted.place(&paths) else { return false };
        let chip = self.files.remove(at);
        self.taken_paste = Some((pasted, chip));
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// Redo straight after the Undo that took the chip of a long paste away: the chip stands after the others again, and is the last step once more, so that the next Undo takes it away again. The
    /// field keeps no history of chips, so this is the whole of it, as Cursor puts back an attachment that Undo took off when its editor has nothing of its own to redo. It is the field's own Redo
    /// once anything else was done to the draft since (a letter typed, a chip put on or taken off, the message sent), and where the file is not there any more. Whether the key was this one's.
    pub(super) fn put_pasted_chip_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((pasted, chip)) = self.taken_paste.take() else { return false };
        let paths: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        if !pasted.can_come_back_after(&paths) || !Path::new(&chip.path).is_file() {
            return false;
        }
        self.files.push(chip);
        self.pasted = Some(pasted);
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// ⌘V in the box that edits an earlier message: a chip where the box holds chips of files already (`msg-edit-file-N-M`), and text where
    /// it does not (the box is words, and a paste into it was always words). Whether the key was the chip's.
    pub(super) fn paste_chip_in_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return false;
        }
        let Some((ix, field, held)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.clone(), edit.files.clone())) else { return false };
        if held.is_empty() || !gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window) {
            return false;
        }
        let item = cx.read_from_clipboard();
        let Some(words) = item.as_ref().and_then(ClipboardItem::text).filter(|words| is_long(words)) else { return false };
        if let Some(kept) = self.fold(words, &held, cx)
            && let Some(path) = kept.path.to_str().map(str::to_string)
            && let Some(edit) = self.editing.as_mut().filter(|edit| edit.ix == ix)
        {
            edit.files.push(path);
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            self.remeasure_message(ix, cx);
        }
        cx.notify();
        true
    }

    /// What a long paste is kept as: the file, or none where nothing is to be added: the text is larger than any message takes, it could not
    /// be kept, the message has all the files it takes (a line says which, as it does for an attached file and for a mention), or the same
    /// words are among `held` already (the same words are the one file, as the same picture is).
    fn fold(&mut self, words: String, held: &[String], cx: &mut Context<Self>) -> Option<Kept> {
        let lead = Kind::Paste.lead();
        if let Some(said) = refusal_words(&lead, words.len() as u64, false, "") {
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return None;
        }
        let kept = match keep(words, &context_dir()) {
            Ok(kept) => kept,
            Err(why) => {
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead}: it could not be kept for the message: {}", crate::io_words::why(&why), lead = lead), cx));
                return None;
            }
        };
        if kept.path.to_str().is_some_and(|path| held.iter().any(|held| held == path)) {
            return None;
        }
        // The elements that were picked on a page are not files of the project: they have a most of their own (`annotation_chip`).
        if held.iter().filter(|path| !crate::browser::annotate::is_file(path, &context_dir())).count() >= MOST_FILES {
            self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead}: a message can carry up to {most} files", lead = lead, most = MOST_FILES), cx));
            return None;
        }
        Some(kept)
    }

    /// The words of the field when there are as many as `FIELD_FOLD_BYTES`: they are kept as a file under ONE chip, as a long paste is, and the field is emptied, before the frame lays them out.
    /// It is asked at the start of every frame of the Thread, so it asks the field for the number of its bytes, which it keeps, and copies nothing below that size. It leaves the words in
    /// the field where the person asked for them as they are (`field_as_text`), where the Thread is on another computer (which cannot be given a file of this one), where a message is
    /// being changed (`edit_session`: its words are that message's), and where they could not be kept (`fold_refused`: a line says why, once).
    pub(super) fn fold_big_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let size = self.composer.read(cx).text().len();
        if size < FIELD_FOLD_BYTES {
            self.field_as_text = false;
            self.fold_refused = false;
            return;
        }
        if self.field_as_text || self.fold_refused || !self.local || self.edit_session.is_some() {
            return;
        }
        let words = self.composer.read(cx).value().to_string();
        let held: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let Some(kept) = self.fold(words, &held, cx) else {
            self.fold_refused = true;
            return;
        };
        let Some(path) = kept.path.to_str().map(str::to_string) else {
            self.fold_refused = true;
            return;
        };
        self.files.push(Attached { path, size: kept.size, lines: kept.lines, pill: None });
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        // The words that were in the field are freed now, and the window asks the allocator for their pages a little after (`field_freed`).
        super::field_freed::emptied(size);
        self.empty = true;
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// The words of a kept paste, as they were pasted. None, with a line, where the file cannot be read any more.
    fn read_paste(&mut self, path: &str, cx: &mut Context<Self>) -> Option<String> {
        match std::fs::read_to_string(path) {
            Ok(words) => Some(words),
            Err(why) => {
                let lead = Kind::Paste.lead();
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead} is not there to show: {}", crate::io_words::why_at(std::path::Path::new(path), &why), lead = lead), cx));
                None
            }
        }
    }

    /// A press on the chip in the field: the words come back into the field at the caret, byte for byte (the last newline too), the caret is
    /// after them, and the chip goes. Where the file is gone a line says so and the chip stays for the x to take away.
    pub(super) fn show_paste(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.files.get(at).map(|file| file.path.clone()) else { return };
        let Some(words) = self.read_paste(&path, cx) else { return };
        // The person asked to see the words: a field of this size is not folded again for as long as it holds them (`fold_big_field`).
        self.field_as_text = true;
        self.composer.update(cx, |input, cx| {
            input.insert(words, window, cx);
            input.focus(window, cx);
        });
        self.detach(at, cx);
    }

    /// The same press on a chip of the box that edits an earlier message: the words go into that box.
    pub(super) fn edit_show_paste(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((field, path)) = self.editing.as_ref().and_then(|edit| edit.files.get(at).map(|path| (edit.field.clone(), path.clone()))) else { return };
        let Some(words) = self.read_paste(&path, cx) else { return };
        field.update(cx, |input, cx| {
            input.insert(words, window, cx);
            input.focus(window, cx);
        });
        self.edit_drop(at, cx);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod big_tests;
#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod whole_tests;
