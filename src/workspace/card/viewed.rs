//! "I have read this one": the files of the Changes list that a person marked as viewed, which stay viewed until the file's change is
//! another one. A person who reviews what an agent did in thirty files says which they have read, and does not read one again until
//! the agent has written in it.
//!
//! What a tick holds is the project's folder, the file's path and a fingerprint of the file's change (`print_of`: what git said of it,
//! as hunks, made one number). The file is viewed while its change has that fingerprint, so the same words say all that is wanted of
//! them: an edit of the file, a rebase that changes its change, and a commit that moves what it is compared with are another change
//! and the tick is not there to be seen, and a change in ANOTHER file is none of this one's. A file whose change comes back to what it
//! was is viewed again. `Viewed` and the prints know nothing of what the window is showing: the Changes list asks them a path and the
//! print of what is listed (`Viewed::is_viewed`); the window's own parts, which read the prints and draw the ticks, come further down.
//!
//! The ticks are kept in the layout (`State::viewed`, written with the rest of it by the one writer of that file), the oldest first, at
//! most `MOST_TICKS` and at most `MOST_PER_FILE` for a file. They are held in one place for the thread of the window (`STORE`) and not
//! in the `Card` that the panels beside the panes hang from: a project's ticks are no part of what one panel shows, the folder says
//! whose they are, and two windows of one run (and one person) say the same thing about one file.

use crate::config::{viewed_name_fits, viewed_weight, ViewedTick, VIEWED_MOST, VIEWED_MOST_BYTES};
use super::*;
use crate::workspace::ship::{self, Group, Row};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use crate::design::{Form, Shaped};

/// The most ticks that are kept, of all folders together; past it the oldest go first. A tick is about a hundred bytes of the layout.
/// The layout's own reader holds to the same number (`config::viewed_ticks`), so what a window keeps is what the file had.
pub(in crate::workspace) const MOST_TICKS: usize = VIEWED_MOST;

/// The most ticks of one file: its change as it stands in each part of the list that it can be read in (what is staged, what is not
/// yet, what differs from the base) and one that is out of date. Past it the oldest of that file go first, so a file that is read
/// again after every edit of an agent does not fill the record with what it was.
pub(in crate::workspace) const MOST_PER_FILE: usize = 4;

/// The most bytes of the layout that the ticks of all folders take together (`config::VIEWED_MOST_BYTES` says why it is a limit of
/// its own and not only the count).
pub(in crate::workspace) const MOST_BYTES: usize = VIEWED_MOST_BYTES;

/// What a tick takes of the layout.
fn weight(tick: &Tick) -> usize {
    viewed_weight(&tick.folder, &tick.path)
}

/// A file's change as one number (`print_of`).
pub(in crate::workspace) type Print = u64;

/// The first eight bytes of the SHA-256 of `bytes`, as a number. A hash that does not change between runs and builds is wanted (a
/// tick is kept in a file for weeks), which `DefaultHasher` does not promise, and one that nothing but a change of the bytes moves,
/// which a sum of the characters is not.
fn digest(bytes: &[u8]) -> Print {
    u64::from_str_radix(&crate::sha256::hex(bytes)[..16], 16).unwrap_or(0)
}

/// What git said of one file's change, as a number: the same change gives the same number in every run, and any other change gives
/// another (that is, what a person who has read the hunks has read). The heads of the hunks are in it with the lines, so a change that
/// moves where the hunks are (an edit above them) is another change; what git writes before the first hunk (the modes, the
/// blob names) is not, for `diff::parse` does not keep it.
pub(in crate::workspace) fn print_of(diff: &crate::diff::Diff) -> Print {
    use crate::diff::Side;
    let mut bytes = Vec::with_capacity(diff.hunks.iter().map(|hunk| hunk.head.len() + hunk.lines.iter().map(|line| line.text.len() + 2).sum::<usize>()).sum::<usize>() + 16);
    if diff.binary {
        bytes.extend_from_slice(b"binary\n");
    }
    for hunk in &diff.hunks {
        bytes.push(b'@');
        bytes.extend_from_slice(hunk.head.as_bytes());
        bytes.push(b'\n');
        for line in &hunk.lines {
            bytes.push(match line.side {
                Side::Context => b' ',
                Side::Added => b'+',
                Side::Removed => b'-',
                Side::Note => b'\\',
            });
            bytes.extend_from_slice(line.text.as_bytes());
            bytes.push(b'\n');
        }
    }
    digest(&bytes)
}

/// The print of a change that git could not show as text (not text, empty, or not read): the words that were said of it. Such a change
/// is the same change until the words differ, which is all that is known of it.
pub(in crate::workspace) fn print_of_words(words: &str) -> Print {
    digest(format!("said\n{words}").as_bytes())
}

/// A print as it is written in the layout: sixteen hex digits.
pub(in crate::workspace) fn print_text(print: Print) -> String {
    format!("{print:016x}")
}

/// A print as the layout wrote it; none for anything that is not sixteen hex digits.
fn print_read(text: &str) -> Option<Print> {
    (text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| u64::from_str_radix(text, 16).ok()).flatten()
}

/// One tick: a file of a folder, and the change of it that was viewed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tick {
    folder: String,
    path: String,
    print: Print,
}

/// Whether a folder or a path can be a tick's (`config::viewed_name_fits`).
fn fits(text: &str) -> bool {
    viewed_name_fits(text)
}

/// The ticks, as a list that is whole: each of the same folder, path and print once (the newest of those that were said twice stays),
/// no file with more than `MOST_PER_FILE`, no more than `MOST_TICKS` of all and no more than `MOST_BYTES` of the layout; what goes is
/// the oldest first. Every change of what is kept goes through it, and it is made in one pass over the list, so that a layout of a
/// hundred thousand lines costs what a hundred thousand lines cost.
fn settled(ticks: Vec<Tick>) -> Vec<Tick> {
    let mut keep = vec![false; ticks.len()];
    {
        let mut seen: HashSet<(&str, &str, Print)> = HashSet::new();
        let mut of_file: HashMap<(&str, &str), usize> = HashMap::new();
        let (mut kept, mut bytes) = (0, 0);
        for (at, tick) in ticks.iter().enumerate().rev() {
            if !seen.insert((tick.folder.as_str(), tick.path.as_str(), tick.print)) {
                continue;
            }
            let count = of_file.entry((tick.folder.as_str(), tick.path.as_str())).or_insert(0);
            if *count == MOST_PER_FILE {
                continue;
            }
            // The newest that fit are kept; the first that does not fit ends it, for what is older than it goes with it.
            if kept == MOST_TICKS || bytes + weight(tick) > MOST_BYTES {
                break;
            }
            *count += 1;
            keep[at] = true;
            kept += 1;
            bytes += weight(tick);
        }
    }
    ticks.into_iter().zip(keep).filter_map(|(tick, keep)| keep.then_some(tick)).collect()
}

/// What a person has marked as viewed, in every folder: see the top of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Viewed {
    /// Every tick, the oldest first: the order they go in when there are too many and the order they are kept in.
    ticks: Vec<Tick>,
    /// The prints that a file of a folder has ticks of, for the row that asks (a row asks on every frame).
    index: HashMap<String, HashMap<String, Vec<Print>>>,
}

impl Viewed {
    /// What the layout that was kept had: cleaned, as a hand may have written it and a newer build may have written more in it.
    /// What is not a tick is left out; the rest is as `settled` says.
    pub(in crate::workspace) fn from_saved(saved: &[ViewedTick]) -> Viewed {
        let ticks = saved
            .iter()
            .filter(|tick| fits(&tick.folder) && fits(&tick.path))
            .filter_map(|tick| Some(Tick { folder: tick.folder.clone(), path: tick.path.clone(), print: print_read(&tick.print)? }))
            .collect();
        Viewed::of(settled(ticks))
    }

    /// What the layout keeps: the ticks, the oldest first.
    pub(in crate::workspace) fn saved(&self) -> Vec<ViewedTick> {
        self.ticks
            .iter()
            .map(|tick| ViewedTick { folder: tick.folder.clone(), path: tick.path.clone(), print: print_text(tick.print) })
            .collect()
    }

