//! The sessions that a pane of a window of this Mac held: the ones Cursio began, or went back to.
//!
//! The lists of sessions are made, by default, of the folders of the Projects and of what Cursio began (`scope`). The agents say nothing of who started a session, so
//! the second half is kept here: every layout that is saved says which sessions its panes hold, and each one that was not known is noted, with the agent, the id, the
//! folder it was in and when it was first seen. The file is `sessions-begun.json` in the state folder, it holds the newest `MOST`, and it is written only when a session
//! that was not known is seen, never at every save of the layout.
//!
//! Where there is no folder to keep it in (a test that names none) nothing is kept and nothing is found, so a test never reads another's.

use super::Product;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE_NAME: &str = "sessions-begun.json";

/// How many sessions stay: a person has not begun more than this that they are still after, and an entry is a line.
const MOST: usize = 2000;

/// The longest id and folder that are kept, in bytes: an id is a few dozen letters, and a folder that is longer than any is not one that a pane was in.
const LONGEST: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    sessions: Vec<Kept>,
}

/// One session that a pane held: whose it is (`Product::key`), its id, the folder it was in when it was seen, and when it was first seen (seconds since 1970).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub agent: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default)]
    pub at: u64,
}

/// The sessions of one folder that were noted, each as the agent and the id.
type Noted = HashSet<(String, String)>;

/// The sessions that each folder has noted in this run, so that a layout that is saved again and again asks the disk about none of them.
static KNOWN: OnceLock<Mutex<HashMap<PathBuf, Noted>>> = OnceLock::new();

/// Notes that a pane holds the session `id` of `product`, in `cwd` where it is known. Only a session that was not noted before is written down.
pub fn note(product: Product, id: &str, cwd: Option<&Path>) {
    let Some(dir) = crate::thread_usage::state_dir() else {
        return;
    };
    note_in(&dir, product.key(), id, cwd, now());
}

/// Every session that was noted, the newest first. Reads the file: it is for a thread of its own.
pub fn all() -> Vec<Kept> {
    crate::thread_usage::state_dir().map(|dir| all_in(&dir)).unwrap_or_default()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn path_in(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn load_in(dir: &Path) -> Store {
    std::fs::read(path_in(dir)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// What the file holds, the newest first.
pub(crate) fn all_in(dir: &Path) -> Vec<Kept> {
    let mut sessions = load_in(dir).sessions;
    sessions.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    sessions
}

/// `note`, for a folder and a time that are given. Whether the file was written: a session that is known, or one that is not a session that can be gone back to, is no write.
pub(crate) fn note_in(dir: &Path, agent: &str, id: &str, cwd: Option<&Path>, at: u64) -> bool {
    let (agent, id) = (agent.trim(), id.trim());
    // An id is the stem of a file and a word on a command line: one that is neither is no session of an agent (`valid_session_id`), and a name that is as long as a path is no name.
    if agent.is_empty() || agent.len() > LONGEST || id.len() > LONGEST || !super::valid_session_id(id) {
        return false;
    }
    let cwd = cwd.filter(|cwd| cwd.is_absolute()).and_then(|cwd| cwd.to_str()).filter(|cwd| cwd.len() <= LONGEST).map(str::to_string);
    let key = (agent.to_string(), id.to_string());
    let known = |body: &mut dyn FnMut(&mut Noted) -> bool| {
        let mut known = KNOWN.get_or_init(Default::default).lock().unwrap_or_else(PoisonError::into_inner);
        body(known.entry(dir.to_path_buf()).or_insert_with(|| load_in(dir).sessions.into_iter().map(|kept| (kept.agent, kept.id)).collect()))
    };
    if known(&mut |held| held.contains(&key)) {
        return false;
    }
    let mut store = load_in(dir);
    if store.sessions.iter().any(|kept| kept.agent == agent && kept.id == id) {
        known(&mut |held| held.insert(key.clone()));
        return false;
    }
    store.sessions.push(Kept { agent: agent.to_string(), id: id.to_string(), cwd, at });
    if store.sessions.len() > MOST {
        store.sessions.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
        store.sessions.truncate(MOST);
    }
    let Ok(bytes) = serde_json::to_vec(&store) else {
        return false;
    };
    let _ = std::fs::create_dir_all(dir);
    let path = path_in(dir);
    // A file that is not what a save writes (a crash cut it, or it is another shape) is kept as `.bad` before the sessions of now are written in its place.
    crate::atomic_file::keep_what_cannot_be_read::<Store>(&path);
    // The window's own thread writes it, once for each session that was not known: it does not wait for the disk. A write that failed is tried again at the next save.
    let written = crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::PRIVATE).is_ok();
    if written {
        known(&mut |held| held.insert(key.clone()));
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::fresh;

    #[test]
    fn a_session_that_a_pane_holds_is_noted_once_with_its_folder_and_comes_back_newest_first() {
        let dir = fresh("begun-once");
        // A folder that a pane was in is a whole path: on a PC it has a drive in front, which `/work/app` has not.
        let (app, other) = (crate::testkit::whole("/work/app"), crate::testkit::whole("/work/other"));
        assert!(note_in(&dir, "claude", "s-1", Some(Path::new(&app)), 10));
        assert!(!note_in(&dir, "claude", "s-1", Some(Path::new(&other)), 99), "seen again: nothing is written, and the folder it was first seen in stays");
        assert!(note_in(&dir, "codex", "s-1", None, 20), "the same id of another agent is another session");
        let all = all_in(&dir);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].agent.as_str(), all[0].at, all[0].cwd.as_deref()), ("codex", 20, None));
        assert_eq!((all[1].agent.as_str(), all[1].at, all[1].cwd.as_deref()), ("claude", 10, Some(app.as_str())));
    }

    #[test]
    fn what_is_no_session_of_an_agent_is_not_noted() {
        let dir = fresh("begun-bad");
        assert!(!note_in(&dir, "claude", "", None, 1));
        assert!(!note_in(&dir, "claude", "has space", None, 1));
        assert!(!note_in(&dir, "claude", "-starts-with-a-dash", None, 1));
        assert!(!note_in(&dir, "", "s-1", None, 1));
        assert!(!note_in(&dir, "claude", &"x".repeat(LONGEST + 1), None, 1));
        assert!(!path_in(&dir).exists(), "nothing was written");
        // A folder that is not absolute is left off, and the session is noted all the same.
        assert!(note_in(&dir, "claude", "s-2", Some(Path::new("relative/place")), 2));
        assert_eq!(all_in(&dir)[0].cwd, None);
    }

    #[test]
    fn the_newest_sessions_stay_when_the_file_would_hold_more_than_the_bound() {
        let dir = fresh("begun-bound");
        for n in 0..(MOST as u64 + 5) {
            assert!(note_in(&dir, "claude", &format!("s-{n:05}"), None, 1_000 + n));
        }
        let all = all_in(&dir);
        assert_eq!(all.len(), MOST);
        assert_eq!(all[0].id, format!("s-{:05}", MOST + 4), "the newest first");
        assert!(all.iter().all(|kept| kept.at >= 1_005), "the five oldest fell out");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_set_aside_and_the_next_session_is_written_fresh() {
        let dir = fresh("begun-damaged");
        std::fs::write(path_in(&dir), b"{ not json").unwrap();
        assert!(all_in(&dir).is_empty(), "a damaged file says nothing");
        assert!(note_in(&dir, "pi", "s-9", None, 5));
        assert_eq!(all_in(&dir).len(), 1);
        assert!(dir.join(format!("{FILE_NAME}.bad")).exists(), "what could not be read is kept, not lost");
    }
}
