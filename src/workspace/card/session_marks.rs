//! What the person did to the list of sessions: a name, a pin, a hiding. Cursio keeps it, next to its other state, in
//! `session-marks.json` (private to the user, bounded), under the agent and the id the agent wrote. It is never written in a
//! folder of an agent, and nothing here deletes a session: hiding one only takes it out of the list.
//!
//! Two windows may write the file. A change is made on what the file says now and not on what the window read a while ago
//! (`edit`: read, change one session, write through a temporary file, rename), so a pin made in one window and a name made in
//! the other both stay, and two changes to the same session leave the one that was made last.
//!
//! A file with something in it that this build cannot read (a kind of mark that a newer build wrote, a hand edit) shows no marks,
//! but it is not thrown away by the next change: it is copied beside itself first (`keep_unread`), and when it cannot be, that
//! change is not written.

use crate::sessions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The name of the file in Cursio's state folder.
pub(super) const FILE: &str = "session-marks.json";
/// The most sessions that keep a mark: when there are more, the pinned ones stay, and of the others the oldest changes go.
const MOST: usize = 2000;
/// The longest a name is, in characters.
const NAME: usize = 120;
/// The most of the file that is read: a bigger file is not one of Cursio's.
const MOST_BYTES: u64 = 4 << 20;
/// How many copies of files that were not read the folder may hold (see `keep_unread`).
const COPIES: usize = 9;

/// What a session is kept under: its agent and the id the agent wrote (see `sessions::name_key`). An agent that is not one of
/// those that `sessions` knows is told by its own name, so that what an agent of the chat list said it had can be marked too.
pub(super) fn key_of(agent: &str, id: &str) -> String {
    match sessions::Product::named(agent) {
        Some(product) => sessions::name_key(product, id),
        None => format!("{}:{id}", agent.trim().to_ascii_lowercase()),
    }
}

/// Where the file is.
pub(super) fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// What was done to one session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Mark {
    /// What it is called here instead of what the agent calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Left out of the list (not deleted).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// When it was last changed, in milliseconds since 1970: of two changes to one session the later one stands.
    #[serde(default)]
    pub at: u64,
}

impl Mark {
    /// Nothing is left of it: it is not kept.
    fn is_plain(&self) -> bool {
        self.name.is_none() && !self.pinned && !self.hidden
    }
}

/// One change to one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Edit {
    /// A name; none gives back what the agent calls it.
    Name(Option<String>),
    Pin(bool),
    Hide(bool),
}

/// What the file says, by the key of each session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Marks {
    #[serde(default)]
    marks: BTreeMap<String, Mark>,
}

impl Marks {
    pub fn get(&self, key: &str) -> Option<&Mark> {
        self.marks.get(key)
    }

    pub fn name(&self, key: &str) -> Option<&str> {
        self.marks.get(key).and_then(|mark| mark.name.as_deref())
    }

    pub fn pinned(&self, key: &str) -> bool {
        self.marks.get(key).is_some_and(|mark| mark.pinned)
    }

    pub fn hidden(&self, key: &str) -> bool {
        self.marks.get(key).is_some_and(|mark| mark.hidden)
    }

    /// How many sessions carry a mark.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.marks.len()
    }

    /// Makes one change, as of `now` (milliseconds since 1970). A session that is left with nothing is forgotten.
    pub fn apply(&mut self, key: &str, edit: &Edit, now: u64) {
        let mut mark = self.marks.remove(key).unwrap_or_default();
        match edit {
            Edit::Name(name) => mark.name = name.as_deref().and_then(clean_name),
            Edit::Pin(pinned) => mark.pinned = *pinned,
            Edit::Hide(hidden) => mark.hidden = *hidden,
        }
        mark.at = now;
        if !mark.is_plain() {
            self.marks.insert(key.to_string(), mark);
        }
        self.bound();
    }

    /// Takes the names that an older Cursio kept with its layout (see `State::session_names`), for the sessions that have no
    /// mark yet. Whether anything was taken.
    pub fn import_names(&mut self, names: &BTreeMap<String, String>) -> bool {
        let mut taken = false;
        for (key, name) in names {
            if self.marks.contains_key(key) {
                continue;
            }
            if let Some(name) = clean_name(name) {
                // At 0: any change made since is later than this.
                self.marks.insert(key.clone(), Mark { name: Some(name), ..Mark::default() });
                taken = true;
            }
        }
        if taken {
            self.bound();
        }
        taken
    }

    /// Keeps to `MOST`: the pinned ones stay, and the ones changed longest ago go first.
    fn bound(&mut self) {
        if self.marks.len() <= MOST {
            return;
        }
        let mut order: Vec<(bool, u64, String)> =
            self.marks.iter().map(|(key, mark)| (mark.pinned, mark.at, key.clone())).collect();
        order.sort();
        for (_, _, key) in order.into_iter().take(self.marks.len() - MOST) {
            self.marks.remove(&key);
        }
    }
}

