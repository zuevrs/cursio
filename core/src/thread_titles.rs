//! The title of a Thread, kept with its session, so that it is there when the same session opens again.
//!
//! An agent names a session once, after the first answer (`session_info_update`), and an agent that is asked to load that session again
//! does not always say the name again: a Thread that went to the agent's own screen and came back, or a window that was opened again, came
//! up called by the agent's name (`Claude Code`, `Cursor Agent`) and lost what the person had read for hours. The window writes the title
//! down when the agent says it, under the agent's name and the session's id, and puts it back when that session opens in a Thread and the
//! agent has not said one yet. A title that the agent says again is the agent's, and replaces the one that was kept.
//!
//! The file is `thread-titles.json` beside `thread-usage.json`, and it is bounded: the newest `MOST` titles stay. Where there is no folder
//! to keep it in (a test that names none) nothing is kept and nothing is found, so a test never reads another's.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The name of the command that a text begins with, when it begins with one: the word after the slash, up to the first space (`/mcp reconnect x` is `mcp`). A path
/// is not a command (`/etc/hosts` has a slash inside its first word), and neither are a lone `/`, a `//` and a slash with a space after it.
pub fn command_word(text: &str) -> Option<&str> {
    let word = text.trim().strip_prefix('/')?.split(char::is_whitespace).next()?;
    (!word.is_empty() && word.len() <= 64 && word.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.'))).then_some(word)
}

const FILE_NAME: &str = "thread-titles.json";
/// How many titles stay: a title is a line, and a person has not more Threads than this that they read again.
const MOST: usize = 512;
/// The longest title that is kept, in `char`s: what a title is cleaned to when it is shown is shorter still (`tabs::clean_title`).
const LONGEST: usize = 300;
/// The longest name of an agent and the longest id of a session that are kept, in `char`s: each is a few dozen letters, and an entry of the file is
/// no larger than these and a title.
const LONGEST_KEY: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    titles: Vec<Kept>,
}

/// One session's title: whose session it is (the agent's name, as it said it in `Hello`), the session's id, the title, and when it was said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    who: String,
    session: String,
    title: String,
    #[serde(default)]
    at: u64,
}

/// Writes down that `who` titled its session `session` as `title`, in the place of what was kept for it.
pub fn remember(who: &str, session: &str, title: &str) {
    let Some(dir) = crate::thread_usage::state_dir() else {
        return;
    };
    remember_in(&dir, who, session, title, now());
}

