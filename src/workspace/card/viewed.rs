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
// The window's parts that use all of this are the next commits of the same task; until they are there it is used by its tests only.
#![allow(dead_code)]

use crate::config::{viewed_name_fits, viewed_weight, ViewedTick, VIEWED_MOST, VIEWED_MOST_BYTES, VIEWED_MOST_NAME};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The most ticks that are kept, of all folders together; past it the oldest go first. A tick is about a hundred bytes of the layout.
/// The layout's own reader holds to the same number (`config::viewed_ticks`), so what a window keeps is what the file had.
pub(in crate::workspace) const MOST_TICKS: usize = VIEWED_MOST;

/// The most ticks of one file: its change as it stands in each part of the list that it can be read in (what is staged, what is not
/// yet, what differs from the base) and one that is out of date. Past it the oldest of that file go first, so a file that is read
/// again after every edit of an agent does not fill the record with what it was.
pub(in crate::workspace) const MOST_PER_FILE: usize = 4;

/// The longest folder or path that is kept, in bytes: see `config::viewed_name_fits`, which also says what else is not a name.
pub(in crate::workspace) const MOST_PATH: usize = VIEWED_MOST_NAME;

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

    pub(in crate::workspace) fn is_empty(&self) -> bool {
        self.ticks.is_empty()
    }

    /// Whether the file of this folder is viewed as its change stands now (`print`).
    pub(in crate::workspace) fn is_viewed(&self, folder: &str, path: &str, print: Print) -> bool {
        self.index.get(folder).and_then(|files| files.get(path)).is_some_and(|prints| prints.contains(&print))
    }

    /// Whether the file has been ticked at all, whatever its change was: a file that is not viewed now and has been is a file that
    /// changed since, which is told once to the person (`Changed since you viewed it`).
    pub(in crate::workspace) fn has_file(&self, folder: &str, path: &str) -> bool {
        self.index.get(folder).is_some_and(|files| files.contains_key(path))
    }

    /// The file's change that was read is viewed. The newest of the ticks of the file. A folder or a path that cannot be kept (empty,
    /// or longer than `MOST_PATH` bytes) is no tick, and that is said by the answer.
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

    /// The file's change is not viewed any more: that tick and no other of the file (what it was before is out of date in the record
    /// and is nothing to take back). Whether there was one.
    pub(in crate::workspace) fn unmark(&mut self, folder: &str, path: &str, print: Print) -> bool {
        let before = self.ticks.len();
        self.ticks.retain(|tick| !(tick.folder == folder && tick.path == path && tick.print == print));
        let gone = self.ticks.len() != before;
        if gone {
            *self = Viewed::of(std::mem::take(&mut self.ticks));
        }
        gone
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

    /// How many of the files, in the order they are listed, are viewed: each is a path and the print of its change as it stands (none
    /// where that is not read yet, which is not viewed).
    pub(in crate::workspace) fn count(&self, folder: &str, files: &[(&str, Option<Print>)]) -> usize {
        files.iter().filter(|(path, print)| print.is_some_and(|print| self.is_viewed(folder, path, print))).count()
    }

    /// The place, in the order the files are listed, of the first one after `from` that is not viewed, going on from the end to the start
    /// of the list and coming round to `from` itself last (the one file that is left is where it stands). None where all are viewed and
    /// where nothing is listed. `from` is the file that is open or picked, none when there is none: the walk then begins at the first.
    pub(in crate::workspace) fn next_unviewed(&self, folder: &str, files: &[(&str, Option<Print>)], from: Option<usize>) -> Option<usize> {
        let total = files.len();
        // A place past the end (the list shrank while the keyboard was in it) is the end: the walk goes on from the start.
        let start = match from {
            Some(at) if at < total => at + 1,
            _ => 0,
        };
        (0..total).map(|step| (start + step) % total).find(|&at| {
            let (path, print) = files[at];
            !print.is_some_and(|print| self.is_viewed(folder, path, print))
        })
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

#[cfg(test)]
mod tests {
    use super::*;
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
    fn one_tick_is_taken_back_and_the_rest_of_the_file_stays() {
        let mut viewed = Viewed::default();
        viewed.mark("/p", "a.rs", print(1));
        viewed.mark("/p", "a.rs", print(2));
        assert!(viewed.unmark("/p", "a.rs", print(1)));
        assert!(!viewed.is_viewed("/p", "a.rs", print(1)) && viewed.is_viewed("/p", "a.rs", print(2)));
        assert!(!viewed.unmark("/p", "a.rs", print(1)), "a tick that is not there is not taken back");
        assert!(viewed.unmark("/p", "a.rs", print(2)));
        assert!(!viewed.has_file("/p", "a.rs") && viewed.is_empty());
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
    fn the_count_and_the_walk_go_by_the_order_the_files_are_listed_in() {
        let mut viewed = Viewed::default();
        viewed.mark_all("/p", [("b.rs", print(2)), ("d.rs", print(4))]);
        let files = [("a.rs", Some(print(1))), ("b.rs", Some(print(2))), ("c.rs", Some(print(3))), ("d.rs", Some(print(4))), ("e.rs", None)];
        assert_eq!(viewed.count("/p", &files), 2, "a file whose change is not read yet is not viewed");
        // From nothing, the first that is not viewed; from a file, the next after it; at the end, round to the start.
        assert_eq!(viewed.next_unviewed("/p", &files, None), Some(0));
        assert_eq!(viewed.next_unviewed("/p", &files, Some(0)), Some(2));
        assert_eq!(viewed.next_unviewed("/p", &files, Some(2)), Some(4));
        assert_eq!(viewed.next_unviewed("/p", &files, Some(4)), Some(0), "it goes round");
        assert_eq!(viewed.next_unviewed("/p", &files, Some(1)), Some(2), "from a file that is viewed too");
        // The one that is left is where it stands: nothing else is there to walk to.
        viewed.mark_all("/p", [("a.rs", print(1)), ("c.rs", print(3))]);
        assert_eq!(viewed.next_unviewed("/p", &files, Some(4)), Some(4));
        assert_eq!(viewed.next_unviewed("/p", &files, Some(0)), Some(4));
        // All viewed, or nothing listed: there is no next.
        let all = [("a.rs", Some(print(1))), ("b.rs", Some(print(2)))];
        assert_eq!(viewed.next_unviewed("/p", &all, Some(0)), None);
        assert_eq!(viewed.count("/p", &all), 2);
        assert_eq!(viewed.next_unviewed("/p", &[], None), None);
        assert_eq!(viewed.next_unviewed("/p", &[], Some(3)), None);
        // A place that is past the end (the list shrank under the keyboard) goes round to the start.
        assert_eq!(viewed.next_unviewed("/p", &files, Some(99)), Some(4));
        assert_eq!(viewed.next_unviewed("/p", &files, Some(usize::MAX)), Some(4));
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
}