    fn of(ticks: Vec<Tick>) -> Viewed {
        let mut index: HashMap<String, HashMap<String, Vec<Print>>> = HashMap::new();
        for tick in &ticks {
            index.entry(tick.folder.clone()).or_default().entry(tick.path.clone()).or_default().push(tick.print);
        }
        Viewed { ticks, index }
    }

    /// How many ticks there are, of all folders.
    pub(in crate::workspace) fn len(&self) -> usize {
        self.ticks.len()
    }

    /// Whether the file of this folder is viewed as its change stands now (`print`).
    pub(in crate::workspace) fn is_viewed(&self, folder: &str, path: &str, print: Print) -> bool {
        self.index.get(folder).and_then(|files| files.get(path)).is_some_and(|prints| prints.contains(&print))
    }

    /// Whether anything in the folder is viewed.
    pub(in crate::workspace) fn has_folder(&self, folder: &str) -> bool {
        self.index.contains_key(folder)
    }

    /// Whether the file has been ticked at all, whatever its change was: a file that is not viewed now and has been is a file that
    /// changed since, which is told once to the person (`Changed since you viewed it`).
    pub(in crate::workspace) fn has_file(&self, folder: &str, path: &str) -> bool {
        self.index.get(folder).is_some_and(|files| files.contains_key(path))
    }

    /// The file's change that was read is viewed. The newest of the ticks of the file. A folder or a path that cannot be kept (empty,
    /// or longer than `config::VIEWED_MOST_NAME` bytes) is no tick, and that is said by the answer.
    pub(in crate::workspace) fn mark(&mut self, folder: &str, path: &str, print: Print) -> bool {
        self.mark_all(folder, [(path, print)]) == 1
    }

    /// Every file given is viewed as its change is (the path and the print of each): "Mark all viewed". How many of them are viewed
    /// when it is done, which is fewer than were given where the record has not room for them (the first of them go) or where a path
    /// cannot be kept.
    pub(in crate::workspace) fn mark_all<'a>(&mut self, folder: &str, files: impl IntoIterator<Item = (&'a str, Print)>) -> usize {
        if !fits(folder) {
            return 0;
        }
        let mut ticks = std::mem::take(&mut self.ticks);
        let given: Vec<(&str, Print)> = files.into_iter().filter(|(path, _)| fits(path)).collect();
        ticks.extend(given.iter().map(|(path, print)| Tick { folder: folder.to_string(), path: path.to_string(), print: *print }));
        *self = Viewed::of(settled(ticks));
        given.iter().filter(|(path, print)| self.is_viewed(folder, path, *print)).count()
    }

    /// The file is not viewed any more, whatever change it was viewed at (what a press on the tick of a viewed file does, and what is done
    /// once a file that changed since has been looked at): every tick of it goes. Whether there was one.
    pub(in crate::workspace) fn forget_file(&mut self, folder: &str, path: &str) -> bool {
        if !self.has_file(folder, path) {
            return false;
        }
        self.ticks.retain(|tick| !(tick.folder == folder && tick.path == path));
        *self = Viewed::of(std::mem::take(&mut self.ticks));
        true
    }

    /// "Clear viewed": every tick of the folder goes. How many there were.
    pub(in crate::workspace) fn clear(&mut self, folder: &str) -> usize {
        let before = self.ticks.len();
        self.ticks.retain(|tick| tick.folder != folder);
        let gone = before - self.ticks.len();
        if gone > 0 {
            *self = Viewed::of(std::mem::take(&mut self.ticks));
        }
        gone
    }
}

/// The walk of "the next file that is not viewed": the place, in the order the `total` files are listed, of the first after `from` that
/// `wanted` says yes to, going on from the end to the start of the list and coming round to `from` itself last (the one file that is left is
/// where it stands). None where none is wanted and where nothing is listed. `from` is the file that is open, none when there is none: the
/// walk then begins at the first. What is wanted is asked of the caller and not of a print, for the window knows of a file that was ticked a
/// moment ago, or has not been read since the layout was kept, what the model does not (`Watch::face`).
pub(in crate::workspace) fn next_where(total: usize, from: Option<usize>, wanted: impl Fn(usize) -> bool) -> Option<usize> {
    // A place past the end (the list shrank while the keyboard was in it) is the end: the walk goes on from the start.
    let start = match from {
        Some(at) if at < total => at + 1,
        _ => 0,
    };
    (0..total).map(|step| (start + step) % total).find(|&at| wanted(at))
}

/// The walk of "the previous file": the place, in the order the `total` files are listed, of the one before `from`, coming round from the start to the end of the
/// list. `from` is the file that is open, none when there is none: the walk then begins at the last. None where nothing is listed. A file is not passed by for being
/// viewed: it is the way back to one that was looked at, and the tick is no reason to skip it.
pub(in crate::workspace) fn before(total: usize, from: Option<usize>) -> Option<usize> {
    match from {
        Some(at) if at < total => Some((at + total - 1) % total),
        // A place past the end (the list shrank while the file was open) is the end: the walk goes on from the last.
        _ if total > 0 => Some(total - 1),
        _ => None,
    }
}

thread_local! {
    /// What is marked as viewed in the window of this thread: see the top of the file. A test is a thread of its own, so it has a store of
    /// its own and starts with none.
    static STORE: RefCell<Viewed> = RefCell::new(Viewed::default());
}

/// Gives what the layout kept to the window that is made (`panes::Workspace::new`). What was marked in this run already (a window
/// that was made before this one) is newer than the layout and stays so.
pub(in crate::workspace) fn seed(saved: &[ViewedTick]) {
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let mut ticks = Viewed::from_saved(saved).ticks;
        ticks.extend(std::mem::take(&mut store.ticks));
        *store = Viewed::of(settled(ticks));
    });
}

/// What the layout is to keep (`Workspace::state`).
pub(in crate::workspace) fn saved() -> Vec<ViewedTick> {
    STORE.with(|store| store.borrow().saved())
}

/// Reads or changes what is marked, in the window's thread. Never held across a call that asks for it again.
pub(in crate::workspace) fn with<R>(f: impl FnOnce(&mut Viewed) -> R) -> R {
    STORE.with(|store| f(&mut store.borrow_mut()))
}

// ---- the window's parts ------------------------------------------------------------------------------------------------------------------

/// How much of its ink a viewed row keeps: its name is in the dim ink, and its letter and counts are drawn at this share, so that the row is quiet and
/// not gone.
pub(in crate::workspace) const QUIET: f32 = 0.6;

/// What the box of a row takes of it, with the gap that follows it. The room is kept when the box is not drawn, so that the names do not move when it
/// comes (as the room of the box that stages is).
pub(in crate::workspace) const SLOT: f32 = 16.0 + design::SM;

/// What a row says of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Face {
    /// Not viewed, and no tick of it is lying about.
    Plain,
    /// Viewed: the change that is listed is the one that was read.
    Viewed,
    /// It was viewed, and the change that is listed is another: the tick went by itself, and the row says so until the file is looked at.
    Changed,
}

impl Face {
    /// Whether the row is drawn quiet.
    pub(in crate::workspace) fn quiet(self) -> bool {
        self == Face::Viewed
    }
}

/// One part of one file of a folder, as the list shows it: the folder, the path, and which part of the file (`scope_code`).
type Key = (String, String, u8);

/// Which part of a file a row is, as a number that can be a key: none for a file that is new or in conflict, which has no part that is staged alone.
fn scope_code(scope: Option<gitops::Scope>) -> u8 {
    match scope {
        None => 0,
        Some(gitops::Scope::Unstaged) => 1,
        Some(gitops::Scope::Staged) => 2,
        Some(gitops::Scope::BranchBase) => 3,
        Some(gitops::Scope::Head) => 4,
    }
}

/// Which part of a file a row of the list shows, as the click on it asks for it.
fn row_scope(review_scope: ReviewScope, row: &Row) -> Option<gitops::Scope> {
    if review_scope == ReviewScope::BranchVsBase && row.group != Group::Untracked {
        Some(gitops::Scope::BranchBase)
    } else {
        ship::scope_of(row.group)
    }
}