/// What was kept of the title of `who`'s session `session`.
pub fn recall(who: &str, session: &str) -> Option<String> {
    recall_in(&crate::thread_usage::state_dir()?, who, session)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn path_in(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn load_in(dir: &Path) -> Store {
    fs::read(path_in(dir)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn remember_in(dir: &Path, who: &str, session: &str, title: &str, at: u64) {
    let (who, session) = (who.trim(), session.trim());
    // The agent says both: a name or an id that is longer than any agent's would make each entry as large as it likes, and the file the size of all of them.
    if who.chars().count() > LONGEST_KEY || session.chars().count() > LONGEST_KEY {
        return;
    }
    // A title is a person's text: it is cut at a whole cluster, never in the middle of a family of emoji or a letter with its accents.
    let title = crate::graphemes::head(title.trim(), LONGEST).to_string();
    if who.is_empty() || session.is_empty() || title.is_empty() {
        return;
    }
    let mut store = load_in(dir);
    if store.titles.iter().any(|kept| kept.who == who && kept.session == session && kept.title == title) {
        return;
    }
    store.titles.retain(|kept| !(kept.who == who && kept.session == session));
    store.titles.push(Kept { who: who.to_string(), session: session.to_string(), title, at });
    if store.titles.len() > MOST {
        store.titles.sort_by_key(|kept| kept.at);
        let surplus = store.titles.len() - MOST;
        store.titles.drain(..surplus);
    }
    let Ok(bytes) = serde_json::to_vec(&store) else {
        return;
    };
    let _ = fs::create_dir_all(dir);
    let path = path_in(dir);
    // A file that is not what a save writes (a crash cut it, or it is another shape) is kept as `.bad` before a save puts the titles of now in
    // its place.
    crate::atomic_file::keep_what_cannot_be_read::<Store>(&path);
    // The window's own thread writes it, once for each title an agent says: it does not wait for the disk.
    let _ = crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::PRIVATE);
}

fn recall_in(dir: &Path, who: &str, session: &str) -> Option<String> {
    let (who, session) = (who.trim(), session.trim());
    load_in(dir).titles.into_iter().find(|kept| kept.who == who && kept.session == session).map(|kept| kept.title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::fresh;

    #[test]
    fn a_title_comes_back_for_the_agent_and_session_it_was_said_for_and_for_no_other() {
        let dir = fresh("thread-titles");
        assert_eq!(recall_in(&dir, "Claude Code", "s-1"), None, "nothing kept yet");
        remember_in(&dir, "Claude Code", "s-1", "AMBER-7 code word", 10);
        remember_in(&dir, "Cursor Agent", "s-1", "Code Word Remembered", 11);
        assert_eq!(recall_in(&dir, "Claude Code", "s-1").as_deref(), Some("AMBER-7 code word"));
        assert_eq!(recall_in(&dir, "Cursor Agent", "s-1").as_deref(), Some("Code Word Remembered"), "the same id of another agent is another session");
        assert_eq!(recall_in(&dir, "Claude Code", "s-2"), None);
        // What the agent says again is the one that is kept.
        remember_in(&dir, "Claude Code", "s-1", "Renamed", 12);
        assert_eq!(recall_in(&dir, "Claude Code", "s-1").as_deref(), Some("Renamed"));
        assert_eq!(load_in(&dir).titles.len(), 2, "replaced, not added");
    }

    #[test]
    fn nothing_is_kept_without_an_agent_a_session_or_a_title_and_a_long_title_is_cut() {
        let dir = fresh("thread-titles-empty");
        remember_in(&dir, "", "s-1", "x", 1);
        remember_in(&dir, "A", "", "x", 1);
        remember_in(&dir, "A", "s-1", "   ", 1);
        assert!(!path_in(&dir).exists());
        remember_in(&dir, " A ", " s-1 ", &"w".repeat(1_000), 1);
        assert_eq!(recall_in(&dir, "A", "s-1").unwrap().chars().count(), LONGEST);
    }

    #[test]
    fn an_agent_name_or_a_session_id_that_is_the_size_of_a_file_is_not_kept() {
        // The title is cut, and the two words that say whose it is are not: a session id that an agent made as long as it liked would be written again with every
        // title of every Thread, up to `MOST` times over.
        let dir = fresh("thread-titles-keys");
        let long = "k".repeat(10_000);
        remember_in(&dir, &long, "s-1", "t", 1);
        remember_in(&dir, "A", &long, "t", 2);
        assert!(!path_in(&dir).exists(), "nothing is written for a name or an id that no agent has");
        assert_eq!(recall_in(&dir, &long, "s-1"), None);
        assert_eq!(recall_in(&dir, "A", &long), None);
        // What a real one is stays: ids are the size of a uuid, and a name is a few words.
        let uuid = "0b7e6a52-2f43-4a3e-9d0a-6f0d3a9c1e77".repeat(3);
        remember_in(&dir, "Claude Code", &uuid, "kept", 3);
        assert_eq!(recall_in(&dir, "Claude Code", &uuid).as_deref(), Some("kept"));
    }

    #[test]
    fn a_long_title_is_cut_at_a_whole_cluster_and_never_in_the_middle_of_one() {
        let dir = fresh("thread-titles-cut");
        // A family of emoji is seven chars joined by zero-width joiners: one cluster. Put one across the cut.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let title = format!("{}{family}{}", "a".repeat(LONGEST - 3), "b".repeat(50));
        remember_in(&dir, "A", "s-1", &title, 1);
        let kept = recall_in(&dir, "A", "s-1").unwrap();
        assert_eq!(kept, "a".repeat(LONGEST - 3), "the family does not fit whole, so none of it stays: {kept:?}");
        assert!(kept.chars().count() <= LONGEST);
        // A title that fits is kept whole, family and all.
        remember_in(&dir, "A", "s-2", &format!("x {family} y"), 2);
        assert_eq!(recall_in(&dir, "A", "s-2").unwrap(), format!("x {family} y"));
    }

    #[test]
    fn only_the_newest_titles_stay_and_a_file_that_cannot_be_read_is_set_aside_and_not_trusted() {
        let dir = fresh("thread-titles-most");
        for n in 0..(MOST as u64 + 5) {
            remember_in(&dir, "A", &format!("s-{n}"), "t", n);
        }
        assert_eq!(load_in(&dir).titles.len(), MOST);
        assert_eq!(recall_in(&dir, "A", "s-0"), None, "the oldest went");
        assert!(recall_in(&dir, "A", &format!("s-{}", MOST as u64 + 4)).is_some());
        fs::write(path_in(&dir), "{ this is not what a save writes").unwrap();
        assert_eq!(recall_in(&dir, "A", "s-30"), None);
        remember_in(&dir, "A", "fresh", "after the crash", 99);
        assert_eq!(recall_in(&dir, "A", "fresh").as_deref(), Some("after the crash"));
        assert!(dir.join("thread-titles.json.bad").exists(), "what was there is kept, not thrown away");
    }

    #[test]
    fn a_test_that_names_no_folder_keeps_and_finds_nothing() {
        remember("A", "s-1", "t");
        assert_eq!(recall("A", "s-1"), None);
    }
}
