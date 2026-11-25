//! What the person did to the list of sessions: a name, a pin, an archiving. Cursio keeps it, next to its other state, in
//! `session-marks.json` (private to the user, bounded), under the agent and the id the agent wrote. It is never written in a
//! folder of an agent, and nothing here deletes a session: archiving one only takes it out of the list, until its agent works
//! on it again (`Marks::standing`). The key of the file still says `hidden`, which is what an archived session was called when
//! the file was first written: the key, the file's name and its shape are the format on disk and do not change.
//!
//! Two windows may write the file. A change is made on what the file says now and not on what the window read a while ago
//! (`edit`: read, change one session, write through a temporary file, rename), so a pin made in one window and a name made in
//! the other both stay, and two changes to the same session leave the one that was made last.
//!
//! A file with something in it that this build cannot read (a kind of mark that a newer build wrote, a hand edit) shows no marks,
//! but it is not thrown away by the next change: it is copied beside itself first (`keep_before_writing`), and when it cannot be,
//! that change is not written.

use crate::sessions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The name of the file in Cursio's state folder.
pub(super) const FILE: &str = crate::config::SESSION_MARKS_FILE;
/// The most sessions that keep a mark: when there are more, the pinned ones stay, and of the others the oldest changes go.
const MOST: usize = 2000;
/// The longest a name is, in characters.
const NAME: usize = 120;
/// The most groups of the person's own: a list that needs more is not one that groups help to read.
const MOST_GROUPS: usize = 100;
/// The most of the file that is read: a bigger file is not one of Cursio's.
const MOST_BYTES: u64 = 4 << 20;
/// How many copies of files that were not read the folder may hold (see `keep_before_writing`).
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
    #[cfg(test)]
    if let Some(own) = TEST_FILE.with(|file| file.borrow().clone()) {
        return own;
    }
    crate::config::data_dir().join(FILE)
}

#[cfg(test)]
thread_local! {
    /// A file that the windows of this thread keep their marks in, in place of the one that every window of the process shares.
    static TEST_FILE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Puts the marks of the windows of the test thread in `file` (none: back in the shared one). The groups are one list for the whole file, not a mark for each
/// session under a key of its own, so a test that makes groups in the shared file puts a head in the list of every window that the process draws after it.
#[cfg(test)]
pub(super) fn use_file_in_tests(file: Option<PathBuf>) {
    TEST_FILE.with(|slot| *slot.borrow_mut() = file);
}

/// What was done to one session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Mark {
    /// What it is called here instead of what the agent calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Archived: left out of the list (not deleted). The key on disk is `hidden` still.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// When it was archived, in milliseconds since 1970; 0 when no time was kept (an entry that a build before this one wrote, or
    /// that one read and wrote again, which dropped the field). It is its own number and not `at`: `at` is the last change of any
    /// kind, and a rename or a pin of an archived session must not move the moment from which its agent's later work brings it back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hidden_at: u64,
    /// The group of the person's own that it is in (`Group::id`). The id of a group that is not there any more (another window took it away) is the same as none:
    /// `Marks::group_of` asks the groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// When it was last changed, in milliseconds since 1970: of two changes to one session the later one stands.
    #[serde(default)]
    pub at: u64,
    /// The words of the mark that this build has no place for: a newer build wrote them, and a change that this build writes puts them back where they were, so that a step
    /// back to this build and forward again does not cost what the newer one kept.
    #[serde(flatten, skip_serializing_if = "BTreeMap::is_empty")]
    later: BTreeMap<String, serde_json::Value>,
}

fn is_zero(number: &u64) -> bool {
    *number == 0
}

impl Mark {
    /// Nothing is left of it: it is not kept. A mark that holds a word of a newer build is something, whatever this build can say of it.
    fn is_plain(&self) -> bool {
        self.name.is_none() && !self.pinned && !self.hidden && self.group.is_none() && self.later.is_empty()
    }
}

/// A group of the person's own in the list of sessions: what it is called. The sessions in it are the ones whose mark says its id (`Mark::group`); the groups stand in the
/// order they were made, or moved to (`GroupEdit::Move`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Group {
    /// What it is kept under: made from the moment it was made, so that two windows that each make one do not make the same.
    pub id: String,
    pub name: String,
    /// The words of the group that this build has no place for (see `Mark::later`).
    #[serde(flatten, skip_serializing_if = "BTreeMap::is_empty")]
    later: BTreeMap<String, serde_json::Value>,
}

