//! What a command printed, whole, in a file of Cursio's own.
//!
//! The program of an agent tells a window of a long output only what fits one event (`acp::transcript::whole_of`: some hundred lines, in at most
//! `osc::REPORT_LIMIT` bytes), so a card that was opened to all of its lines of a build that printed a hundred thousand showed those few hundred and said how many it
//! had left out. The program now files the lines it was given, all of them, under `tool-output/` in Cursio's own folder, and tells the window which file
//! (`Event::Filed`). The window reads from it the rows that a card can set (`WINDOW`: the first lines, the last, and the count of the lines between them) and keeps them
//! as the call's `whole`; what is read is never more than a card draws, however long the file is. The lines between are read when the person asks for them, a page at a time
//! and no more than `MIDDLE_MOST` of them (`Place`, `Ask`), and put into the card in their places.
//!
//! What a window is asked to read is a NAME that `file_away` made (sixteen hex digits and `.out`), looked for in the folder of its own computer and nowhere else: a
//! window that shows a Thread of another computer finds no such file and keeps what the event told, and an event can never name a path. The files are no part of a
//! Thread: they are a cache of what the agents printed, a file is the same name for the same text, and the oldest go (`sweep`).

use super::Detail;
use std::collections::BTreeSet;
use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// How many rows a card sets of what a command printed, at most: its first lines, its last, and the one row that says how many lie between them.
pub const WINDOW: usize = 2000;
/// How many of those rows are the first lines of the output.
const FIRST: usize = 500;
/// How many are the last lines of it (the rest of the window is the row that says how many were left out).
const LAST: usize = WINDOW - FIRST - 1;
/// How many bytes are read from the head of a file that is longer than what is read of both ends, and how many from its tail: a line is cut at 160 characters where it is
/// told (`acp::transcript::held_line`), so this holds the lines that are wanted of each end.
const READ_FIRST: u64 = 384 * 1024;
const READ_LAST: u64 = 1024 * 1024;
/// How long a file stays after it was last made or asked for.
const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How many bytes the folder holds before the oldest files go, whatever their age.
const MOST_BYTES: u64 = 512 * 1024 * 1024;

/// Where the files are: `tool-output/` in Cursio's own folder.
pub(super) fn folder() -> PathBuf {
    crate::config::data_dir().join("tool-output")
}

/// Whether `name` is a name that `file_away` makes: sixteen lower-case hex digits and `.out`. Nothing else is opened, whatever an event says.
pub(super) fn is_name(name: &str) -> bool {
    name.strip_suffix(".out").is_some_and(|stem| stem.len() == 16 && stem.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
}

/// The name of the file that holds `text`: the same text is the same name, so a Thread that is told again from its session, or a command that printed what another did,
/// is one file.
fn name_of(text: &str) -> String {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}.out", hasher.finish())
}

/// Makes the file as young as this telling is, so that the sweep does not take a file that a Thread still reads from. False where the file is not there any more (the sweep of another
/// window took it after it was looked at): it is to be written again. A file that cannot be opened for writing is there still, and is read as it is.
pub(super) fn touched(path: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(file) => {
            let _ = file.set_modified(SystemTime::now());
            true
        }
        Err(error) => error.kind() != ErrorKind::NotFound,
    }
}

/// Files the lines that a call printed, all of them, one to a line of the file. The name of the file and how many lines it holds, or none where the lines could not
/// be kept (a window then has the part that was told, as it had before).
pub fn file_away(printed: &[Detail]) -> Option<(String, usize)> {
    file_into(&folder(), printed)
}