/// What was read of the change of one part of a file: the print (none where the reading did not say), and the count of the list it was read after.
struct Read {
    token: u64,
    print: Option<Print>,
}

/// What the window has read and is reading of the files that have a tick, and what is on its way to being one.
#[derive(Default)]
struct Watch {
    /// What was read of the change of each part of a file that has a tick.
    prints: HashMap<Key, Read>,
    /// The parts that are being read now, and the tasks that read them, by the number of the batch.
    flying: HashSet<Key>,
    tasks: HashMap<u64, Task<()>>,
    next_batch: u64,
    /// The files that were ticked a moment ago and whose change is not read yet: drawn as viewed at once, and ticked when the reading is in.
    pending: HashSet<Key>,
    /// The changes of viewed files that a press on `Show` opened, by the print they were opened at: they are folded again when the file is viewed again.
    shown: HashSet<(String, String, Print)>,
    /// How many rows were viewed and how many were listed when the list was last drawn, and which of them are viewed or changed.
    tally: (usize, usize),
    faces: Vec<(String, Face)>,
}

thread_local! {
    /// What the window of this thread has read: see `Watch`. A test is a thread of its own and starts with none.
    static WATCH: RefCell<Watch> = RefCell::new(Watch::default());
}

fn watching<R>(f: impl FnOnce(&mut Watch) -> R) -> R {
    WATCH.with(|watch| f(&mut watch.borrow_mut()))
}

impl Watch {
    /// What a row says of the part of a file that it shows (see `Face`).
    fn face(&self, viewed: &Viewed, folder: &str, path: &str, scope: u8) -> Face {
        if !self.pending.is_empty() && self.pending.contains(&(folder.to_string(), path.to_string(), scope)) {
            return Face::Viewed;
        }
        if !viewed.has_file(folder, path) {
            return Face::Plain;
        }
        let read_print = |scope: u8| self.prints.get(&(folder.to_string(), path.to_string(), scope)).and_then(|read| read.print);
        match read_print(scope) {
            Some(print) if viewed.is_viewed(folder, path, print) => Face::Viewed,
            Some(_) => {
                // Another part of the same file that is viewed says that this part was never read: it is not a change since.
                let other_is_viewed = (0..4).filter(|&other| other != scope).filter_map(read_print).any(|print| viewed.is_viewed(folder, path, print));
                if other_is_viewed { Face::Plain } else { Face::Changed }
            }
            // Not read since the list was read, or not readable: what the layout kept is believed.
            None => Face::Viewed,
        }
    }
}

/// What a row says of the part of a file that it shows.
fn face_of(folder: &str, path: &str, scope: u8) -> Face {
    watching(|watch| with(|viewed| watch.face(viewed, folder, path, scope)))
}

/// The words that say how many of the files that are listed are viewed, the thousands told apart as the line over the list tells its own.
pub(in crate::workspace) fn count_words(viewed: usize, of: usize) -> String {
    tr_f!("{viewed} of {total} viewed", viewed = diff::thousands(viewed), total = diff::thousands(of))
}

/// How the row of a file that changed after it was viewed says so where its folders would be, longest first: the whole sentence, the same in fewer words,
/// and the one word. The box at the left of the row says the whole sentence in its tip at every width (`viewed_tick`), so the row has only to keep the
/// meaning where it has no room for more: the sentence used to need a panel of about 410 points and left the folders in its place under that, which said
/// nothing of the change at 300.
pub(in crate::workspace) const CHANGED_WORDS: [&str; 3] = [tr_const!("Changed since you viewed it"), tr_const!("Changed since viewed"), tr_const!("Changed")];

/// How wide a letter of those words is at 11 points, as the window sets them (the one word is 46 points, the sentence 178).
const WORD_LETTER: f32 = 6.7;

/// How wide a letter of a file's name is at 13 points: the widest that the names of files come to (`mod_3.rs` is 62 points), so that the room is never
/// reckoned larger than it is; a name of narrower letters leaves the words a little more room than they are given.
const NAME_LETTER: f32 = 7.8;

/// What a row of the Changes list takes of the panel's width besides its name, the badge of its notes and its counts: the two boxes, the letter, the
/// slot at the end, the gaps between them and the edges. It is 112 points as `viewed_narrow_tests` measures it (the place of the name and the words
/// is 156 points narrower than the panel, 44 of them the counts), and 4 more are kept so that a count with more digits does not cut the words.
const ROW_CHROME: f32 = 116.0;

/// How many points the words of a row that changed since it was viewed have, in a panel `width` points wide, for a file whose name is `name_letters`
/// letters long, with counts and with a badge of notes or without them.
pub(in crate::workspace) fn words_room(width: f32, name_letters: usize, counts: bool, notes: bool) -> f32 {
    width - ROW_CHROME - name_letters as f32 * NAME_LETTER - design::XS - if notes { 24.0 } else { 0.0 } - if counts { 44.0 } else { 0.0 }
}

/// The longest of `CHANGED_WORDS` that is no wider than `room` points, none when there is no room for even the one word.
pub(in crate::workspace) fn changed_words(room: f32) -> Option<&'static str> {
    CHANGED_WORDS.into_iter().map(|words| tr!(words)).find(|words| words.chars().count() as f32 * WORD_LETTER <= room)
}

/// The name that a script knows the room of a row by, where the row is one of a file that changed since it was viewed.
pub(in crate::workspace) fn room_name(ix: usize) -> String {
    format!("changes-viewed-room-{ix}")
}

/// The name that a script knows the words of a row by, where the row of a file that changed since it was viewed says so (the words are slugged into it).
pub(in crate::workspace) fn said_name(ix: usize, words: &str) -> String {
    format!("changes-viewed-said-{ix}-{}", probe::slug(words, || "words".to_string()))
}

/// The words that stand where a viewed file's change was: how many lines it changed, and the press that shows it.
pub(in crate::workspace) fn fold_words(lines: usize) -> String {
    tr_n!(lines, "Viewed: {count} line changed.", "Viewed: {count} lines changed.", count = diff::thousands(lines))
}

/// The box of a row is shown on every row while any file of the list is viewed, so that what is viewed and what is not can be told apart.
pub(in crate::workspace) fn viewing() -> bool {
    watching(|watch| watch.tally.0 > 0)
}

/// About how many points a letter of the line over the list takes (its words are 12 points, its counts 11), and what the buttons at its end,
/// the gaps and its padding take besides: what `head_of` measures the room of the line by.
const HEAD_LETTER: f32 = 5.8;
const HEAD_FIXED: f32 = 88.0;

/// What the line over the list says first.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Head {
    /// The first words of the line: the count of files, or the count of viewed files in its place.
    pub(in crate::workspace) words: String,
    /// Whether those words may be cut where the panel is narrow (a list that was cut says so in its words, which are the longest the line has).
    pub(in crate::workspace) cut: bool,
    /// The count of viewed files at the end of the line, beside the count of files: only where the line has the room for both.
    pub(in crate::workspace) aside: Option<String>,
    /// Whether the count of viewed files is what the first words say (there is no room beside the count of files).
    pub(in crate::workspace) in_words: bool,
}

/// How the line over the list is made up. Nothing is viewed: the count of files, as it was. Once a file is: `n of m viewed` beside the count
/// of files and the counts of lines when the line has the room (`counts` is the letters of the counts, `width` the panel's), and in the place
/// of the count of files when it has not (the badge of the tab says that count too), so that the buttons at the end keep their place; and
/// where not even that fits, those words are cut. The line of a list that was cut keeps its own words and has no count.
pub(in crate::workspace) fn head_of(files: String, cut: bool, counts: usize, (viewed, of): (usize, usize), width: f32) -> Head {
    if viewed == 0 {
        return Head { words: files, cut, aside: None, in_words: false };
    }
    if cut {
        // The words of a list that was cut say how many files there are and how many are listed: they are not given up for the count.
        return Head { words: files, cut, aside: None, in_words: false };
    }
    let count = count_words(viewed, of);
    let letters = files.chars().count() + counts + count.chars().count();
    if letters as f32 * HEAD_LETTER + HEAD_FIXED <= width {
        return Head { words: files, cut, aside: Some(count), in_words: false };
    }
    Head { words: count, cut: true, aside: None, in_words: true }
}