/// A name as it is kept: one line, no control characters, not longer than `NAME`; nothing when nothing is left of it.
pub(super) fn clean_name(text: &str) -> Option<String> {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() { None } else { Some(line.chars().take(NAME).collect()) }
}

/// What came of reading the file.
enum Found {
    /// There is no file, or nothing is in it: there is nothing to lose by writing it.
    Nothing,
    Marks(Marks),
    /// There is a file with something in it that was not read: too big, not text, not JSON, or a kind of mark that a newer
    /// build wrote and this one does not know.
    Unread,
}

impl Found {
    /// The marks it shows: none for a file that was not read.
    fn marks(self) -> Marks {
        match self {
            Found::Marks(marks) => marks,
            Found::Nothing | Found::Unread => Marks::default(),
        }
    }
}

fn read(path: &Path) -> Found {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
        Err(_) => return Found::Unread,
    };
    let mut text = String::new();
    if file.take(MOST_BYTES + 1).read_to_string(&mut text).is_err() || text.len() as u64 > MOST_BYTES {
        return Found::Unread;
    }
    if text.trim().is_empty() {
        return Found::Nothing;
    }
    serde_json::from_str(&text).map_or(Found::Unread, Found::Marks)
}

/// What the file says now. A file that is missing, too big or not read is no marks at all: the list is as the agents have it.
/// The window reads it through `edit` and `import`, which also know whether it was read; the tests read it through this.
#[cfg(test)]
pub(super) fn load(path: &Path) -> Marks {
    read(path).marks()
}

/// The way to a file that only the user can use, which is the way of the file of marks, of its temporary file and of its copies.
fn private_file() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

/// Puts a copy of a file that was not read beside it before a change is written over it, for the names and pins that are in it
/// are the person's: `session-marks.json.bad`, and for another file that is not read after that `.bad.1`, `.bad.2` and on, up
/// to `COPIES`. A copy is never written over another, and at most `MOST_BYTES` are copied. The path of the copy.
fn keep_unread(path: &Path) -> std::io::Result<PathBuf> {
    use std::io::Read;
    for n in 0..COPIES {
        let copy = path.with_extension(if n == 0 { "json.bad".to_string() } else { format!("json.bad.{n}") });
        let made = std::fs::File::open(path).and_then(|from| {
            let mut to = private_file().create_new(true).open(&copy)?;
            std::io::copy(&mut from.take(MOST_BYTES), &mut to).inspect_err(|_| {
                let _ = std::fs::remove_file(&copy);
            })
        });
        match made {
            Ok(_) => return Ok(copy),
            Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(why) => return Err(why),
        }
    }
    Err(std::io::Error::other(format!("{COPIES} copies of files that were not read are in the folder already: move them away")))
}

/// What is to be done before the file is written over: when it was not read, it is copied (and standard error says where), and
/// when it cannot be copied the change is not written.
fn keep_before_writing(path: &Path, unread: bool) -> std::io::Result<()> {
    if !unread {
        return Ok(());
    }
    let copy = keep_unread(path)?;
    eprintln!("cursio: {} was not read, so it is kept as {} and written new", path.display(), copy.display());
    Ok(())
}

/// Writes through a temporary file of its own, so that a crash does not leave half a file and two windows do not write one
/// temporary file, and the file is the user's alone (mode 0600).
fn save(path: &Path, marks: &Marks) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(marks).map_err(std::io::Error::other)?;
    let temporary = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = private_file().create(true).truncate(true).open(&temporary).and_then(|mut file| file.write_all(text.as_bytes()));
    if let Err(why) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(why);
    }
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