/// `file_away` into the folder that is given: what is there already is asked for again and not written again (a Thread that is told again from its session files the same texts
/// at each open), and the folder is looked through once for what is too old and for what a crash left (`sweep_once`), at the first file that is made in it, and not at each.
pub(super) fn file_into(folder: &Path, printed: &[Detail]) -> Option<(String, usize)> {
    let mut text = String::new();
    let mut count = 0usize;
    for line in printed {
        let Detail::Output(words) = line else { continue };
        // A line is one line of the file: one that holds a break was told as one line and is read as one.
        if words.contains(['\n', '\r']) {
            text.push_str(&words.replace(['\n', '\r'], " "));
        } else {
            text.push_str(words);
        }
        text.push('\n');
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let name = name_of(&text);
    let path = folder.join(&name);
    // A file of the length of the text is the text (the name is made of it): it is asked for again, and is as young as this telling is. One that is new, or is cut or is another text that came to
    // the same name, or is gone since it was looked at, is written, whole.
    let whole = std::fs::metadata(&path).is_ok_and(|seen| seen.len() == text.len() as u64);
    if !whole || !touched(&path) {
        crate::atomic_file::write_quick_in_swept_folder(&path, text.as_bytes(), crate::atomic_file::PRIVATE).ok()?;
        sweep_once(folder);
    }
    Some((name, count))
}

/// The rows that a card can be opened to, from the file `name` that holds `told` lines: all of them where they fit `WINDOW`, else the first `FIRST` lines, a `Detail::Left` that
/// counts the lines between, and the last `LAST`. None for a name that `file_away` did not make, a file that is not here (it is on another computer, or it went with the
/// sweep), one that cannot be read, and one that does not hold what the event said: fewer lines or more, or an end that is cut inside a line (`holds`). A window that is given none keeps
/// the rows that it has.
pub fn whole_of_file(name: &str, told: usize) -> Option<Vec<Detail>> {
    whole_in(&folder(), name, told)
}

/// Whether `bytes` are the `told` lines of a file that `file_into` made: every line ends with its own break (`\n`, and a `\r` before it is a part of that break), nothing follows the
/// last break, and there are as many breaks as the event said. A file that stops inside a line, or holds fewer lines or more, is not the file that the event names. An empty file holds
/// what an event of 0 lines says and nothing else (`file_into` files no call that printed nothing, so no window is told of one).
fn holds(bytes: &[u8], told: usize) -> bool {
    bytes.last().is_none_or(|last| *last == b'\n') && bytes.iter().filter(|byte| **byte == b'\n').count() == told
}

/// `whole_of_file` for the folder that is given.
pub(super) fn whole_in(folder: &Path, name: &str, told: usize) -> Option<Vec<Detail>> {
    if !is_name(name) {
        return None;
    }
    let mut file = std::fs::File::open(folder.join(name)).ok()?;
    let seen = file.metadata().ok()?;
    // What stands at a name that `file_away` made is a file; a folder or a pipe there is nothing that a window reads.
    if !seen.is_file() {
        return None;
    }
    let length = seen.len();
    let rows = |lines: &[&str]| -> Vec<Detail> { lines.iter().map(|line| Detail::Output((*line).to_string())).collect() };
    if length <= READ_FIRST + READ_LAST {
        let mut bytes = Vec::with_capacity(length as usize);
        file.read_to_end(&mut bytes).ok()?;
        // Read through, the file is counted line by line: it holds what the event said or it is not read (a file of 32 lines is no file of 3,000).
        if !holds(&bytes, told) {
            return None;
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= WINDOW {
            return Some(rows(&lines));
        }
        let mut whole = rows(&lines[..FIRST]);
        whole.push(Detail::Left(lines.len() - FIRST - LAST));
        whole.extend(rows(&lines[lines.len() - LAST..]));
        return Some(whole);
    }
    // A file that is longer is read at its two ends, each as far as it is wanted, and what lies between is counted by what the event told: it is never read through here, for this read is
    // made on the thread of the window and a file may be as long as the program kept (`MOST_BYTES`). What lies between is read when the person asks for it (`Ask::read`, on a thread of
    // its own), and a file that holds less than was told is found out there.
    let mut head = Vec::new();
    file.by_ref().take(READ_FIRST).read_to_end(&mut head).ok()?;
    // The last line of that part may be a part of a line: it goes, and a part that holds no line at all gives none.
    let head = head.iter().rposition(|byte| *byte == b'\n').map_or(&head[..0], |end| &head[..=end]);
    let head = String::from_utf8_lossy(head);
    let first: Vec<&str> = head.lines().take(FIRST).collect();
    file.seek(SeekFrom::Start(length - READ_LAST)).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    // A file whose last line is cut is not whole (and its last lines are not what the program filed).
    if tail.last() != Some(&b'\n') {
        return None;
    }
    // Its first line is the end of one that began before it: it goes.
    let tail = tail.iter().position(|byte| *byte == b'\n').map_or(&tail[..0], |start| &tail[start + 1..]);
    let tail = String::from_utf8_lossy(tail);
    let last_lines: Vec<&str> = tail.lines().collect();
    let last = &last_lines[last_lines.len().saturating_sub(LAST)..];
    if told < first.len() + last.len() {
        return None;
    }
    let mut whole = rows(&first);
    let between = told - first.len() - last.len();
    if between > 0 {
        whole.push(Detail::Left(between));
    }
    whole.extend(rows(last));
    Some(whole)
}

/// Whether a card that sets `shown` may be given `read` in its place: the lines that `read` sets are no fewer than the lines that `shown` sets. What a window is told of a call
/// (`Event::Output`) is a part of what its file holds, so a file that gives less than the part is not the file of this call, and the lines that the card has are not let go of for it.
pub(super) fn keeps_the_lines(shown: &[Detail], read: &[Detail]) -> bool {
    super::count_lines(read).0 >= super::count_lines(shown).0
}

/// How many of the lines that a card leaves out one press of the way to them reads, and the most that a card is given of them in all, so that what a card sets is never more than twice
/// `WINDOW` rows. A rest of no more than a page and a half is read with the page (the middle of an output of three thousand lines is one press, and no stray line is a press of its own), and a
/// card that has been given all that it can hold is offered no more.
pub(crate) const MIDDLE_PAGE: usize = 1000;
pub(crate) const MIDDLE_MOST: usize = WINDOW;
/// The most bytes that a line of a file made here has, with its break (a line is cut at 160 characters where it is told, and the address of a picture at 4,096 bytes), and the most that one read
/// keeps: a file that is not what was made, with a line that never ends, is given up and not read to its end, and a page that comes to the second is the lines that were read, which are fewer.
const MOST_LINE_BYTES: u64 = 64 * 1024;
const MOST_PAGE_BYTES: usize = 4 * 1024 * 1024;

/// `count` lines of the file `name` from the line `from` on (the first line is 0), as the rows of a card. None for a name that `file_away` did not make, a file that is not here or cannot be
/// read, one that ends before the last of the lines or inside one, and one that has a line longer than a file made here has. Where `after` is given the lines are the last that a card leaves
/// out, and the lines that follow them are counted: they are as many as `after` and the file ends with a break, or it is not the file that the event named (a file that is cut or has grown is
/// found out when it is first read through, and not before). What is read is never more than `MOST_PAGE_BYTES`: a read that comes to it gives the lines that it has.
pub(super) fn read_lines_in(folder: &Path, name: &str, from: usize, count: usize, after: Option<usize>) -> Option<Vec<Detail>> {
    if !is_name(name) || count == 0 {
        return None;
    }
    let file = std::fs::File::open(folder.join(name)).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut line = Vec::new();
    let mut rows = Vec::with_capacity(count.min(MIDDLE_PAGE));
    let mut bytes = 0usize;
    for at in 0..from.checked_add(count)? {
        line.clear();
        // A line is read to its break and no further than a line of this kind goes.
        let read = (&mut reader).take(MOST_LINE_BYTES).read_until(b'\n', &mut line).ok()?;
        if read == 0 || line.last() != Some(&b'\n') {
            return None;
        }
        if at < from {
            continue;
        }
        bytes += line.len();
        if bytes > MOST_PAGE_BYTES {
            break;
        }
        // A carriage return before the break is a part of it, as `lines` takes it.
        let end = if line.len() > 1 && line[line.len() - 2] == b'\r' { line.len() - 2 } else { line.len() - 1 };
        rows.push(Detail::Output(String::from_utf8_lossy(&line[..end]).into_owned()));
    }
    if let Some(after) = after
        && rows.len() == count
    {
        // Nothing but the lines that the card sets at its end may follow, and they end with a break: as many breaks as `after`, in no more bytes than a file that is read at its ends holds.
        let mut rest = reader.take(READ_FIRST + READ_LAST + 1);
        let (mut breaks, mut ends) = (0usize, true);
        loop {
            let chunk = rest.fill_buf().ok()?;
            if chunk.is_empty() {
                break;
            }
            breaks += chunk.iter().filter(|byte| **byte == b'\n').count();
            ends = chunk.last() == Some(&b'\n');
            let used = chunk.len();
            rest.consume(used);
        }
        if breaks != after || !ends || rest.limit() == 0 {
            return None;
        }
    }
    Some(rows)
}

/// Where the lines that a card leaves out are, and how far the card has been given them. `ChatLog::filed` keeps one for each call whose rows were read from its file and whose card has a
/// row for the lines left out between its first lines and its last: `item` is the call's place among the items, `at` is where that row stands among the card's rows (which is also how many lines
/// come before it) and `left` how many lines it stands for, `given` how many of the lines that it has stood for are in the card, in their places, and `lost` that a read found the file other
/// than it was. Where a read is put into a card (`spread`) all of it is looked at again, so that a result that comes after the card has changed finds the card as it was asked about, or is let go of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    item: usize,
    name: String,
    told: usize,
    at: usize,
    left: usize,
    given: usize,
    lost: bool,
}

impl Place {
    /// The place of the row of the lines left out in `rows`, which are what `whole_in` gave for the file `name` of `told` lines, for the call that is the item `item`; None where they have
    /// none (every line is a row).
    pub(super) fn of(item: usize, name: &str, told: usize, rows: &[Detail]) -> Option<Place> {
        let at = rows.iter().position(|row| matches!(row, Detail::Left(_)))?;
        let Detail::Left(left) = rows[at] else { return None };
        (at.checked_add(left)? <= told).then(|| Place { item, name: name.to_string(), told, at, left, given: 0, lost: false })
    }

    /// The call's place among the items of the Thread, when this was made: a card that is not there has no use for it.
    pub(crate) fn item(&self) -> usize {
        self.item
    }

    /// How many lines the next press reads: a page, or what is left where that is no more than a page and a half, and no more than the card may still be given. None where nothing is left,
    /// where the card has all that it can hold, and where a read found the file other than it was.
    pub(crate) fn page(&self) -> usize {
        if self.lost {
            return 0;
        }
        let page = if self.left <= MIDDLE_PAGE + MIDDLE_PAGE / 2 { self.left } else { MIDDLE_PAGE };
        page.min(MIDDLE_MOST.saturating_sub(self.given))
    }

    /// How many of the lines that the card left out it has been given.
    pub(crate) fn given(&self) -> usize {
        self.given
    }

    /// Whether a read found that the file is not what it was (it is gone, it is cut or it was changed): the lines are not asked for again, and the card says so.
    pub(crate) fn lost(&self) -> bool {
        self.lost
    }

    /// What a press reads, where there is something to read.
    pub(crate) fn ask(&self) -> Option<Ask> {
        let count = self.page();
        (count > 0).then(|| Ask { place: self.clone(), count })
    }

    /// What a read gave, put where it belongs: in the place of the row of the lines left out among `whole`, before what that row still stands for. True where the card changed, which is also
    /// where a read gave nothing or more than was asked, and the place is marked as lost: the card is as it was but for the words that say so. False, and nothing touched, where this is not the place
    /// that `ask` was made of or the row is not where it was (a read that comes after the card changed, or a press that was answered twice).
    pub(super) fn spread(&mut self, ask: &Ask, whole: &mut Vec<Detail>, read: Option<Vec<Detail>>) -> bool {
        if *self != ask.place || whole.get(self.at) != Some(&Detail::Left(self.left)) {
            return false;
        }
        let Some(rows) = read.filter(|rows| !rows.is_empty() && rows.len() <= ask.count) else {
            self.lost = true;
            return true;
        };
        let taken = rows.len();
        let rest = self.left - taken;
        let mut put = rows;
        if rest > 0 {
            put.push(Detail::Left(rest));
        }
        whole.splice(self.at..=self.at, put).for_each(drop);
        self.at += taken;
        self.left = rest;
        self.given += taken;
        true
    }
}

/// One press of the way to the next lines: the place as it was then, and how many lines of the gap to read. It is read on a thread of its own (`read`) and put into the card with the place that it
/// was asked of (`Place::spread`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    place: Place,
    count: usize,
}

