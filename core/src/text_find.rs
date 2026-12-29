//! What the one search finds in the TEXT of the files of a project (his A994, b1620): the lines that say the words a person typed after
//! the `%`, file by file, found in the project's own folder wherever that is.
//!
//! One function does it for both places. The window calls `find` on a background thread for a project on this computer; the far end
//! (`far.rs`, `Question::Text`) calls the same one in the folder of the project on the other machine and sends `Found` back, so a
//! Computer's files are looked through where they are and only the few lines that say the words cross the connection, as the Files tree
//! asks the server for the names of a project (`Question::Index`) and not for the files.
//!
//! The look is made on the spot every time: nothing is indexed, and what the files say is never kept (only the list of their names is, for a few seconds, so that the looks
//! of one phrase do not walk the folders each time: `LISTING_KEPT`), so a line that was saved a second ago is found, and a project
//! that is not searched costs nothing. What it costs is bounded, and every bound is a number below: the files are the ones `disk::index`
//! lists (what the ignore files leave out is not read), a file past two megabytes is not read (data, a log, a minified bundle; the bytes of
//! the file are counted, in UTF-16 too), a file with a zero byte in its first part is not text unless it begins with the byte order mark of
//! UTF-16 (what Windows PowerShell 5.1 writes with `>`: the file is read as the viewer reads it, `project::utf16_of`), and a look stops when it
//! has enough files or has gone on for a few seconds, and then says it was cut, so that a person who typed a word that is in every file gets
//! thirty of them at once and not the end of a long walk.
//!
//! Case does not matter. Both sides are held up in the one form (`fold::lower`, his b383) wherever a line has a letter that is not plain
//! ASCII; a line of plain ASCII is looked through as bytes, which is what makes a project of a hundred megabytes a matter of a fraction of
//! a second. The words are one phrase: they are found as they were typed, spaces inside them kept, in one line.

use serde::{Deserialize, Serialize};
use std::io::Read as _;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Fewest letters that are looked for in files: with one letter nearly every line of every file says it.
pub const LEAST_LETTERS: usize = 2;
/// Most files that a look tells.
pub const MOST_FILES: usize = 30;
/// Most lines of one file that a look tells (the rest are counted).
pub const MOST_LINES: usize = 5;
/// Most lines of one file, past the ones it tells, whose numbers a look carries so that F4 walks them too (`Hits::more_at`): the count says all of the rest, but a file of a million lines
/// that all say the words does not make an answer of a million numbers.
pub const MOST_WALK: usize = 200;
/// Most letters of a line that a look tells.
pub const MOST_SHOWN: usize = 160;
/// A file bigger than this is not read.
const MOST_FILE_BYTES: u64 = 2 << 20;
/// What one look reads in all and how long it goes on before it says it was cut.
const MOST_READ: u64 = 512 << 20;
const MOST_TIME: Duration = Duration::from_secs(4);
/// The files that the workers of a look read together, and how many workers there are.
const CHUNK: usize = 256;
const WORKERS: usize = 4;
/// What stands where a line was cut.
const GAP: char = '\u{2026}';

/// What a look found: the files that say the words, in the order of their paths.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub files: Vec<Hits>,
    /// The look stopped before it had read every file (it had enough files, or it took too long): there can be more.
    #[serde(default)]
    pub cut: bool,
}

/// The lines of one file that say the words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hits {
    /// From the root of the project, with `/` between the names.
    pub path: String,
    /// The first lines that say the words, at most `MOST_LINES`.
    pub lines: Vec<Line>,
    /// How many more lines of the file say them.
    #[serde(default)]
    pub more: usize,
    /// The numbers of the first of those lines, from 1 and in order, at most `MOST_WALK` of them: the list has no row for these lines, and F4 goes through them after the listed ones
    /// (`palette::text_look::walked`). A far end that does not tell them sends none, and F4 walks the listed lines only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_at: Vec<usize>,
}

/// One line that says the words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// From 1.
    pub number: usize,
    /// The line as a row shows it: no indent, no control characters, and cut around the words when it is long.
    pub text: String,
}

/// The words that are looked for, held up in the one form.
pub struct Needle {
    folded: String,
    letters: Vec<char>,
}

impl Needle {
    /// None when the words have fewer than `LEAST_LETTERS` letters once the spaces at both ends are taken off.
    pub fn new(words: &str) -> Option<Needle> {
        let folded = crate::fold::lower(words.trim());
        let letters: Vec<char> = folded.chars().map(crate::fold::letter).collect();
        (letters.len() >= LEAST_LETTERS).then_some(Needle { folded, letters })
    }
}