/// The fill of a row's box: a done thing's while the file is viewed, a waiting thing's when it changed since (a tick is its own, and the box
/// says it at any width of the panel), the raised fill of an empty box otherwise.
fn box_fill(face: Face, theme: &Theme) -> gpui_kit::Hsla {
    match face {
        Face::Viewed => theme.done,
        Face::Changed => theme.waiting,
        Face::Plain => design::pressed(theme, Tone::Raised),
    }
}

/// Whether a row is a file of the review. A new folder that git does not know yet (its row ends with a slash) has no change to print, so
/// nothing of it can hold or go stale: it has no box, it is not counted, and the key and "Mark all viewed" pass it by.
fn takes_a_tick(path: &str) -> bool {
    !path.ends_with('/')
}

impl Workspace {
    /// The name that the ticks of the project that is shown are kept under: its folder, and the name of the computer when it is on another
    /// (one path on two computers is two projects).
    pub(in crate::workspace) fn viewed_folder(&self) -> Option<String> {
        let path = self.files.tree.as_ref()?.root().to_string_lossy().into_owned();
        Some(match self.machine.as_deref() {
            Some(machine) => format!("{machine}:{path}"),
            None => path,
        })
    }

    /// What a row says of its file (the one call that the row's builder makes).
    pub(in crate::workspace) fn viewed_face(&self, path: &str, scope: Option<gitops::Scope>) -> Face {
        match self.viewed_folder() {
            Some(folder) => face_of(&folder, path, scope_code(scope)),
            None => Face::Plain,
        }
    }

    /// How many of the rows are viewed, and how many there are: set each time the list is drawn, and what the line over the list says.
    pub(in crate::workspace) fn viewed_tally(&self, rows: &[Row], review_scope: ReviewScope) -> (usize, usize) {
        let rows: Vec<&Row> = rows.iter().filter(|row| takes_a_tick(&row.file.path)).collect();
        let Some(folder) = self.viewed_folder() else { return (0, rows.len()) };
        let faces: Vec<(String, Face)> = rows
            .iter()
            .map(|row| (row.file.path.clone(), face_of(&folder, &row.file.path, scope_code(row_scope(review_scope, row)))))
            .filter(|(_, face)| *face != Face::Plain)
            .collect();
        let viewed = faces.iter().filter(|(_, face)| *face == Face::Viewed).count();
        watching(|watch| {
            watch.tally = (viewed, rows.len());
            watch.faces = faces;
        });
        (viewed, rows.len())
    }

    /// What the line over the list says first (`head_of`), given the count of files it said and the letters of the counts of lines that follow.
    pub(in crate::workspace) fn viewed_head(&self, files: String, cut: bool, counts: usize, width: f32) -> Head {
        head_of(files, cut, counts, watching(|watch| watch.tally), width)
    }

    /// The count of viewed files as the line over the list draws it, named for a script.
    pub(in crate::workspace) fn viewed_count_element(&self, words: String) -> gpui_kit::AnyElement {
        probe::named(
            div().flex_none().text_size(px(12.0)).text_color(self.theme.text_dim).child(SharedString::from(words)),
            || "changes-viewed-count".to_string(),
        )
        .into_any_element()
    }

    /// What kind of change a row's file is, as the read of its change wants it said.
    pub(in crate::workspace) fn viewed_mark_of(&self, row: &Row) -> files::Mark {
        let known = self.files.card.changes_lookup.borrow().as_ref().and_then(|lookup| lookup.by_path.get(&row.file.path).map(|(change, _)| change.mark));
        known.unwrap_or(if row.group == Group::Untracked { files::Mark::Untracked } else { files::Mark::Modified })
    }

    /// Keeps the prints of the files that have a tick up to date: each is read, out of the way of the window, after the list has been counted
    /// again (what is read is the file as it stands then). Called with every frame of the list, and does something only when something is
    /// different: no file that has no tick is ever read.
    pub(in crate::workspace) fn viewed_follow(&self, rows: &[Row], review_scope: ReviewScope, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Some(folder) = self.viewed_folder() else { return };
        let token = self.counted_now().map_or(0, |counted| counted.id);
        let wanted: Vec<(Key, files::Mark, Option<gitops::Scope>)> = watching(|watch| {
            watch.prints.retain(|key, _| key.0 == folder);
            if watch.prints.len() > 4 * MOST_LISTED {
                watch.prints.clear();
            }
            with(|viewed| {
                rows.iter()
                    .filter(|row| viewed.has_file(&folder, &row.file.path))
                    .filter_map(|row| {
                        let scope = row_scope(review_scope, row);
                        let key = (folder.clone(), row.file.path.clone(), scope_code(scope));
                        let fresh = watch.prints.get(&key).is_some_and(|read| read.token == token);
                        (!fresh && !watch.flying.contains(&key) && !watch.pending.contains(&key)).then(|| (key, self.viewed_mark_of(row), scope))
                    })
                    .collect()
            })
        });
        if !wanted.is_empty() {
            self.viewed_read(wanted, token, cx);
        }
    }