impl Ask {
    /// The lines, read from the file in the folder of the files (`read_lines_in`): None where it is not the file that the card was told of.
    pub(crate) fn read(&self) -> Option<Vec<Detail>> {
        self.read_in(&folder())
    }

    /// `read` for the folder that is given.
    pub(super) fn read_in(&self, folder: &Path) -> Option<Vec<Detail>> {
        let place = &self.place;
        // The last lines that the card leaves out are followed by the lines that it sets at its end: they are counted, so that a file that was cut or has grown is found out here.
        let after = (self.count == place.left).then(|| place.told - place.at - place.left);
        read_lines_in(folder, &place.name, place.at, self.count, after)
    }
}

/// Takes the files that are too old, and then the oldest while the folder holds too much, out of the folder, and the pieces that a crash left (`sweep_to`). Looked for once in each process
/// for a folder, at the first file that is made in it: the files that a Thread is told again with are there already and make no look, and a folder is never looked through for each of them.
fn sweep_once(folder: &Path) {
    static SWEPT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    if SWEPT.lock().unwrap_or_else(PoisonError::into_inner).insert(folder.to_path_buf()) {
        sweep(folder, SystemTime::now());
    }
}

/// The sweep of `sweep_once`, for a folder and a time that a test chooses.
pub(super) fn sweep(folder: &Path, now: SystemTime) {
    sweep_to(folder, now, MOST_BYTES);
}

/// The sweep with the size that the folder may hold: the files are kept from the newest on until they come to `most` bytes, and the rest go with those that are too old. The one look at the
/// folder also takes away the pieces that writers that are gone left of any file of it (`atomic_file::is_dead_piece`), which no write looks for any more.
pub(super) fn sweep_to(folder: &Path, now: SystemTime, most: u64) {
    #[cfg(test)]
    crate::atomic_file::kit::note_look();
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if is_name(&name) {
            if let Ok(seen) = entry.metadata()
                && let Ok(modified) = seen.modified()
            {
                files.push((modified, seen.len(), entry.path()));
            }
        } else if crate::atomic_file::is_dead_piece(&name, is_name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    let mut held = 0u64;
    for (time, size, path) in files {
        held = held.saturating_add(size);
        if held > most || now.duration_since(time).is_ok_and(|age| age > KEPT_FOR) {
            let _ = std::fs::remove_file(path);
        }
    }
}