/// Where the ASCII `needle`, made small, first stands in `bytes`, whatever the case of the letters there.
fn find_ascii(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    let first = *needle.first()?;
    let last_start = bytes.len().checked_sub(needle.len())?;
    let mut at = 0;
    while at <= last_start {
        at += bytes[at..=last_start].iter().position(|byte| byte.to_ascii_lowercase() == first)?;
        if bytes[at + 1..at + needle.len()].iter().zip(&needle[1..]).all(|(byte, want)| byte.to_ascii_lowercase() == *want) {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// The byte where the letters `needle` first stand in `text`, each letter held up as `fold::letter` holds it (the sigma that ends a word is the sigma of the middle, a dotted capital
/// `I` is an `i`). A line whose letters are written in another form than the words (a letter and its mark against the one character) is found by `fold::lower` and not here: it has no place.
fn find_letters(text: &str, needle: &[char]) -> Option<usize> {
    let letters: Vec<(usize, char)> = text.char_indices().map(|(at, ch)| (at, crate::fold::letter(ch))).collect();
    letters.windows(needle.len()).find(|run| run.iter().map(|(_, ch)| *ch).eq(needle.iter().copied())).map(|run| run[0].0)
}

/// Which letters of `text` are the words, as the places of the chars (what the accent is drawn on in a row): every stand of them, letter
/// by letter, case not told apart. Nothing when the words are too short to be looked for.
pub fn marks(words: &str, text: &str) -> Vec<usize> {
    let Some(needle) = Needle::new(words) else { return Vec::new() };
    let letters: Vec<char> = text.chars().map(crate::fold::letter).collect();
    let mut marks = Vec::new();
    let mut at = 0;
    while at + needle.letters.len() <= letters.len() {
        if letters[at..at + needle.letters.len()] == needle.letters[..] {
            marks.extend(at..at + needle.letters.len());
            at += needle.letters.len();
        } else {
            at += 1;
        }
    }
    marks
}

/// A character that makes text run the other way round: in a line of a file it would turn the words of a row about, and say what the file
/// does not. The ones that take no room and turn nothing (a joiner of a family of emoji, a zero width space) are left in the line.
fn bends(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A line of text as a row can show it: each control character is a space, the ones that turn text about are gone, and no space ends it.
fn clean(text: &str) -> String {
    let mut line: String = text.chars().filter(|ch| !bends(*ch)).map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    line.truncate(line.trim_end().len());
    line
}

impl Found {
    /// What a far end told, without what a look never tells: a file that is not a path down from the root (`is_path` says), more files and
    /// lines (and numbers of lines for F4) than the bounds have, and in a line the controls and the characters that turn text about, and the letters past the bound.
    pub fn tidy(&mut self, is_path: fn(&str) -> bool) {
        self.files.retain(|file| is_path(&file.path));
        self.files.truncate(MOST_FILES);
        for file in &mut self.files {
            file.lines.truncate(MOST_LINES);
            file.more_at.truncate(MOST_WALK);
            for line in &mut file.lines {
                line.text = clean(crate::graphemes::head(&line.text, MOST_SHOWN + 1));
            }
        }
    }
}

/// A line as a row shows it, given what comes before the place where the words were found and what comes from it on: the start of the
/// line without its indent, no control characters, and when the line is long, cut around the words (a few letters of what comes before
/// them, the rest up to `MOST_SHOWN`, a `GAP` where it was cut). Only small pieces of the line are decoded, so a minified line of a
/// megabyte costs what a short one does, and every cut is at the end of a whole cluster of letters (`graphemes`).
fn shown(before: &[u8], after: &[u8]) -> String {
    // A row shows the first sixty letters or so of a line: the words that stand in the first NEAR letters of it (once its indent is off)
    // keep the start of their line, else a few letters of what comes before them are kept and the rest of the room is theirs.
    const NEAR: usize = 48;
    const BEHIND: usize = 24;
    let indent = before.iter().position(|byte| !matches!(byte, b' ' | b'\t')).unwrap_or(before.len());
    let before = &before[indent..];
    let whole = (before.len() <= 4 * NEAR).then(|| String::from_utf8_lossy(before));
    let lead = match whole {
        Some(text) if text.chars().count() <= NEAR => text.to_string(),
        _ => {
            // Eight bytes for each letter that is kept: the window may begin in the middle of a letter, and that half is not kept.
            let window = String::from_utf8_lossy(&before[before.len().saturating_sub(8 * BEHIND)..]);
            format!("{GAP}{}", crate::graphemes::tail(&window, BEHIND).trim_start())
        }
    };
    let room = MOST_SHOWN.saturating_sub(lead.chars().count());
    let text = String::from_utf8_lossy(&after[..after.len().min(4 * MOST_SHOWN)]);
    let rest = crate::graphemes::head(&text, room);
    let cut = rest.len() < text.len() || after.len() > 4 * MOST_SHOWN;
    let mut line = clean(&format!("{lead}{rest}"));
    if cut {
        line.push(GAP);
    }
    line
}

/// Whether one line (the bytes between two line breaks) says the words. A line of plain ASCII says the words of plain ASCII as its bytes spell them and says no other; a line that has a
/// letter that is not plain ASCII is held up in the one form with the words (`fold::lower`), where a dotted capital `I` is an `i`, the sign of the Kelvin a `k`, and an `e` with its mark
/// is the `é` and not an `e`.
fn says(raw: &[u8], needle: &Needle) -> bool {
    if raw.is_ascii() {
        return needle.folded.is_ascii() && find_ascii(raw, needle.folded.as_bytes()).is_some();
    }
    crate::fold::lower(&String::from_utf8_lossy(raw)).contains(&needle.folded)
}

/// The lines of `bytes` that say the needle: the first `MOST_LINES` of them, how many more there are, and the numbers of the first `MOST_WALK` of those (`Hits::more_at`). None when no line does.
fn scan(bytes: &[u8], needle: &Needle) -> Option<(Vec<Line>, usize, Vec<usize>)> {
    let mut lines = Vec::new();
    let mut more_at = Vec::new();
    let mut total = 0;
    // A file of plain ASCII is looked through whole as bytes; one with a letter that is not is looked through line by line (`says`).
    if needle.folded.is_ascii() && bytes.is_ascii() {
        let want = needle.folded.as_bytes();
        // `from` is where a line begins, `counted` the place up to which the line breaks are counted, `number` the line that begins there.
        let (mut from, mut counted, mut number) = (0, 0, 1);
        while let Some(found) = find_ascii(&bytes[from..], want) {
            let hit = from + found;
            let start = bytes[from..hit].iter().rposition(|byte| *byte == b'\n').map_or(from, |at| from + at + 1);
            let end = bytes[hit..].iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |at| hit + at);
            number += bytes[counted..start].iter().filter(|byte| **byte == b'\n').count();
            counted = start;
            total += 1;
            if lines.len() < MOST_LINES {
                lines.push(Line { number, text: shown(&bytes[start..hit], &bytes[hit..end]) });
            } else if more_at.len() < MOST_WALK {
                more_at.push(number);
            }
            from = end + 1;
            if from >= bytes.len() {
                break;
            }
        }
    } else {
        for (index, raw) in bytes.split(|byte| *byte == b'\n').enumerate() {
            if !says(raw, needle) {
                continue;
            }
            total += 1;
            if lines.len() < MOST_LINES {
                let line = String::from_utf8_lossy(raw);
                let at = find_letters(&line, &needle.letters).unwrap_or(0);
                lines.push(Line { number: index + 1, text: shown(line[..at].as_bytes(), line[at..].as_bytes()) });
            } else if more_at.len() < MOST_WALK {
                more_at.push(index + 1);
            }
        }
    }
    if total == 0 {
        return None;
    }
    let more = total - lines.len();
    Some((lines, more, more_at))
}

/// A file as bytes, when it is a file that is read: a named pipe that nobody writes to is not waited for (`O_NONBLOCK`), and a file
/// past `MOST_FILE_BYTES` is none.
fn read(path: &Path) -> Option<Vec<u8>> {
    use crate::os_fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MOST_FILE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0));
    file.take(MOST_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// What one file says: how many bytes were read of it, and its lines with the words.
fn scan_file(root: &Path, name: &str, needle: &Needle) -> (u64, Option<Hits>) {
    let Some(bytes) = read(&root.join(name)) else { return (0, None) };
    // What was read, the raw bytes: the bound of a file and the budget of a look count those, and not the letters that they make.
    let size = bytes.len() as u64;
    // A file that begins with the byte order mark of UTF-16 is text, whatever zeros it has (Windows PowerShell 5.1 writes one with `>`): it is
    // searched as the file viewer reads it. With no mark, a zero byte in the first part is what makes a file not text.
    let decoded = crate::project::utf16_of(&bytes);
    let text = match &decoded {
        Some(text) => text.as_bytes(),
        None if bytes.iter().take(8000).any(|byte| *byte == 0) => return (size, None),
        None => &bytes[..],
    };
    (size, scan(text, needle).map(|(lines, more, more_at)| Hits { path: name.to_string(), lines, more, more_at }))
}

/// A run of files read by a few workers at once, the answers in the order of the names.
fn scan_chunk(root: &Path, names: &[String], needle: &Needle) -> Vec<(u64, Option<Hits>)> {
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<(u64, Option<Hits>)>> = names.iter().map(|_| Mutex::new((0, None))).collect();
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(names.len()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(name) = names.get(at) else { break };
                    let answer = scan_file(root, name, needle);
                    *slots[at].lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = answer;
                }
            });
        }
    });
    slots.into_iter().map(|slot| slot.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner())).collect()
}

