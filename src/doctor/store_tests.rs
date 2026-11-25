//! The canary for the thread store that Codex 0.167 has beside its rollout files (`codex migrate-rollouts` moves the sessions it calls legacy into it):
//! the Sessions panel reads `rollout-*.jsonl` only, so the day that a session is written to the store and not to its file, `cursio doctor --session` says
//! so in ONE line. Nothing is read out of the store: each test lays out a Codex home as a folder of the NAMES of files, sets their times, and asks.

use super::cards::store_state;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use crate::vendors::codex::THREAD_STORE;
use crate::vendors::{VendorId, session_facts::ThreadStore};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const ID: &str = "0198a3c4-5d6e-7f80-9a1b-2c3d4e5f6a7b";

/// A file that is only a name, written `ago` seconds before `now`.
fn put(home: &Path, name: &str, now: SystemTime, ago: u64) -> PathBuf {
    let path = home.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "x").unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(ago)).unwrap();
    path
}

fn rollout(day: &str, id: &str) -> String {
    format!("sessions/2026/11/{day}/rollout-2026-11-{day}T10-00-00-{id}.jsonl")
}

fn home(scratch: &Scratch) -> PathBuf {
    scratch.create().to_path_buf()
}

fn said(home: &Path, file: Option<&Path>) -> Option<String> {
    THREAD_STORE.behind("codex", home, file)
}

#[test]
fn only_codex_names_a_store() {
    for id in VendorId::ALL {
        let named = id.spec().sessions.and_then(|sessions| sessions.thread_store()).is_some();
        assert_eq!(named, id == VendorId::Codex, "{id:?}");
    }
    assert_eq!(Product::Codex.spec().sessions.and_then(|sessions| sessions.thread_store()), Some(&THREAD_STORE));
}

#[test]
fn a_home_that_has_no_store_says_nothing_however_old_the_files_are() {
    let scratch = Scratch::new("store-none");
    let home = home(&scratch);
    let now = SystemTime::now();
    let file = put(&home, &rollout("12", ID), now, 5 * 24 * 3600);
    // The names of a Codex home as the older one has them: none is the store.
    for name in ["auth.json", "config.toml", "history.jsonl", "session_index.jsonl", "logs_2.sqlite", "state.json", "state_.sqlite", "thread-store.txt"] {
        put(&home, name, now, 0);
    }
    assert_eq!(said(&home, Some(&file)), None);
    assert_eq!(THREAD_STORE.newest(&home), None);
    // A folder with the store's name is no store, and neither is a home that is not there.
    std::fs::create_dir_all(home.join("state_5.sqlite")).unwrap();
    assert_eq!(said(&home, Some(&file)), None);
    assert_eq!(said(&home.join("not-here"), Some(&file)), None);
}

#[test]
fn a_store_written_hours_after_every_file_of_the_sessions_is_one_line_with_its_name_and_the_gap() {
    let scratch = Scratch::new("store-behind");
    let home = home(&scratch);
    let now = SystemTime::now();
    let file = put(&home, &rollout("12", ID), now, 3 * 3600 + 120);
    put(&home, "state_5.sqlite", now, 0);
    let line = said(&home, Some(&file)).expect("a line");
    assert_eq!(
        line,
        "codex: its home has a thread store (state_5.sqlite) that was written 3 h after the newest of its session files, so the Sessions panel, which reads the files, may be showing rows that are behind it"
    );
    assert!(!line.contains('\n') && !line.contains(home.to_str().unwrap()), "one line, and no path: {line}");
    let (state, again) = store_state(&THREAD_STORE, "codex", &home, Some(&file));
    assert_eq!((state, again), (serde_json::json!({"present": true, "behind": true}), Some(line)));
}

#[test]
fn the_gap_is_said_in_the_unit_a_person_reads() {
    let scratch = Scratch::new("store-gaps");
    let home = home(&scratch);
    let now = SystemTime::now();
    put(&home, "state_5.sqlite", now, 0);
    // Each unit begins at its own second: one before it is the unit below, and the second itself is the unit above (two minutes, two hours and two days are told in minutes, hours and days).
    let edges = [(119, "119 s"), (120, "2 min"), (7_199, "119 min"), (7_200, "2 h"), (172_799, "47 h"), (172_800, "2 days")];
    for (ago, gap) in [(90, "90 s"), (600, "10 min"), (7_100, "118 min"), (7_300, "2 h"), (150_000, "41 h"), (3 * 86_400 + 100, "3 days"), (5 * 86_400, "5 days")].into_iter().chain(edges) {
        let file = put(&home, &rollout("12", ID), now, ago);
        let line = said(&home, Some(&file)).expect("a line");
        assert!(line.contains(&format!("was written {gap} after")), "{ago}: {line}");
    }
}

#[test]
fn a_session_written_to_its_file_as_the_store_is_written_is_not_behind() {
    let scratch = Scratch::new("store-along");
    let home = home(&scratch);
    let now = SystemTime::now();
    put(&home, "state_5.sqlite", now, 0);
    // Within the slack, and newer than the store: both are how a session is written to its file as it ever was.
    for ago in [0, 5, 59] {
        let file = put(&home, &rollout("12", ID), now, ago);
        assert_eq!(said(&home, Some(&file)), None, "{ago}");
    }
    let file = put(&home, &rollout("12", ID), now + Duration::from_secs(30), 0);
    assert_eq!(said(&home, Some(&file)), None);
    // The file is a few seconds behind the write-ahead file, which a store in that mode writes first and most.
    let scratch = Scratch::new("store-wal");
    let home = self::home(&scratch);
    put(&home, "state_5.sqlite", now, 7_200);
    put(&home, "state_5.sqlite-wal", now, 2);
    let file = put(&home, &rollout("12", ID), now, 6);
    assert_eq!(said(&home, Some(&file)), None);
}

