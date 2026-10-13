//! What the person did to the list of sessions: a name, a pin, a hiding. Cursio keeps it, next to its other state, in
//! `session-marks.json` (private to the user, bounded), under the agent and the id the agent wrote. It is never written in a
//! folder of an agent, and nothing here deletes a session: hiding one only takes it out of the list.
//!
//! Two windows may write the file. A change is made on what the file says now and not on what the window read a while ago
//! (`edit`: read, change one session, write through a temporary file, rename), so a pin made in one window and a name made in
//! the other both stay, and two changes to the same session leave the one that was made last.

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

/// What the file says now. A file that is missing, too big or not read is no marks at all: the list is as the agents have it.
pub(super) fn load(path: &Path) -> Marks {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else { return Marks::default() };
    let mut text = String::new();
    if file.take(MOST_BYTES).read_to_string(&mut text).is_err() {
        return Marks::default();
    }
    serde_json::from_str(&text).unwrap_or_default()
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
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&temporary).and_then(|mut file| file.write_all(text.as_bytes()));
    if let Err(why) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(why);
    }
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

/// Makes one change to what the file says now, and writes it: the marks as they are after it. When the file cannot be
/// written the change is still in what is returned, for this window to go on with.
pub(super) fn edit(path: &Path, key: &str, edit: &Edit, now: u64) -> (Marks, std::io::Result<()>) {
    let mut marks = load(path);
    marks.apply(key, edit, now);
    let saved = save(path, &marks);
    (marks, saved)
}

/// Takes in what an older layout kept (see `Marks::import_names`), and writes the file when anything came of it. The marks
/// as they are, and whether what was in the layout is now safe in the file (nothing to take is safe as well).
pub(super) fn import(path: &Path, names: &BTreeMap<String, String>) -> (Marks, bool) {
    let mut marks = load(path);
    if names.is_empty() || !marks.import_names(names) {
        return (marks, true);
    }
    let kept = save(path, &marks).is_ok();
    (marks, kept)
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
        // What is not JSON, or not ours, is no marks and is written over by the next change.
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(load(&file), Marks::default());
        edit(&file, "codex:b", &Edit::Pin(true), 9).1.unwrap();
        assert!(load(&file).pinned("codex:b"));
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
}