/// How long the list of the files of a project is kept for the looks that follow it. A look is made when the words have rested in the field, so a
/// person who types a phrase makes one at each rest, and each of them walked every folder of the project again (b2656). A file made since is in
/// the list of the look that comes after this long. What the files say is read afresh by each look: only their names are kept.
const LISTING_KEPT: Duration = Duration::from_secs(15);
/// How many projects have their list kept at once.
const LISTINGS: usize = 8;

/// A project's list of files, and when it was made.
struct Kept {
    root: std::path::PathBuf,
    at: Instant,
    files: std::sync::Arc<Vec<String>>,
}

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// The files of the project at `root` as `disk::index` lists them: the list that an earlier look made, when it was made less than `LISTING_KEPT`
/// before `now`, and else one made now (which the looks that follow use). The lists are the ones in `lists`: `KEPT` for the program, and a test's own
/// for a test that pins how they are kept (the tests that run at once would otherwise share the `LISTINGS` places of `KEPT`, and one that asks as of a
/// later time would take the lists that the others just made for old).
fn listing(lists: &Mutex<Vec<Kept>>, root: &Path, now: Instant) -> std::sync::Arc<Vec<String>> {
    let fresh = |held: &Kept| held.root == root && now.saturating_duration_since(held.at) < LISTING_KEPT;
    if let Some(held) = lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().find(|held| fresh(held)) {
        return held.files.clone();
    }
    // The folders are walked with the lists unlocked: a look of another project does not wait for the walk.
    let files = std::sync::Arc::new(crate::disk::index(root));
    let mut kept = lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    kept.retain(|held| held.root != root && now.saturating_duration_since(held.at) < LISTING_KEPT);
    if kept.len() >= LISTINGS {
        kept.remove(0);
    }
    kept.push(Kept { root: root.to_path_buf(), at: now, files: files.clone() });
    files
}