/// How a session stood in the fold at some moment: whether it was archived, and the moment that was done at (0 for none). It is what a
/// press of Archive changes and nothing else: the pin and the name are not part of it, so that putting it back (`Edit::Archiving`, the Undo
/// of the line that follows a press) leaves what the person did to those since. The two fields are read through `Marks::archiving` and
/// written through `Edit::Archiving` only. The default is the one of a session that was never put away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Archiving {
    hidden: bool,
    at: u64,
}

/// One change to one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Edit {
    /// A name; none gives back what the agent calls it.
    Name(Option<String>),
    Pin(bool),
    /// Archive it (true: its time is kept) or unarchive it (false: the time goes): the one change that both of them are.
    Archive(bool),
    /// Its archiving as it was (`Marks::archiving`), flag and time. Unarchiving alone would make a plain row of a session that had come back
    /// (`Standing::Back`) and was archived once more, which takes the mark of its coming back away: this gives it back with it.
    Archiving(Archiving),
    /// Put it in the group of this id, or in none. A group that is not there is none.
    Group(Option<String>),
}

/// One change to the groups themselves, made before the changes to sessions of the same write, so that a session can be put in a group that the write makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum GroupEdit {
    /// A new group, after the others. Nothing is made of a name with nothing in it, of an id that is there, or of one more than `MOST_GROUPS`.
    Make { id: String, name: String },
    /// A new name; a name with nothing in it leaves the old one, for a group has to be called something.
    Rename { id: String, name: String },
    /// The group goes, and every session that was in it is in none.
    Remove { id: String },
    /// The group stands one place up (`step` is -1) or down (1) among the groups.
    Move { id: String, step: isize },
}

/// Where a session stands in the list that the person keeps (`Marks::standing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// Not archived: a row of the list.
    Listed,
    /// Archived, and its agent has not worked on it since: out of the list, in the fold at its foot.
    Archived,
    /// Archived, and its agent has written to it since: a row of the list again, with a mark, until the person opens it or
    /// archives it again.
    Back,
}

impl Standing {
    /// Whether the session is in the fold at the foot of the list: what the menu of a row offers (Unarchive, where a row that is
    /// back, and in the list, offers Archive again), what the foot counts and what the list leaves out.
    pub fn in_the_fold(self) -> bool {
        self == Standing::Archived
    }
}