    /// Reads the change of each of these parts of files, out of the way of the window, and tells `viewed_arrived` what they came to.
    fn viewed_read(&self, wanted: Vec<(Key, files::Mark, Option<gitops::Scope>)>, token: u64, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let root = tree.root().to_path_buf();
        let (far, place) = (self.far.clone(), self.ship_target().ok().map(|(place, _)| place));
        let picked = self.files.card.ship.picked_base(&root);
        let batch = watching(|watch| {
            watch.flying.extend(wanted.iter().map(|(key, ..)| key.clone()));
            watch.next_batch += 1;
            watch.next_batch
        });
        let task = cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    wanted
                        .into_iter()
                        .map(|(key, mark, scope)| {
                            let print = crate::workspace::peek::look_part(far.as_ref(), place.as_ref(), &root, &key.1, mark, scope, picked.as_deref()).print();
                            (key, print)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| this.viewed_arrived(batch, token, read, cx));
        });
        watching(|watch| watch.tasks.insert(batch, task));
    }

    /// What a batch of reads came to: the prints are kept, and each file that was ticked while it was being read is viewed, as its change was.
    fn viewed_arrived(&mut self, batch: u64, token: u64, read: Vec<(Key, Option<Print>)>, cx: &mut Context<Self>) {
        let folder = self.viewed_folder();
        let marked = watching(|watch| {
            watch.tasks.remove(&batch);
            let mut marked = false;
            for (key, print) in read {
                watch.flying.remove(&key);
                if watch.pending.remove(&key)
                    && let Some(print) = print
                {
                    marked |= with(|viewed| viewed.mark(&key.0, &key.1, print));
                    watch.shown.remove(&(key.0.clone(), key.1.clone(), print));
                }
                // What was read of another project than the one that is shown is of no use to its list.
                if folder.as_deref() == Some(key.0.as_str()) {
                    watch.prints.insert(key, Read { token, print });
                }
            }
            marked
        });
        if marked {
            self.touch(cx);
        }
        cx.notify();
    }

    /// The print of the change that is open, when it is the part of this file that a row shows: what the person has just read, which is what a
    /// press on the box of that row marks as viewed.
    fn viewed_open_print(&self, path: &str, scope: Option<gitops::Scope>) -> Option<Print> {
        self.files.card.peek.as_ref().filter(|peek| peek.path == path && peek.scope == scope).and_then(|peek| peek.print)
    }

    /// The press on the box of a row: a file that is viewed is put away from the ticks, one that is not is viewed as its change is (the change
    /// that is open, or the one that is read for it, and it is drawn as viewed meanwhile).
    pub(in crate::workspace) fn viewed_toggle(&mut self, path: &str, scope: Option<gitops::Scope>, mark: files::Mark, cx: &mut Context<Self>) {
        let Some(folder) = self.viewed_folder().filter(|_| takes_a_tick(path)) else { return };
        let key = (folder.clone(), path.to_string(), scope_code(scope));
        if face_of(&folder, path, key.2) == Face::Viewed {
            with(|viewed| viewed.forget_file(&folder, path));
            watching(|watch| {
                watch.pending.remove(&key);
                watch.shown.retain(|(of, at, _)| !(of == &folder && at == path));
            });
            self.touch(cx);
        } else if let Some(print) = self.viewed_open_print(path, scope) {
            with(|viewed| viewed.mark(&folder, path, print));
            watching(|watch| watch.shown.remove(&(folder, path.to_string(), print)));
            self.touch(cx);
        } else {
            let token = self.counted_now().map_or(0, |counted| counted.id);
            watching(|watch| watch.pending.insert(key.clone()));
            self.viewed_read(vec![(key, mark, scope)], token, cx);
        }
        cx.notify();
    }

    /// The rows of the list as the review takes them: in the order they are drawn, the part of a file that each shows.
    fn viewed_rows(&self) -> Vec<(Row, Option<gitops::Scope>)> {
        let review_scope = self.files.card.changes_scope;
        self.ship_visual_rows().into_iter().filter(|row| takes_a_tick(&row.file.path)).map(|row| (row.clone(), row_scope(review_scope, &row))).collect()
    }

    /// Whether a listed file is not viewed: what `⌥⌘V` and "Mark all viewed" are for.
    pub(in crate::workspace) fn viewed_can_mark(&self) -> bool {
        let Some(folder) = self.viewed_folder() else { return false };
        self.viewed_rows().iter().any(|(row, scope)| face_of(&folder, &row.file.path, scope_code(*scope)) != Face::Viewed)
    }

    /// Whether anything in the project is viewed: what "Clear viewed" is for.
    pub(in crate::workspace) fn viewed_can_clear(&self) -> bool {
        self.viewed_folder().is_some_and(|folder| with(|viewed| viewed.has_folder(&folder)))
    }

    /// `⌥⌘V` and "Next unviewed file": the first file after the one that is open (the first of the list when none is) that is not viewed is
    /// opened, going round at the end. A list in which every file is viewed has none to open, and nothing happens: the head already says
    /// `n of n viewed`, and a key that has nothing to open has nothing to say.
    pub(in crate::workspace) fn viewed_walk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.viewed_folder() else { return };
        let rows = self.viewed_rows();
        let from = self.viewed_open_place(&rows);
        let Some(at) = next_where(rows.len(), from, |at| {
            let (row, scope) = &rows[at];
            face_of(&folder, &row.file.path, scope_code(*scope)) != Face::Viewed
        }) else {
            return;
        };
        self.viewed_go_to(&rows, at, window, cx);
    }

    /// "Previous file": the file listed before the one that is open (the last of the list when none is) is opened, going round at the start, viewed or not. With no
    /// project shown, or nothing listed, nothing happens.
    pub(in crate::workspace) fn viewed_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.viewed_folder().is_none() {
            return;
        }
        let rows = self.viewed_rows();
        let Some(at) = before(rows.len(), self.viewed_open_place(&rows)) else { return };
        self.viewed_go_to(&rows, at, window, cx);
    }

    /// Whether files are listed to walk back through: what "Previous file" is for.
    pub(in crate::workspace) fn viewed_can_walk(&self) -> bool {
        self.viewed_folder().is_some() && !self.viewed_rows().is_empty()
    }

    /// Where the change that is open stands among `rows`: none when no change is open, or it is of a file that is not listed.
    fn viewed_open_place(&self, rows: &[(Row, Option<gitops::Scope>)]) -> Option<usize> {
        self.files.card.peek.as_ref().and_then(|peek| rows.iter().position(|(row, scope)| row.file.path == peek.path && *scope == peek.scope))
    }

    /// The change of the row at `at` is opened over the panes, in the panel of the Changes (which opens where it is shut), with the row picked in its list.
    fn viewed_go_to(&mut self, rows: &[(Row, Option<gitops::Scope>)], at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (row, scope) = &rows[at];
        let change = crate::disk::Change { path: row.file.path.clone(), mark: self.viewed_mark_of(row), from: row.file.from.clone() };
        if !(self.files.open && self.files.card.view == super::View::Changes) {
            self.card_open(super::View::Changes, window, cx);
        }
        self.files.card.change_pick = at;
        self.viewed_opened(&change.path, *scope, cx);
        self.card_peek(change, *scope, window, cx);
    }

    /// "Mark all viewed": every listed file that is not viewed is viewed as its change stands, which is read for each of them, away from the
    /// window, in one batch; they are drawn as viewed meanwhile.
    pub(in crate::workspace) fn viewed_mark_all(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.viewed_folder() else { return };
        let token = self.counted_now().map_or(0, |counted| counted.id);
        let mut wanted = Vec::new();
        for (row, scope) in self.viewed_rows() {
            let key = (folder.clone(), row.file.path.clone(), scope_code(scope));
            if face_of(&folder, &row.file.path, key.2) == Face::Viewed {
                continue;
            }
            watching(|watch| watch.pending.insert(key.clone()));
            wanted.push((key, self.viewed_mark_of(&row), scope));
        }
        if !wanted.is_empty() {
            self.viewed_read(wanted, token, cx);
        }
        cx.notify();
    }

    /// "Clear viewed": nothing in the project is viewed any more, and what was waiting to be is not either.
    pub(in crate::workspace) fn viewed_clear(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.viewed_folder() else { return };
        let gone = with(|viewed| viewed.clear(&folder));
        watching(|watch| {
            watch.pending.retain(|key| key.0 != folder);
            watch.shown.retain(|(of, ..)| of != &folder);
        });
        if gone > 0 {
            self.touch(cx);
        }
        cx.notify();
    }

    /// A file that changed since it was viewed is looked at: what it said of it is said, and the old ticks of it are put away.
    pub(in crate::workspace) fn viewed_opened(&mut self, path: &str, scope: Option<gitops::Scope>, cx: &mut Context<Self>) {
        let Some(folder) = self.viewed_folder() else { return };
        if face_of(&folder, path, scope_code(scope)) == Face::Changed {
            with(|viewed| viewed.forget_file(&folder, path));
            self.touch(cx);
            cx.notify();
        }
    }

    /// How many lines the open change has, when it is a viewed file's and it is to be folded to one line (`viewed_fold_line`); none when it is
    /// not viewed, or was shown again, or has a comment on one of its lines (a person who wrote on it is not done with it).
    pub(in crate::workspace) fn viewed_fold(&self, peek: &Peek, shown: &diff::Diff) -> Option<usize> {
        let commented = self
            .files
            .card
            .review
            .as_ref()
            .filter(|review| review.root == peek.root)
            .is_some_and(|review| review.comments.iter().any(|comment| comment.path == peek.path));
        if commented {
            return None;
        }
        let (print, folder) = (peek.print?, self.viewed_folder()?);
        let viewed = with(|viewed| viewed.is_viewed(&folder, &peek.path, print));
        let again = watching(|watch| watch.shown.contains(&(folder, peek.path.clone(), print)));
        (viewed && !again).then(|| {
            let (added, removed) = shown.counts();
            added + removed
        })
    }

    /// The one line that stands where the hunks of a viewed file are: how many lines they are, and the press that shows them.
    pub(in crate::workspace) fn viewed_fold_line(&self, lines: usize, path: &str, print: Print, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (folder, path) = (self.viewed_folder().unwrap_or_default(), path.to_string());
        probe::named(
            div()
                .id("changes-viewed-unfold")
                .w_full()
                .flex_none()
                .h(px(36.0))
                .px(px(design::MD))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .cursor_pointer()
                .text_size(px(12.5))
                .eased_hover_tone(&theme, Tone::Raised)
                .child(div().text_color(theme.text_dim).child(SharedString::from(fold_words(lines))))
                .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!("Show")))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    watching(|watch| watch.shown.insert((folder.clone(), path.clone(), print)));
                    cx.notify();
                })),
            || "changes-viewed-unfold".to_string(),
        )
        .into_any_element()
    }

    /// The box at the left of a row of the Changes list: empty while the file is not viewed (shown while the row is pointed at, and on every row
    /// once any is viewed), a tick in the fill of a done thing while it is, and in the fill of a waiting thing, with its words in the tip, when
    /// the file changed since: the row says it in the longest words that fit it (`changed_words`: one word from a panel of 300 points), and the box says all of it at any width.
    pub(in crate::workspace) fn viewed_tick(
        &self,
        ix: usize,
        face: Face,
        (path, scope, mark): (&str, Option<gitops::Scope>, files::Mark),
        group: SharedString,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        if !takes_a_tick(path) {
            // Its room stays, so that the names of the rows stand in a line.
            return div().w(px(16.0)).flex_none().into_any_element();
        }
        let on = face == Face::Viewed;
        let drawn = div()
            .size(px(16.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Chip)
            .bg(box_fill(face, &theme))
            .when(on, |tick| tick.child(glyph(assets::CHECK, controls::ICON_SMALL, gpui_kit::white())));
        let (path, mark) = (path.to_string(), mark);
        let tip = match face {
            Face::Plain => widgets::tip(tr!("Mark as viewed"), Some(tr!("It stays viewed until the file changes")), None, theme),
            Face::Viewed => widgets::tip(tr!("Viewed"), Some(tr!("Press to mark it as not viewed")), None, theme),
            Face::Changed => widgets::tip(tr!("Changed since you viewed it"), Some(tr!("Press to mark it as viewed again")), None, theme),
        };
        let boxed = controls::hit_box(("changes-viewed", ix), (16.0, 16.0))
            .cursor_pointer()
            .tooltip(tip)
            .child(drawn)
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.viewed_toggle(&path, scope, mark, cx);
            }));
        let boxed = probe::named(boxed, move || format!("changes-viewed-tick-{ix}"));
        if face == Face::Plain && !viewing() { calm::when_pointed(boxed, group).into_any_element() } else { boxed.into_any_element() }
    }

    /// What a script reads of it all: the count, and the files that are viewed or changed since.
    pub(in crate::workspace) fn viewed_describe(&self, out: &mut String) {
        let (tally, faces) = watching(|watch| (watch.tally, watch.faces.clone()));
        let ticks = with(|viewed| viewed.len());
        if ticks == 0 && faces.is_empty() {
            return;
        }
        let of = |wanted: Face| faces.iter().filter(|(_, face)| *face == wanted).map(|(path, _)| path.as_str()).collect::<Vec<_>>().join(", ");
        out.push_str(&format!("viewed: {}, ticks {ticks}: {}\n", count_words(tally.0, tally.1), of(Face::Viewed)));
        let changed = of(Face::Changed);
        if !changed.is_empty() {
            out.push_str(&format!("viewed changed since: {changed}\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::VIEWED_MOST_NAME as MOST_PATH;
    use crate::diff::{self, Hunk, Line, Side};

    fn line(side: Side, text: &str) -> Line {
        Line { side, text: text.to_string(), old: None, new: None }
    }

    fn change(head: &str, lines: &[(Side, &str)]) -> diff::Diff {
        diff::Diff { hunks: vec![Hunk { head: head.to_string(), lines: lines.iter().map(|(side, text)| line(*side, text)).collect() }], binary: false }
    }

    fn print(n: u64) -> Print {
        0x1000 + n
    }

    #[test]
    fn a_print_is_the_same_for_the_same_change_and_another_for_any_other() {
        let base = change("@@ -1,2 +1,2 @@", &[(Side::Context, "a"), (Side::Removed, "b"), (Side::Added, "c")]);
        assert_eq!(print_of(&base), print_of(&base.clone()));
        // One letter of one line, the side of a line, the head, and a line more are each another change.
        assert_ne!(print_of(&base), print_of(&change("@@ -1,2 +1,2 @@", &[(Side::Context, "a"), (Side::Removed, "b"), (Side::Added, "d")])));
        assert_ne!(print_of(&base), print_of(&change("@@ -1,2 +1,2 @@", &[(Side::Context, "a"), (Side::Added, "b"), (Side::Added, "c")])));
        assert_ne!(print_of(&base), print_of(&change("@@ -3,2 +3,2 @@", &[(Side::Context, "a"), (Side::Removed, "b"), (Side::Added, "c")])));
        assert_ne!(print_of(&base), print_of(&change("@@ -1,2 +1,2 @@", &[(Side::Context, "a"), (Side::Removed, "b"), (Side::Added, "c"), (Side::Context, "")])));
        // Where a line ends is no part of the line: two lines are not one line with a line break in it.
        assert_ne!(
            print_of(&change("@@", &[(Side::Added, "ab"), (Side::Added, "c")])),
            print_of(&change("@@", &[(Side::Added, "a"), (Side::Added, "bc")]))
        );
        assert_ne!(print_of(&diff::Diff::default()), print_of(&diff::Diff { binary: true, ..Default::default() }));
    }

    #[test]
    fn a_print_is_a_fixed_number_that_a_run_or_a_build_does_not_move() {
        // The tick of a file is kept for weeks: these numbers are written into layouts, and a change of them un-ticks every file of
        // every person, so they are pinned. (The SHA-256 of the bytes below, first eight bytes.)
        let one = change("@@ -1 +1 @@", &[(Side::Removed, "old"), (Side::Added, "new")]);
        assert_eq!(print_text(print_of(&one)), print_text(digest(b"@@@ -1 +1 @@\n-old\n+new\n")));
        assert_eq!(print_text(digest(b"")), "e3b0c44298fc1c14");
        assert_eq!(print_text(digest(b"abc")), "ba7816bf8f01cfea");
        assert_eq!(print_text(print_of_words("It is not text")), print_text(digest(b"said\nIt is not text")));
        assert_ne!(print_of_words("It is not text"), print_of_words("The file is empty."));
    }

    #[test]
    fn a_print_is_written_as_sixteen_digits_and_read_back_and_nothing_else_is_read() {
        assert_eq!(print_text(0xab), "00000000000000ab");
        assert_eq!(print_read("00000000000000ab"), Some(0xab));
        assert_eq!(print_read(&print_text(u64::MAX)), Some(u64::MAX));
        for bad in ["", "ab", "00000000000000a", "00000000000000abc", "zz000000000000ab", "+0000000000000ab", " 00000000000000a", "0x000000000000ab", "00000000000000a\u{e9}"] {
            assert_eq!(print_read(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_file_is_viewed_for_as_long_as_its_change_is_the_one_that_was_read() {
        let mut viewed = Viewed::default();
        assert!(!viewed.is_viewed("/p", "a.rs", print(1)));
        assert!(viewed.mark("/p", "a.rs", print(1)));
        assert!(viewed.is_viewed("/p", "a.rs", print(1)));
        // The file was written in again: its change is another, and the tick is not there. A change in another file, or another folder, is none of its.
        assert!(!viewed.is_viewed("/p", "a.rs", print(2)));
        assert!(!viewed.is_viewed("/p", "b.rs", print(1)));
        assert!(!viewed.is_viewed("/q", "a.rs", print(1)));
        // The file has been ticked, which is how a change since is told from a file that was never read.
        assert!(viewed.has_file("/p", "a.rs") && !viewed.has_file("/p", "b.rs") && !viewed.has_file("/q", "a.rs"));
        // It comes back to the change that was read: viewed again, with no new tick.
        assert!(viewed.is_viewed("/p", "a.rs", print(1)));
        // A new change that is read is viewed too, and the old one stays beside it (what is staged and what is not are two changes).
        assert!(viewed.mark("/p", "a.rs", print(2)));
        assert!(viewed.is_viewed("/p", "a.rs", print(1)) && viewed.is_viewed("/p", "a.rs", print(2)));
        assert_eq!(viewed.len(), 2);
    }

    #[test]
    fn marking_a_file_twice_keeps_one_tick_and_makes_it_the_newest() {
        let mut viewed = Viewed::default();
        viewed.mark("/p", "a.rs", print(1));
        viewed.mark("/p", "b.rs", print(1));
        viewed.mark("/p", "a.rs", print(1));
        assert_eq!(viewed.len(), 2);
        let paths: Vec<String> = viewed.saved().into_iter().map(|tick| tick.path).collect();
        assert_eq!(paths, ["b.rs", "a.rs"], "the newest is last, which is the order that the oldest go in");
    }

    #[test]
    fn clear_takes_every_tick_of_the_folder_and_no_other() {
        let mut viewed = Viewed::default();
        viewed.mark("/p", "a.rs", print(1));
        viewed.mark("/q", "a.rs", print(1));
        viewed.mark("/p", "b.rs", print(1));
        assert_eq!(viewed.clear("/p"), 2);
        assert!(viewed.is_viewed("/q", "a.rs", print(1)));
        assert!(!viewed.has_file("/p", "a.rs") && !viewed.has_file("/p", "b.rs"));
        assert_eq!(viewed.clear("/p"), 0);
        assert_eq!(viewed.len(), 1);
    }

    #[test]
    fn a_file_is_forgotten_whatever_change_it_was_viewed_at() {
        let mut viewed = Viewed::default();
        viewed.mark("/p", "a.rs", print(1));
        viewed.mark("/p", "a.rs", print(2));
        viewed.mark("/p", "b.rs", print(1));
        viewed.mark("/q", "a.rs", print(1));
        assert!(viewed.forget_file("/p", "a.rs"));
        assert!(!viewed.has_file("/p", "a.rs") && !viewed.is_viewed("/p", "a.rs", print(1)) && !viewed.is_viewed("/p", "a.rs", print(2)));
        assert!(viewed.is_viewed("/p", "b.rs", print(1)) && viewed.is_viewed("/q", "a.rs", print(1)), "no other file or folder is touched");
        assert!(!viewed.forget_file("/p", "a.rs"), "a file that is not there is not forgotten");
        assert_eq!(viewed.len(), 2);
    }

    #[test]
    fn the_walk_goes_on_from_the_place_after_the_one_given_and_comes_round_to_it() {
        let yes = |ats: &'static [usize]| move |at: usize| ats.contains(&at);
        assert_eq!(next_where(5, None, yes(&[1, 3])), Some(1));
        assert_eq!(next_where(5, Some(1), yes(&[1, 3])), Some(3));
        assert_eq!(next_where(5, Some(3), yes(&[1, 3])), Some(1), "round to the start");
        assert_eq!(next_where(5, Some(1), yes(&[1])), Some(1), "the one that is left is where it stands");
        assert_eq!(next_where(5, Some(2), yes(&[])), None);
        assert_eq!(next_where(0, None, yes(&[0])), None);
        assert_eq!(next_where(3, Some(7), yes(&[0, 2])), Some(0), "a place past the end goes round to the start");
    }

    #[test]
    fn mark_all_ticks_each_file_with_its_own_change() {
        let mut viewed = Viewed::default();
        assert_eq!(viewed.mark_all("/p", [("a.rs", print(1)), ("b.rs", print(2)), ("c.rs", print(3))]), 3);
        assert!(viewed.is_viewed("/p", "b.rs", print(2)) && !viewed.is_viewed("/p", "b.rs", print(1)));
        // The same again changes nothing: nothing is ticked twice.
        assert_eq!(viewed.mark_all("/p", [("a.rs", print(1)), ("b.rs", print(2))]), 2);
        assert_eq!(viewed.len(), 3);
        assert_eq!(viewed.mark_all("/p", []), 0);
    }

    #[test]
    fn the_walk_goes_by_the_order_the_files_are_listed_in_and_comes_round() {
        let mut viewed = Viewed::default();
        viewed.mark_all("/p", [("b.rs", print(2)), ("d.rs", print(4))]);
        let files = [("a.rs", print(1)), ("b.rs", print(2)), ("c.rs", print(3)), ("d.rs", print(4)), ("e.rs", print(5))];
        let next = |viewed: &Viewed, files: &[(&str, Print)], from: Option<usize>| {
            next_where(files.len(), from, |at| !viewed.is_viewed("/p", files[at].0, files[at].1))
        };
        // From nothing, the first that is not viewed; from a file, the next after it; at the end, round to the start.
        assert_eq!(next(&viewed, &files, None), Some(0));
        assert_eq!(next(&viewed, &files, Some(0)), Some(2));
        assert_eq!(next(&viewed, &files, Some(2)), Some(4));
        assert_eq!(next(&viewed, &files, Some(4)), Some(0), "it goes round");
        assert_eq!(next(&viewed, &files, Some(1)), Some(2), "from a file that is viewed too");
        // The one that is left is where it stands: nothing else is there to walk to.
        viewed.mark_all("/p", [("a.rs", print(1)), ("c.rs", print(3))]);
        assert_eq!(next(&viewed, &files, Some(4)), Some(4));
        assert_eq!(next(&viewed, &files, Some(0)), Some(4));
        // All viewed, or nothing listed: there is no next.
        viewed.mark("/p", "e.rs", print(5));
        assert_eq!(next(&viewed, &files, Some(0)), None);
        assert_eq!(next(&viewed, &[], None), None);
        assert_eq!(next(&viewed, &[], Some(3)), None);
        // A place that is past the end (the list shrank under the keyboard) goes round to the start.
        viewed.clear("/p");
        assert_eq!(next(&viewed, &files, Some(99)), Some(0));
        assert_eq!(next(&viewed, &files, Some(usize::MAX)), Some(0));
    }

    #[test]
    fn the_oldest_go_first_where_there_are_too_many() {
        let mut viewed = Viewed::default();
        let names: Vec<String> = (0..(MOST_TICKS + 50)).map(|n| format!("src/file_{n}.rs")).collect();
        assert_eq!(viewed.mark_all("/p", names.iter().map(|name| (name.as_str(), print(1)))), MOST_TICKS);
        assert_eq!(viewed.len(), MOST_TICKS);
        assert!(!viewed.has_file("/p", "src/file_0.rs") && !viewed.has_file("/p", "src/file_49.rs"));
        assert!(viewed.has_file("/p", "src/file_50.rs") && viewed.is_viewed("/p", &format!("src/file_{}.rs", MOST_TICKS + 49), print(1)));
        // The same file read again after each edit does not fill the record with what it was: the oldest of ITS ticks go.
        let mut viewed = Viewed::default();
        for n in 0..10 {
            viewed.mark("/p", "a.rs", print(n));
        }
        assert_eq!(viewed.len(), MOST_PER_FILE);
        assert!(viewed.is_viewed("/p", "a.rs", print(9)) && viewed.is_viewed("/p", "a.rs", print(6)));
        assert!(!viewed.is_viewed("/p", "a.rs", print(5)));
    }

    #[test]
    fn a_folder_or_a_path_that_cannot_be_kept_is_not_a_tick() {
        let mut viewed = Viewed::default();
        assert!(!viewed.mark("", "a.rs", print(1)));
        assert!(!viewed.mark("/p", "", print(1)));
        assert!(!viewed.mark("/p", &"x".repeat(MOST_PATH + 1), print(1)));
        assert!(!viewed.mark("/p", "a\0b", print(1)));
        assert!(viewed.mark("/p", &"x".repeat(MOST_PATH), print(1)));
        assert_eq!(viewed.len(), 1);
        // The files that cannot be kept are left out of "Mark all viewed", and the others are ticked.
        assert_eq!(viewed.mark_all("/p", [("", print(1)), ("ok.rs", print(1))]), 1);
        assert_eq!(viewed.mark_all("", [("ok.rs", print(1))]), 0);
    }

    #[test]
    fn a_layout_is_read_clean_and_written_back_as_it_was_read() {
        let tick = |folder: &str, path: &str, print: &str| ViewedTick { folder: folder.into(), path: path.into(), print: print.into() };
        let saved = vec![
            tick("/p", "a.rs", "00000000000000a1"),
            tick("/p", "bad print", "not hex at all!!"),
            tick("", "a.rs", "00000000000000a2"),
            tick("/p", "", "00000000000000a3"),
            tick("/p", "a.rs", "00000000000000a1"),
            tick("/p", "b.rs", "00000000000000B2"),
        ];
        let viewed = Viewed::from_saved(&saved);
        assert_eq!(viewed.len(), 2, "the repeated one is one, the others that are not ticks are left out");
        assert!(viewed.is_viewed("/p", "b.rs", 0xb2) && viewed.is_viewed("/p", "a.rs", 0xa1));
        // The one that was said twice is the newer of the two: it is last.
        assert_eq!(viewed.saved(), vec![tick("/p", "a.rs", "00000000000000a1"), tick("/p", "b.rs", "00000000000000b2")]);
        // What is written is read as the same.
        assert_eq!(Viewed::from_saved(&viewed.saved()), viewed);
    }

    #[test]
    fn the_store_gives_what_it_has_to_the_layout_and_takes_what_the_layout_had() {
        assert!(saved().is_empty());
        let before = vec![ViewedTick { folder: "/p".into(), path: "old.rs".into(), print: print_text(print(1)) }];
        seed(&before);
        with(|viewed| {
            assert!(viewed.is_viewed("/p", "old.rs", print(1)));
            viewed.mark("/p", "new.rs", print(2));
        });
        // A window made now gets the layout that was kept, and what was marked in this run stays and is the newer.
        seed(&[ViewedTick { folder: "/p".into(), path: "older.rs".into(), print: print_text(print(3)) }]);
        let paths: Vec<String> = saved().into_iter().map(|tick| tick.path).collect();
        assert_eq!(paths, ["older.rs", "old.rs", "new.rs"]);
        with(|viewed| {
            viewed.clear("/p");
        });
        assert!(saved().is_empty());
    }

    fn key(path: &str, scope: u8) -> Key {
        ("/p".to_string(), path.to_string(), scope)
    }

    #[test]
    fn a_row_is_plain_viewed_or_changed_since_by_what_was_read_of_its_file() {
        let mut viewed = Viewed::default();
        viewed.mark("/p", "a.rs", print(1));
        let mut watch = Watch::default();
        let read = |print: Option<Print>| Read { token: 1, print };
        // A file that was never ticked is plain, whatever is read of it.
        assert_eq!(watch.face(&viewed, "/p", "b.rs", 1), Face::Plain);
        watch.prints.insert(key("b.rs", 1), read(Some(print(7))));
        assert_eq!(watch.face(&viewed, "/p", "b.rs", 1), Face::Plain);
        // A ticked file that is not read yet is believed: what the layout kept stands until it is read.
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 1), Face::Viewed);
        // Read, and its change is the one that was viewed.
        watch.prints.insert(key("a.rs", 1), read(Some(print(1))));
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 1), Face::Viewed);
        // Read, and it is another change: it changed since, and says so.
        watch.prints.insert(key("a.rs", 1), read(Some(print(2))));
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 1), Face::Changed);
        // Read, and git could not say what it is: the tick is believed.
        watch.prints.insert(key("a.rs", 1), read(None));
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 1), Face::Viewed);
        // A file with a part that is staged and a part that is not: the staged part was viewed, so the part that was never read is no
        // change since, and the viewed part stays viewed.
        watch.prints.insert(key("a.rs", 1), read(Some(print(2))));
        watch.prints.insert(key("a.rs", 2), read(Some(print(1))));
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 1), Face::Plain);
        assert_eq!(watch.face(&viewed, "/p", "a.rs", 2), Face::Viewed);
        // A file that was ticked a moment ago is drawn as viewed before its change is read.
        assert_eq!(watch.face(&viewed, "/p", "c.rs", 1), Face::Plain);
        watch.pending.insert(key("c.rs", 1));
        assert_eq!(watch.face(&viewed, "/p", "c.rs", 1), Face::Viewed);
        assert_eq!(watch.face(&viewed, "/q", "c.rs", 1), Face::Plain, "another folder is another project");
        assert!(Face::Viewed.quiet() && !Face::Plain.quiet() && !Face::Changed.quiet());
    }

    #[test]
    fn the_words_say_how_many_files_are_viewed_and_how_many_lines_a_folded_change_has() {
        assert_eq!(count_words(0, 5), "0 of 5 viewed");
        assert_eq!(count_words(2, 5), "2 of 5 viewed");
        assert_eq!(count_words(5, 5), "5 of 5 viewed");
        assert_eq!(count_words(1_200, 3_000), "1,200 of 3,000 viewed", "the thousands are told apart, as the line over the list has them");
        assert_eq!(fold_words(0), "Viewed: 0 lines changed.");
        assert_eq!(fold_words(1), "Viewed: 1 line changed.");
        assert_eq!(fold_words(12), "Viewed: 12 lines changed.");
        assert_eq!(fold_words(1_234), "Viewed: 1,234 lines changed.");
    }

    #[test]
    fn the_box_of_a_file_that_changed_since_is_in_the_waiting_fill_and_each_of_the_three_boxes_is_its_own_in_every_scheme() {
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            assert_eq!(box_fill(Face::Viewed, &theme), theme.done, "{}", scheme.id);
            assert_eq!(box_fill(Face::Changed, &theme), theme.waiting, "{}", scheme.id);
            assert_ne!(box_fill(Face::Plain, &theme), box_fill(Face::Viewed, &theme), "{}", scheme.id);
            assert_ne!(box_fill(Face::Plain, &theme), box_fill(Face::Changed, &theme), "{}", scheme.id);
            assert_ne!(box_fill(Face::Viewed, &theme), box_fill(Face::Changed, &theme), "{}", scheme.id);
        }
    }

    #[test]
    fn the_head_says_how_many_are_viewed_beside_the_count_of_files_when_it_has_the_room_and_in_its_place_when_it_has_not() {
        let files = |words: &str| words.to_string();
        // Nothing is viewed: the line is what it was, whatever the room.
        assert_eq!(
            head_of(files("5 files"), false, 6, (0, 5), 244.0),
            Head { words: files("5 files"), cut: false, aside: None, in_words: false }
        );
        // A panel of 244 points (what it began at before `b868`, which made it 280, and what a person who made it narrower has): `5 files +14 -2`
        // and `2 of 5 viewed` stand side by side, as the first picture of it shows.
        let side_by_side = head_of(files("5 files"), false, 6, (2, 5), 244.0);
        assert_eq!(side_by_side.aside.as_deref(), Some("2 of 5 viewed"));
        assert!(!side_by_side.in_words && !side_by_side.cut && side_by_side.words == "5 files");
        // A longer line does not fit there: the count of viewed files stands in the place of the count of files (the tab's badge has that).
        let in_place = head_of(files("12 files"), false, 8, (3, 12), 244.0);
        assert_eq!((in_place.words.as_str(), in_place.aside.as_deref(), in_place.in_words, in_place.cut), ("3 of 12 viewed", None, true, true));
        // A wider panel has the room for both again.
        let wide = head_of(files("12 files"), false, 8, (3, 12), 360.0);
        assert_eq!((wide.words.as_str(), wide.aside.as_deref(), wide.in_words), ("12 files", Some("3 of 12 viewed"), false));
        // A list that was cut says so in words of its own, which are not given up for the count, however wide the panel is.
        let cut = head_of(files("2,000 of 5,000 files"), true, 12, (1, 2_000), 1_000.0);
        assert_eq!(cut, Head { words: files("2,000 of 5,000 files"), cut: true, aside: None, in_words: false });
        // No width at all is no panic, and the count is still what the line says.
        let none = head_of(files("1 file"), false, 0, (1, 1), 0.0);
        assert_eq!((none.words.as_str(), none.in_words), ("1 of 1 viewed", true));
    }

    #[test]
    fn a_new_folder_is_no_file_of_the_review_and_every_other_path_is() {
        assert!(!takes_a_tick("many/"), "git lists a new folder as one row, and it has no change to print");
        assert!(!takes_a_tick("src/deep/er/"));
        for path in ["a.rs", "src/a.rs", "dir with spaces/a b.rs", "\u{e9}t\u{e9}/\u{e9}.txt", "no_slash_at_the_end"] {
            assert!(takes_a_tick(path), "{path}");
        }
    }

    #[test]
    fn each_part_of_a_file_that_a_row_can_show_has_a_key_of_its_own() {
        let codes = [scope_code(None), scope_code(Some(gitops::Scope::Unstaged)), scope_code(Some(gitops::Scope::Staged)), scope_code(Some(gitops::Scope::BranchBase))];
        for (at, code) in codes.iter().enumerate() {
            assert_eq!(usize::from(*code), at, "the numbers are 0 to 3, which is what `Watch::face` runs over");
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "viewed_window_tests.rs"]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "viewed_narrow_tests.rs"]
mod narrow_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "file_icons_window_tests.rs"]
mod file_icons_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "viewed_back_tests.rs"]
mod back_tests;