/// The files of the project at `root` that say `words`, as `disk::index` lists them (by path, what the ignore files leave out is not
/// read), the list being the one that the look before this made if that was a moment ago (`listing`). `stop` says that the answer is not wanted any more
/// (the person typed on): it is asked between runs of files.
pub fn find(root: &Path, words: &str, stop: &dyn Fn() -> bool) -> Found {
    find_with(&KEPT, root, words, stop)
}

/// `find`, the lists of the looks before it being the ones in `lists`.
fn find_with(lists: &Mutex<Vec<Kept>>, root: &Path, words: &str, stop: &dyn Fn() -> bool) -> Found {
    let Some(needle) = Needle::new(words) else { return Found::default() };
    find_in(root, &listing(lists, root, Instant::now()), &needle, stop)
}

/// `find` over the files that are listed already: their paths from `root`, in the order of the names.
pub fn find_in(root: &Path, files: &[String], needle: &Needle, stop: &dyn Fn() -> bool) -> Found {
    let started = Instant::now();
    let mut found = Found::default();
    let mut taken = 0;
    for (run, names) in files.chunks(CHUNK).enumerate() {
        if stop() || started.elapsed() > MOST_TIME || taken > MOST_READ {
            found.cut = true;
            return found;
        }
        for (place, (bytes, hits)) in scan_chunk(root, names, needle).into_iter().enumerate() {
            taken += bytes;
            let Some(hits) = hits else { continue };
            found.files.push(hits);
            if found.files.len() == MOST_FILES {
                found.cut = run * CHUNK + place + 1 < files.len();
                return found;
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "text_find_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "text_find_folding_tests.rs"]
mod folding_tests;

#[cfg(test)]
#[path = "text_find_sigma_tests.rs"]
mod sigma_tests;

#[cfg(test)]
#[path = "text_find_matrix_tests.rs"]
mod matrix_tests;

#[cfg(test)]
#[path = "text_find_hostile_tests.rs"]
mod hostile_tests;

#[cfg(test)]
#[path = "text_find_utf16_tests.rs"]
mod utf16_tests;

#[cfg(all(test, windows))]
#[path = "text_find_windows_tests.rs"]
mod windows_tests;