/// Makes one change to what the file says now, and writes it: the marks as they are after it. A file that was not read is
/// copied first (see `keep_unread`); when it cannot be kept, nothing is written and `None` is returned so the caller keeps
/// the marks it already has in memory.
pub(super) fn edit(path: &Path, key: &str, edit: &Edit, now: u64) -> (Option<Marks>, std::io::Result<()>) {
    let found = read(path);
    if let Err(why) = keep_before_writing(path, matches!(found, Found::Unread)) {
        return (None, Err(why));
    }
    let mut marks = found.marks();
    marks.apply(key, edit, now);
    let saved = save(path, &marks);
    (Some(marks), saved)
}

/// Takes in what an older layout kept (see `Marks::import_names`), and writes the file when anything came of it. The marks
/// as they are, and whether what was in the layout is now safe in the file (nothing to take is safe as well).
pub(super) fn import(path: &Path, names: &BTreeMap<String, String>) -> (Marks, bool) {
    let found = read(path);
    let unread = matches!(found, Found::Unread);
    let mut marks = found.marks();
    if names.is_empty() || !marks.import_names(names) {
        return (marks, true);
    }
    let saved = keep_before_writing(path, unread).and_then(|()| save(path, &marks)).is_ok();
    (marks, saved)
}

/// Now, in milliseconds since 1970.
pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-marks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_session_is_kept_under_its_agent_and_its_id_and_an_agent_that_is_not_known_by_its_own_name() {
        assert_eq!(key_of("Claude Code", "abc"), "claude:abc");
        assert_eq!(key_of("Codex", "x1"), "codex:x1");
        assert_eq!(key_of("Cursor Agent", "7"), "cursor-agent:7");
        assert_eq!(key_of(" Some Agent ", "7"), "some agent:7");
    }

    #[test]
    fn a_change_is_one_thing_and_a_session_with_nothing_left_is_forgotten() {
        let mut marks = Marks::default();
        marks.apply("claude:a", &Edit::Pin(true), 10);
        marks.apply("claude:a", &Edit::Name(Some("  The parser \n rewrite ".into())), 20);
        assert_eq!(marks.name("claude:a"), Some("The parser rewrite"));
        assert!(marks.pinned("claude:a"));
        assert_eq!(marks.get("claude:a").unwrap().at, 20);
        marks.apply("claude:a", &Edit::Hide(true), 30);
        assert!(marks.hidden("claude:a") && marks.pinned("claude:a"));
        // A name with nothing in it gives the agent's own back; nothing marked is nothing kept.
        marks.apply("claude:a", &Edit::Name(Some("   ".into())), 40);
        assert_eq!(marks.name("claude:a"), None);
        marks.apply("claude:a", &Edit::Pin(false), 50);
        marks.apply("claude:a", &Edit::Hide(false), 60);
        assert_eq!(marks.len(), 0);
        assert!(marks.get("claude:a").is_none());
    }

    #[test]
    fn a_name_has_one_line_of_no_more_than_the_most_and_none_that_is_empty() {
        assert_eq!(clean_name("a\tb\u{7}c"), Some("a b c".to_string()));
        assert_eq!(clean_name("  \n "), None);
        assert_eq!(clean_name(&"x".repeat(500)).unwrap().chars().count(), NAME);
    }

    #[test]
    fn the_names_an_older_layout_kept_are_taken_for_the_sessions_that_have_none_and_only_once() {
        let mut marks = Marks::default();
        marks.apply("claude:b", &Edit::Name(Some("Mine now".into())), 5);
        let names: BTreeMap<String, String> =
            [("claude:a".to_string(), "Old name".to_string()), ("claude:b".to_string(), "Older".to_string()), ("codex:c".to_string(), "  ".to_string())]
                .into();
        assert!(marks.import_names(&names));
        assert_eq!(marks.name("claude:a"), Some("Old name"));
        assert_eq!(marks.name("claude:b"), Some("Mine now"));
        assert_eq!(marks.name("codex:c"), None);
        assert!(!marks.import_names(&names), "a second time there is nothing to take");
    }

    #[test]
    fn when_there_are_too_many_the_pinned_stay_and_the_oldest_changes_go() {
        let mut marks = Marks::default();
        marks.apply("a:pinned", &Edit::Pin(true), 1);
        for i in 0..MOST + 5 {
            marks.apply(&format!("a:{i}"), &Edit::Hide(true), 100 + i as u64);
        }
        assert_eq!(marks.len(), MOST);
        assert!(marks.pinned("a:pinned"), "the oldest change is a pin, which stays");
        assert!(!marks.hidden("a:0") && !marks.hidden("a:4"), "the oldest of the others went");
        assert!(marks.hidden(&format!("a:{}", MOST + 4)));
    }

    #[test]
    fn what_is_written_is_read_back_and_the_file_is_the_users_alone() {
        let dir = folder("roundtrip");
        let file = dir.join(FILE);
        assert_eq!(load(&file), Marks::default(), "no file is no marks");
        let (marks, saved) = edit(&file, "claude:a", &Edit::Name(Some("Parser".into())), 7);
        saved.unwrap();
        let marks = marks.unwrap();
        assert_eq!(load(&file), marks);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // No temporary file is left beside it.
        let left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, [FILE.to_string()]);
        // What is not JSON, or not ours, is no marks to show; the next change is written, after the file has been kept.
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(load(&file), Marks::default());
        edit(&file, "codex:b", &Edit::Pin(true), 9).1.unwrap();
        assert!(load(&file).pinned("codex:b"));
        assert_eq!(std::fs::read_to_string(bad(&file, 0)).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The copy of a file that was not read: the first is `.bad`, the next ones `.bad.1` and on.
    fn bad(file: &Path, n: usize) -> PathBuf {
        file.with_extension(if n == 0 { "json.bad".to_string() } else { format!("json.bad.{n}") })
    }

    /// A file that was well written and whose end is cut off: what a build that writes another kind of mark, a hand edit or a
    /// crash of the disk leaves.
    const CUT_OFF: &str =
        "{\n  \"marks\": {\n    \"claude:a\": { \"name\": \"Parser\", \"pinned\": true, \"at\": 1 },\n    \"claude:b\": { \"name\": \"Tests\", \"at\": 2 }\n  ";

    #[test]
    fn a_file_that_is_not_read_is_kept_as_it_was_before_a_change_is_written_over_it() {
        let dir = folder("unread");
        let file = dir.join(FILE);
        std::fs::write(&file, CUT_OFF).unwrap();
        assert_eq!(load(&file), Marks::default(), "what cannot be read shows no marks");
        let (marks, saved) = edit(&file, "codex:c", &Edit::Pin(true), 9);
        saved.unwrap();
        let marks = marks.unwrap();
        assert!(marks.pinned("codex:c"));
        assert_eq!(std::fs::read_to_string(bad(&file, 0)).unwrap(), CUT_OFF, "the names and pins that were in it are in the copy");
        assert_eq!(load(&file), marks, "the file itself is the new one");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(bad(&file, 0)).unwrap().permissions().mode() & 0o777, 0o600, "the copy is the user's alone");
        }
        // The file is read now, so the next change makes no other copy.
        edit(&file, "codex:d", &Edit::Hide(true), 10).1.unwrap();
        assert!(!bad(&file, 1).exists());
        // A second file that is not read does not take the place of the first copy.
        std::fs::write(&file, "[1, 2").unwrap();
        edit(&file, "codex:e", &Edit::Pin(true), 11).1.unwrap();
        assert_eq!(std::fs::read_to_string(bad(&file, 0)).unwrap(), CUT_OFF);
        assert_eq!(std::fs::read_to_string(bad(&file, 1)).unwrap(), "[1, 2");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_with_nothing_in_it_or_none_is_not_kept() {
        let dir = folder("empty");
        let file = dir.join(FILE);
        edit(&file, "claude:a", &Edit::Pin(true), 1).1.unwrap();
        std::fs::write(&file, " \n").unwrap();
        edit(&file, "claude:b", &Edit::Pin(true), 2).1.unwrap();
        assert!(!bad(&file, 0).exists(), "a file that holds nothing has nothing to lose");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn when_a_file_that_is_not_read_cannot_be_kept_nothing_is_written_over_it() {
        let dir = folder("unkept");
        let file = dir.join(FILE);
        std::fs::write(&file, CUT_OFF).unwrap();
        // Nine places for the copies are taken by folders, which a copy cannot be made in.
        for n in 0..COPIES {
            std::fs::create_dir(bad(&file, n)).unwrap();
        }
        let (marks, saved) = edit(&file, "codex:c", &Edit::Pin(true), 9);
        assert!(saved.is_err(), "the change is not written");
        assert!(marks.is_none(), "and no defaulted marks are handed back when the file could not be kept");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), CUT_OFF, "what was there is still there");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_names_of_an_older_layout_do_not_take_the_place_of_a_file_that_is_not_read() {
        let dir = folder("import-unread");
        let file = dir.join(FILE);
        std::fs::write(&file, CUT_OFF).unwrap();
        let (_, safe) = import(&file, &BTreeMap::new());
        assert!(safe && !bad(&file, 0).exists() && std::fs::read_to_string(&file).unwrap() == CUT_OFF, "nothing to take: nothing is written, nothing is copied");
        let names: BTreeMap<String, String> = [("claude:z".to_string(), "Old".to_string())].into();
        let (marks, safe) = import(&file, &names);
        assert!(safe && marks.name("claude:z") == Some("Old"));
        assert_eq!(std::fs::read_to_string(bad(&file, 0)).unwrap(), CUT_OFF);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn two_windows_that_write_the_file_keep_each_others_changes_and_the_later_one_stands_for_the_same_session() {
        let dir = folder("two");
        let file = dir.join(FILE);
        // Both read the file when it was empty; each then makes its change on what the file says at that time.
        let (window_a, window_b) = (load(&file), load(&file));
        assert_eq!((window_a.len(), window_b.len()), (0, 0));
        edit(&file, "claude:a", &Edit::Pin(true), 10).1.unwrap();
        edit(&file, "codex:b", &Edit::Hide(true), 11).1.unwrap();
        let after = load(&file);
        assert!(after.pinned("claude:a") && after.hidden("codex:b"), "both are there");
        // The same session named in both: the one that wrote last.
        edit(&file, "claude:a", &Edit::Name(Some("From A".into())), 12).1.unwrap();
        edit(&file, "claude:a", &Edit::Name(Some("From B".into())), 13).1.unwrap();
        let after = load(&file);
        assert_eq!(after.name("claude:a"), Some("From B"));
        assert!(after.pinned("claude:a"), "what the other change did not touch is kept");
        // A change that removes the last mark of a session removes it from the file, and the others stay.
        edit(&file, "codex:b", &Edit::Hide(false), 14).1.unwrap();
        let after = load(&file);
        assert!(after.get("codex:b").is_none() && after.pinned("claude:a"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_names_of_an_older_layout_are_written_once_and_say_whether_they_are_safe_in_the_file() {
        let dir = folder("import");
        let file = dir.join(FILE);
        let names: BTreeMap<String, String> = [("claude:a".to_string(), "Old".to_string())].into();
        let (marks, safe) = import(&file, &names);
        assert!(safe && marks.name("claude:a") == Some("Old"));
        assert_eq!(load(&file).name("claude:a"), Some("Old"));
        let (again, safe) = import(&file, &names);
        assert!(safe && again == marks);
        // A file that cannot be written says so, and what was meant for it is still in the marks.
        let nowhere = dir.join("not-a-folder");
        std::fs::write(&nowhere, "x").unwrap();
        let (marks, safe) = import(&nowhere.join(FILE), &names);
        assert!(!safe && marks.name("claude:a") == Some("Old"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unreadable_and_oversized_files_leave_existing_marks_and_bound_backup_size() {
        let dir = folder("mode000-and-oversized");
        let file = dir.join(FILE);
        let (caller_marks, saved) = edit(&file, "claude:kept", &Edit::Pin(true), 1);
        saved.unwrap();
        let mut caller_marks = caller_marks.unwrap();
        assert!(caller_marks.pinned("claude:kept"));

        #[cfg(unix)]
        if unsafe { libc::geteuid() } != 0 {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            let (edited, saved) = edit(&file, "codex:new", &Edit::Pin(true), 2);
            assert!(saved.is_err(), "an unreadable mode-000 file cannot be backed up or overwritten");
            assert!(edited.is_none(), "edit returns None when the unreadable file could not be kept");
            if let Some(edited) = edited {
                caller_marks = edited;
            }
            assert!(
                caller_marks.pinned("claude:kept") && !caller_marks.pinned("codex:new"),
                "a failed read/backup must not replace the caller's in-memory marks with a single-item map"
            );
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert!(load(&file).pinned("claude:kept"), "the file on disk was left untouched");
        }

        let big = vec![b'x'; (MOST_BYTES as usize) + 8192];
        std::fs::write(&file, &big).unwrap();
        let (edited, saved) = edit(&file, "codex:after", &Edit::Pin(true), 3);
        saved.unwrap();
        assert!(edited.is_some_and(|marks| marks.pinned("codex:after")));
        assert_eq!(
            std::fs::metadata(bad(&file, 0)).unwrap().len(),
            MOST_BYTES,
            "the backup copy of an oversized file must be bounded to MOST_BYTES"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