/// What the file says, by the key of each session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Marks {
    #[serde(default)]
    marks: BTreeMap<String, Mark>,
    /// The groups of the person's own, in the order they stand. Not written while there are none: a file is as it was before groups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    groups: Vec<Group>,
    /// The words of the file that this build has no place for (see `Mark::later`).
    #[serde(flatten, skip_serializing_if = "BTreeMap::is_empty")]
    later: BTreeMap<String, serde_json::Value>,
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

    /// The groups of the person's own, in the order they stand.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// Whether there are as many groups as there can be.
    pub fn groups_full(&self) -> bool {
        self.groups.len() >= MOST_GROUPS
    }

    /// The group that the session is in: none for a session in none, and for one whose group is not there any more.
    pub fn group_of(&self, key: &str) -> Option<&Group> {
        let id = self.marks.get(key)?.group.as_deref()?;
        self.groups.iter().find(|group| group.id == id)
    }

    /// Whether the person archived it and has not unarchived it, whether or not it is back in the list since (`standing`): what
    /// the menu says, Archive or Unarchive, and what opening it undoes.
    pub fn archived(&self, key: &str) -> bool {
        self.marks.get(key).is_some_and(|mark| mark.hidden)
    }

    /// How the session is archived now, to be put back by `Edit::Archiving`: what the line after a press of Archive keeps for its Undo.
    pub fn archiving(&self, key: &str) -> Archiving {
        self.marks.get(key).map_or_else(Archiving::default, |mark| Archiving { hidden: mark.hidden, at: mark.hidden_at })
    }

    /// Where a session stands, given when its agent last wrote to it (`at`; none when that is not known). An archived session
    /// comes back to the list when that is LATER than the time it was archived at: equal or earlier is the work that was there
    /// when it was put away. One with no time of its own to be told by never comes back by itself, and neither does an entry that
    /// has no archived time yet (`stamp_unstamped` gives it one at the first look).
    pub fn standing(&self, key: &str, at: Option<std::time::SystemTime>) -> Standing {
        let Some(mark) = self.marks.get(key).filter(|mark| mark.hidden) else {
            return Standing::Listed;
        };
        let worked_on = at.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX));
        if mark.hidden_at > 0 && worked_on > mark.hidden_at { Standing::Back } else { Standing::Archived }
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
            Edit::Archive(archive) => {
                mark.hidden = *archive;
                mark.hidden_at = if *archive { now } else { 0 };
            }
            Edit::Archiving(then) => {
                mark.hidden = then.hidden;
                mark.hidden_at = then.at;
            }
            Edit::Group(id) => mark.group = id.clone().filter(|id| self.groups.iter().any(|group| group.id == *id)),
        }
        mark.at = now;
        if !mark.is_plain() {
            self.marks.insert(key.to_string(), mark);
        }
        self.bound();
    }

    /// Makes one change to the groups, as of `now`: a group that is taken away takes its mark from every session that was in it, and a session left with nothing is
    /// forgotten.
    pub fn apply_group(&mut self, edit: &GroupEdit, now: u64) {
        match edit {
            GroupEdit::Make { id, name } => {
                let Some(name) = clean_name(name) else { return };
                if id.trim().is_empty() || self.groups_full() || self.groups.iter().any(|group| group.id == *id) {
                    return;
                }
                self.groups.push(Group { id: id.clone(), name, ..Group::default() });
            }
            GroupEdit::Rename { id, name } => {
                if let (Some(name), Some(group)) = (clean_name(name), self.groups.iter_mut().find(|group| group.id == *id)) {
                    group.name = name;
                }
            }
            GroupEdit::Remove { id } => {
                self.groups.retain(|group| group.id != *id);
                for mark in self.marks.values_mut().filter(|mark| mark.group.as_deref() == Some(id.as_str())) {
                    mark.group = None;
                    mark.at = now;
                }
                self.marks.retain(|_, mark| !mark.is_plain());
            }
            GroupEdit::Move { id, step } => {
                let Some(at) = self.groups.iter().position(|group| group.id == *id) else { return };
                let to = at as isize + step;
                if to >= 0 && (to as usize) < self.groups.len() {
                    self.groups.swap(at, to as usize);
                }
            }
        }
    }

    /// Gives `now` to each archived session that has no archived time: an entry that a build before this one wrote (it had the
    /// flag and no time), or that one read and wrote again. It is the time of the first look at it, so that a session that was put
    /// away a while ago does not come back at once for work that was there before anyone could tell. Whether any was given.
    pub fn stamp_unstamped(&mut self, now: u64) -> bool {
        let mut given = false;
        for mark in self.marks.values_mut().filter(|mark| mark.hidden && mark.hidden_at == 0) {
            mark.hidden_at = now;
            given = true;
        }
        given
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

    /// Keeps to `MOST`: the pinned ones and the ones in a group stay, and the ones changed longest ago go first.
    fn bound(&mut self) {
        if self.marks.len() <= MOST {
            return;
        }
        let mut order: Vec<(bool, u64, String)> =
            self.marks.iter().map(|(key, mark)| (mark.pinned || mark.group.is_some(), mark.at, key.clone())).collect();
        order.sort();
        for (_, _, key) in order.into_iter().take(self.marks.len() - MOST) {
            self.marks.remove(&key);
        }
    }

    /// The same marks without the words of a newer build in them (`Mark::later`): what is written when those would make a file that the next read refuses.
    fn without_later(&self) -> Marks {
        let mut plain = self.clone();
        plain.later.clear();
        plain.groups.iter_mut().for_each(|group| group.later.clear());
        plain.marks.values_mut().for_each(|mark| mark.later.clear());
        plain
    }
}

/// A name as it is kept: one line, no control characters, not longer than `NAME`; nothing when nothing is left of it.
pub(super) fn clean_name(text: &str) -> Option<String> {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() { None } else { Some(crate::graphemes::head(&line, NAME).to_string()) }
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
/// The window reads it through `edit_all` and `import`, which also know whether it was read; the tests read it through this.
#[cfg(test)]
pub(super) fn load(path: &Path) -> Marks {
    read(path).marks()
}

/// What is to be done before the file is written over: when it was not read, it is copied beside itself, for the names and pins that
/// are in it are the person's: `session-marks.json.bad`, and for another file that is not read after that `.bad.1`, `.bad.2` and on,
/// up to `COPIES`. A copy is never written over another, and at most `MOST_BYTES` are copied (`atomic_file::set_aside`, which says
/// where in the log). When it cannot be copied the change is not written.
fn keep_before_writing(path: &Path, unread: bool) -> std::io::Result<()> {
    if !unread {
        return Ok(());
    }
    crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Each { copies: COPIES, bytes: MOST_BYTES }).map(drop)
}