#[test]
fn the_write_ahead_file_is_the_stores_own_write_and_is_named_when_it_is_the_newest() {
    let scratch = Scratch::new("store-wal-newest");
    let home = home(&scratch);
    let now = SystemTime::now();
    let file = put(&home, &rollout("12", ID), now, 7_300);
    put(&home, "state_5.sqlite", now, 7_100);
    put(&home, "state_5.sqlite-wal", now, 10);
    let line = said(&home, Some(&file)).expect("a line");
    assert!(line.contains("(state_5.sqlite-wal)") && line.contains("written 2 h after"), "{line}");
    // The version in the name is not the card's: the highest write wins, whatever number it carries.
    put(&home, "state_9.sqlite", now, 0);
    assert!(said(&home, Some(&file)).expect("a line").contains("(state_9.sqlite)"));
}

#[test]
fn an_idle_session_is_not_behind_while_the_newest_day_of_the_sessions_is_written_as_the_store_is() {
    let scratch = Scratch::new("store-idle");
    let home = home(&scratch);
    let now = SystemTime::now();
    let old = put(&home, &rollout("09", ID), now, 3 * 86_400);
    put(&home, &rollout("12", "another-session"), now, 20);
    put(&home, "state_5.sqlite", now, 0);
    assert_eq!(said(&home, Some(&old)), None, "another session was written to its file a moment ago: the files are written");
    // Where that newest day is as old as the session, nothing is written to the files and the line comes.
    let scratch = Scratch::new("store-idle-stopped");
    let home = self::home(&scratch);
    let old = put(&home, &rollout("09", ID), now, 3 * 86_400);
    put(&home, &rollout("12", "another-session"), now, 3 * 86_400 - 5);
    put(&home, "state_5.sqlite", now, 0);
    assert!(said(&home, Some(&old)).is_some());
}

#[test]
fn a_session_with_no_file_beside_a_store_is_said_whatever_the_other_files_are_doing() {
    let scratch = Scratch::new("store-nofile");
    let home = home(&scratch);
    let now = SystemTime::now();
    put(&home, &rollout("12", "another-session"), now, 1);
    put(&home, "state_5.sqlite", now, 0);
    let line = said(&home, None).expect("a line");
    assert_eq!(line, "codex: its home has a thread store (state_5.sqlite) and no file of this session is in its sessions folder, so the Sessions panel cannot show it");
    // A file that the lookup named and that is gone is no file either.
    assert_eq!(said(&home, Some(&home.join("sessions/2026/11/12/rollout-gone.jsonl"))), Some(line));
    // And with no store the same session says nothing.
    let scratch = Scratch::new("store-nofile-nostore");
    let bare = self::home(&scratch);
    put(&bare, &rollout("12", "another-session"), now, 1);
    assert_eq!(said(&bare, None), None);
    let (state, line) = store_state(&THREAD_STORE, "codex", &bare, None);
    assert_eq!((state, line), (serde_json::json!({"present": false, "behind": false}), None));
}

#[test]
fn what_is_in_the_sessions_folder_that_is_no_file_of_a_day_is_not_taken_for_one() {
    let scratch = Scratch::new("store-hostile");
    let home = home(&scratch);
    let now = SystemTime::now();
    let file = put(&home, &rollout("12", ID), now, 4 * 3600);
    put(&home, "state_5.sqlite", now, 0);
    // A folder of a name that is no number is not a year; a file where a month should be is not one; an empty newest day has no file to be new.
    std::fs::create_dir_all(home.join("sessions/latest/11/30")).unwrap();
    put(&home, "sessions/2027", now, 0);
    std::fs::create_dir_all(home.join("sessions/2026/12/31")).unwrap();
    let line = said(&home, Some(&file));
    assert!(line.is_some_and(|line| line.contains("4 h")), "the newest day that holds a file is not looked for further than the newest by name");
    // A store that cannot be read as a file (a link to nothing) is no write.
    #[cfg(unix)]
    {
        let scratch = Scratch::new("store-link");
        let linked = self::home(&scratch);
        std::os::unix::fs::symlink(linked.join("nowhere"), linked.join("state_5.sqlite")).unwrap();
        assert_eq!(said(&linked, None), None);
    }
}

#[test]
fn a_store_that_a_card_names_by_other_names_is_found_by_them() {
    let other = ThreadStore {
        files: &[crate::vendors::session_facts::NameShape { begins: "threads-", ends: ".db" }],
        slack_secs: 0,
        source: "a test",
    };
    let scratch = Scratch::new("store-other");
    let home = home(&scratch);
    let now = SystemTime::now();
    let file = put(&home, &rollout("12", ID), now, 5);
    put(&home, "state_5.sqlite", now, 0);
    assert_eq!(other.behind("x", &home, Some(&file)), None, "the card's names are the only ones");
    put(&home, "threads-1.db", now, 0);
    assert!(other.behind("x", &home, Some(&file)).is_some_and(|line| line.starts_with("x: its home has a thread store (threads-1.db)")));
}