/// Writes through a temporary file of its own, so that a crash does not leave half a file and two windows do not write one
/// temporary file, and the file is the user's alone (mode 0600). A link at the path is written where it points: the file may be
/// the person's own in a repository of their dotfiles (`atomic_file`). It does not wait for the disk, and that is a decision (b38, not
/// done): it is written on the window's own thread, once for each press of a pin, an archive or a name in the Sessions card
/// (`mark_session`) and once when an older layout's names are taken in (`card_read_marks`), and a full flush there (tens of milliseconds
/// on a Mac) is a stall of the window. What a power cut can cost is the last mark.
fn save(path: &Path, marks: &Marks) -> std::io::Result<()> {
    let mut text = serde_json::to_string_pretty(marks).map_err(std::io::Error::other)?;
    // The words of a newer build go back into the file while it stays one that is read: the next read takes no more than `MOST_BYTES`, and the names and pins of the person
    // are worth more than what a newer build kept beside them.
    if text.len() as u64 > MOST_BYTES {
        text = serde_json::to_string_pretty(&marks.without_later()).map_err(std::io::Error::other)?;
    }
    crate::atomic_file::write_quick(path, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// Makes one change to what the file says now, and writes it: the marks as they are after it. A file that was not read is
/// copied first (see `keep_before_writing`); when it cannot be kept, nothing is written and `None` is returned so the caller keeps
/// the marks it already has in memory. The window goes through `edit_all`; the tests that make one change take this.
#[cfg(test)]
pub(super) fn edit(path: &Path, key: &str, edit: &Edit, now: u64) -> (Option<Marks>, std::io::Result<()>) {
    edit_many(path, &[(key.to_string(), edit.clone())], now)
}

/// Makes several changes, to one session or to many, to what the file says now, and writes the file ONCE: what `edit` says of one change goes for them all. The window goes
/// through `edit_all`; the tests that touch no group take this.
#[cfg(test)]
pub(super) fn edit_many(path: &Path, edits: &[(String, Edit)], now: u64) -> (Option<Marks>, std::io::Result<()>) {
    edit_all(path, &[], edits, now)
}

/// Makes changes to the groups of the person's own, first, and to the marks of sessions, to what the file says now, and writes the file ONCE: a press that puts a run of the list
/// away is one write of the marks, whole or not at all, and not one for each session, and a group that is made with a session put in it is one write too. What `edit` says of
/// one change goes for them all.
pub(super) fn edit_all(path: &Path, groups: &[GroupEdit], edits: &[(String, Edit)], now: u64) -> (Option<Marks>, std::io::Result<()>) {
    // Each window reads the file whole and writes it whole: the turn is taken for the length of that, so that the one that writes
    // second does not write over what the first changed (`install::hold`).
    let _held = crate::install::hold(path);
    let found = read(path);
    if let Err(why) = keep_before_writing(path, matches!(found, Found::Unread)) {
        return (None, Err(why));
    }
    let mut marks = found.marks();
    // What an older build left with no archived time is given one with this write: the file is not left to be stamped again.
    marks.stamp_unstamped(now);
    for group in groups {
        marks.apply_group(group, now);
    }
    for (key, edit) in edits {
        marks.apply(key, edit, now);
    }
    let saved = save(path, &marks);
    (Some(marks), saved)
}

/// Takes in what an older layout kept (see `Marks::import_names`) and gives the archived time that an older build did not keep
/// (`Marks::stamp_unstamped`, as of `now`), and writes the file when anything came of either. The marks as they are, and whether
/// what was in the layout is now safe in the file (nothing to take is safe as well).
pub(super) fn import(path: &Path, names: &BTreeMap<String, String>, now: u64) -> (Marks, bool) {
    let _held = crate::install::hold(path);
    let found = read(path);
    let unread = matches!(found, Found::Unread);
    let mut marks = found.marks();
    let taken = !names.is_empty() && marks.import_names(names);
    let stamped = marks.stamp_unstamped(now);
    if !taken && !stamped {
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
mod files_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod groups_tests;
#[cfg(test)]
mod restore_shapes_tests;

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
        marks.apply("claude:a", &Edit::Archive(true), 30);
        assert!(marks.archived("claude:a") && marks.pinned("claude:a"));
        // A name with nothing in it gives the agent's own back; nothing marked is nothing kept.
        marks.apply("claude:a", &Edit::Name(Some("   ".into())), 40);
        assert_eq!(marks.name("claude:a"), None);
        marks.apply("claude:a", &Edit::Pin(false), 50);
        marks.apply("claude:a", &Edit::Archive(false), 60);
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
            marks.apply(&format!("a:{i}"), &Edit::Archive(true), 100 + i as u64);
        }
        assert_eq!(marks.len(), MOST);
        assert!(marks.pinned("a:pinned"), "the oldest change is a pin, which stays");
        assert!(!marks.archived("a:0") && !marks.archived("a:4"), "the oldest of the others went");
        assert!(marks.archived(&format!("a:{}", MOST + 4)));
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
        edit(&file, "codex:d", &Edit::Archive(true), 10).1.unwrap();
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
        let (_, safe) = import(&file, &BTreeMap::new(), 100);
        assert!(safe && !bad(&file, 0).exists() && std::fs::read_to_string(&file).unwrap() == CUT_OFF, "nothing to take: nothing is written, nothing is copied");
        let names: BTreeMap<String, String> = [("claude:z".to_string(), "Old".to_string())].into();
        let (marks, safe) = import(&file, &names, 100);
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
        edit(&file, "codex:b", &Edit::Archive(true), 11).1.unwrap();
        let after = load(&file);
        assert!(after.pinned("claude:a") && after.archived("codex:b"), "both are there");
        // The same session named in both: the one that wrote last.
        edit(&file, "claude:a", &Edit::Name(Some("From A".into())), 12).1.unwrap();
        edit(&file, "claude:a", &Edit::Name(Some("From B".into())), 13).1.unwrap();
        let after = load(&file);
        assert_eq!(after.name("claude:a"), Some("From B"));
        assert!(after.pinned("claude:a"), "what the other change did not touch is kept");
        // A change that removes the last mark of a session removes it from the file, and the others stay.
        edit(&file, "codex:b", &Edit::Archive(false), 14).1.unwrap();
        let after = load(&file);
        assert!(after.get("codex:b").is_none() && after.pinned("claude:a"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_names_of_an_older_layout_are_written_once_and_say_whether_they_are_safe_in_the_file() {
        let dir = folder("import");
        let file = dir.join(FILE);
        let names: BTreeMap<String, String> = [("claude:a".to_string(), "Old".to_string())].into();
        let (marks, safe) = import(&file, &names, 100);
        assert!(safe && marks.name("claude:a") == Some("Old"));
        assert_eq!(load(&file).name("claude:a"), Some("Old"));
        let (again, safe) = import(&file, &names, 100);
        assert!(safe && again == marks);
        // A file that cannot be written says so, and what was meant for it is still in the marks.
        let nowhere = dir.join("not-a-folder");
        std::fs::write(&nowhere, "x").unwrap();
        let (marks, safe) = import(&nowhere.join(FILE), &names, 100);
        assert!(!safe && marks.name("claude:a") == Some("Old"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unreadable_and_oversized_files_leave_existing_marks_and_bound_backup_size() {
        let dir = folder("mode000-and-oversized");
        let file = dir.join(FILE);
        let (caller_marks, saved) = edit(&file, "claude:kept", &Edit::Pin(true), 1);
        saved.unwrap();
        // Only the part for a Unix (a file that its mode forbids to read) puts other marks here.
        #[cfg_attr(not(unix), allow(unused_mut))]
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

    // ---- archiving keeps its time, and its agent's later work brings the session back -----------------------------------------

    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// The time a session's agent last wrote to it, as the list is told, at `ms` milliseconds since 1970.
    fn worked_on(ms: u64) -> Option<SystemTime> {
        Some(UNIX_EPOCH + Duration::from_millis(ms))
    }

    /// What a build before this one wrote for sessions that were hidden: the flag and no time of its own.
    const OLD_FILE: &str = "{\n  \"marks\": {\n    \"claude:a\": { \"hidden\": true, \"at\": 5 },\n    \"codex:b\": { \"name\": \"Tests\", \"pinned\": true, \"hidden\": true, \"at\": 7 }\n  }\n}";

    #[test]
    fn archiving_keeps_the_time_it_was_done_at_and_unarchiving_takes_it_away() {
        let mut marks = Marks::default();
        marks.apply("claude:a", &Edit::Archive(true), 1_000);
        assert!(marks.archived("claude:a"));
        assert_eq!(marks.get("claude:a").unwrap().hidden_at, 1_000);
        // A pin and a name are changes, and the time of archiving is not moved by them: work that came after the archiving and
        // before the rename is still the work that brings it back.
        marks.apply("claude:a", &Edit::Pin(true), 5_000);
        marks.apply("claude:a", &Edit::Name(Some("Parser".into())), 6_000);
        let mark = marks.get("claude:a").unwrap();
        assert_eq!((mark.hidden_at, mark.at), (1_000, 6_000), "its own time, and the time of the last change of any kind");
        assert_eq!(marks.standing("claude:a", worked_on(2_000)), Standing::Back);
        // Archived again it is a new time; unarchived there is none, and what else was marked stays.
        marks.apply("claude:a", &Edit::Archive(true), 9_000);
        assert_eq!(marks.get("claude:a").unwrap().hidden_at, 9_000);
        marks.apply("claude:a", &Edit::Archive(false), 9_500);
        let mark = marks.get("claude:a").unwrap();
        assert!(!mark.hidden && mark.hidden_at == 0 && mark.pinned && mark.name.as_deref() == Some("Parser"));
        assert_eq!(marks.standing("claude:a", worked_on(99_000)), Standing::Listed);
    }

    #[test]
    fn an_archived_session_comes_back_when_its_agent_works_on_it_again() {
        let mut marks = Marks::default();
        marks.apply("claude:a", &Edit::Archive(true), 10_000);
        assert_eq!(marks.standing("claude:a", worked_on(9_999)), Standing::Archived, "earlier work was there when it was put away");
        assert_eq!(marks.standing("claude:a", worked_on(10_000)), Standing::Archived, "the same moment is the same work");
        assert_eq!(marks.standing("claude:a", worked_on(10_001)), Standing::Back, "later work brings it back");
        assert_eq!(marks.standing("claude:a", None), Standing::Archived, "with no time of its own to be told by it stays where it was put");
        assert_eq!(marks.standing("claude:other", worked_on(99_000)), Standing::Listed, "what was not archived is in the list");
        // Back, and archived once more: it is put away at the new time, and the work it had is behind it.
        marks.apply("claude:a", &Edit::Archive(true), 20_000);
        assert_eq!(marks.standing("claude:a", worked_on(10_001)), Standing::Archived);
        assert_eq!(marks.standing("claude:a", worked_on(20_001)), Standing::Back);
        // Opened, it is unarchived: a plain row.
        marks.apply("claude:a", &Edit::Archive(false), 30_000);
        assert_eq!(marks.standing("claude:a", worked_on(40_000)), Standing::Listed);
    }

    #[test]
    fn archiving_a_pinned_session_unpins_nothing() {
        let mut marks = Marks::default();
        marks.apply("claude:a", &Edit::Pin(true), 1_000);
        marks.apply("claude:a", &Edit::Archive(true), 2_000);
        assert!(marks.pinned("claude:a") && marks.archived("claude:a"));
        marks.apply("claude:a", &Edit::Archive(false), 3_000);
        assert!(marks.pinned("claude:a") && !marks.archived("claude:a"));
    }

    #[test]
    fn an_old_hidden_mark_does_not_come_back_at_once_and_is_given_its_time_where_it_is_first_seen() {
        let dir = folder("old-hidden");
        let file = dir.join(FILE);
        std::fs::write(&file, OLD_FILE).unwrap();
        // Read as it is, it says archived and has no time: the work an agent did a minute ago does not bring it back.
        let as_it_is = load(&file);
        assert_eq!(as_it_is.get("claude:a").unwrap().hidden_at, 0);
        assert_eq!(as_it_is.standing("claude:a", worked_on(60_000)), Standing::Archived);
        // The first load that sees it gives the time, and writes it down.
        let (marks, safe) = import(&file, &BTreeMap::new(), 50_000);
        assert!(safe);
        assert_eq!((marks.get("claude:a").unwrap().hidden_at, marks.get("codex:b").unwrap().hidden_at), (50_000, 50_000));
        assert_eq!(marks.get("claude:a").unwrap().at, 5, "it is no change of the person's: the time of the last one stays");
        assert_eq!(load(&file), marks, "it is in the file, so the next load gives no other");
        let (again, _) = import(&file, &BTreeMap::new(), 90_000);
        assert_eq!(again, marks);
        assert_eq!(again.standing("claude:a", worked_on(49_000)), Standing::Archived, "the work it had is not new");
        assert_eq!(again.standing("claude:a", worked_on(50_001)), Standing::Back, "the work after that first look is");
        // It survives a round trip: a change to another session writes the file again, with the entry and its pin as they were.
        let (after, saved) = edit(&file, "claude:z", &Edit::Pin(true), 95_000);
        saved.unwrap();
        assert_eq!(after.unwrap().get("claude:a").unwrap().hidden_at, 50_000);
        let on_disk = load(&file);
        assert!(on_disk.pinned("codex:b") && on_disk.archived("codex:b") && on_disk.pinned("claude:z"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_made_before_any_load_gives_the_old_entries_their_time_as_well() {
        let dir = folder("old-hidden-edit");
        let file = dir.join(FILE);
        std::fs::write(&file, OLD_FILE).unwrap();
        edit(&file, "claude:z", &Edit::Pin(true), 70_000).1.unwrap();
        let marks = load(&file);
        assert_eq!(marks.get("claude:a").unwrap().hidden_at, 70_000);
        assert_eq!(marks.standing("claude:a", worked_on(69_000)), Standing::Archived);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The mark as the build before this one had it: it knows no `hidden_at`, and keeps nothing it does not know.
    #[derive(Serialize, Deserialize)]
    struct OldMark {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pinned: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hidden: bool,
        #[serde(default)]
        at: u64,
    }

    #[derive(Serialize, Deserialize)]
    struct OldMarks {
        #[serde(default)]
        marks: BTreeMap<String, OldMark>,
    }

    #[test]
    fn a_build_that_does_not_know_the_time_reads_the_file_and_writes_it_again_with_the_session_still_archived() {
        let dir = folder("older-build");
        let file = dir.join(FILE);
        edit(&file, "claude:a", &Edit::Archive(true), 12_000).1.unwrap();
        edit(&file, "claude:a", &Edit::Pin(true), 13_000).1.unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"hidden\": true") && text.contains("\"hidden_at\": 12000"), "{text}");
        // The older build reads it (a key it does not know is no error) and writes it back: the session is hidden there still, and
        // the time is gone.
        let old: OldMarks = serde_json::from_str(&text).expect("a build that does not know the time reads the file");
        assert!(old.marks["claude:a"].hidden && old.marks["claude:a"].pinned && old.marks["claude:a"].name.is_none());
        std::fs::write(&file, serde_json::to_string_pretty(&old).unwrap()).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("hidden_at"));
        // This build reads it again: archived, from the time of that look.
        let (marks, _) = import(&file, &BTreeMap::new(), 20_000);
        assert!(marks.archived("claude:a") && marks.pinned("claude:a"));
        assert_eq!(marks.get("claude:a").unwrap().hidden_at, 20_000);
        assert_eq!(marks.standing("claude:a", worked_on(15_000)), Standing::Archived);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_file_keeps_its_key_and_its_shape_and_a_session_that_is_not_archived_has_no_time() {
        let mut marks = Marks::default();
        marks.apply("claude:a", &Edit::Archive(true), 4_000);
        marks.apply("claude:b", &Edit::Pin(true), 5_000);
        let text = serde_json::to_string_pretty(&marks).unwrap();
        assert!(text.contains("\"hidden\": true") && !text.contains("archived"), "the key on disk is the old one:\n{text}");
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys = |key: &str| -> Vec<String> {
            let mut keys: Vec<String> = value["marks"][key].as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        };
        assert_eq!(value.as_object().unwrap().keys().collect::<Vec<_>>(), ["marks"], "the shape of the file is as it was");
        assert_eq!(keys("claude:a"), ["at", "hidden", "hidden_at"]);
        assert_eq!(keys("claude:b"), ["at", "pinned"], "no time is written for what is not archived");
    }
}
