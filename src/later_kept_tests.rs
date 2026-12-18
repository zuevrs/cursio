//! The file that keeps the message that waits for its moment (`later_kept`): what is written is read back whole under every key of the Thread, a file that cannot be read is set aside and never takes
//! the place of a good one, the messages of two Threads are never mixed, and of two windows that hold the same message only one has the right to say it.

use super::*;
use crate::send_later::{Basis, Rights, State};
use crate::send_policy::{KeptFile, Who};

fn state(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-later-kept-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn message(id: &str, words: &str) -> Later {
    Later {
        id: id.into(),
        due: 1_800_000_600,
        basis: Basis::Clock { zone: "Europe/Moscow".into() },
        words: words.into(),
        chips: Vec::new(),
        files: vec![KeptFile { path: "/work/app/spec.md".into(), size: 42, modified: 1_799_999_000 }],
        who: Who { host: String::new(), project: "/work/app".into(), agent: "claude".into(), account: "work".into(), session: Some("s1".into()) },
        model: "sonnet".into(),
        rights: Rights { mode: "default".into(), level: "safe".into() },
        made: 1_800_000_000,
        state: State::Waiting,
    }
}

#[test]
fn what_is_written_is_read_back_whole_under_each_key_of_the_thread() {
    let dir = state("roundtrip");
    let record = message("a-1", "fix the build and tell me why it broke");
    let both = keys(&["chat-session::s1", "chat-pane::7"]);
    write_in(&dir, &both, Some(&record)).unwrap();
    for key in &both {
        assert_eq!(read_in(&dir, std::slice::from_ref(key)), vec![record.clone()], "{key}");
    }
    // Another Thread's keys find nothing of it.
    assert!(read_in(&dir, &keys(&["chat-session::s2", "chat-pane::8"])).is_empty());
    // A change is written over the old one, under every key.
    let held = Later { state: State::Held { why: crate::send_later::Held::Overdue, at: 1_800_000_700 }, ..record };
    write_in(&dir, &both, Some(&held)).unwrap();
    assert_eq!(read_in(&dir, &both[1..]), vec![held]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn nothing_to_keep_lets_the_files_go_and_other_threads_are_left_alone() {
    let dir = state("clear");
    let mine = keys(&["chat-session::s1"]);
    let theirs = keys(&["chat-session::s2"]);
    write_in(&dir, &mine, Some(&message("a-1", "mine"))).unwrap();
    write_in(&dir, &theirs, Some(&message("b-1", "theirs"))).unwrap();
    write_in(&dir, &mine, None).unwrap();
    assert!(read_in(&dir, &mine).is_empty());
    assert_eq!(read_in(&dir, &theirs).len(), 1, "the other Thread's file is not touched");
    // Keys that are empty name no file.
    write_in(&dir, &keys(&[""]), Some(&message("c-1", "nowhere"))).unwrap();
    assert!(read_in(&dir, &keys(&[""])).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_set_aside_and_is_not_taken_for_a_message() {
    let dir = state("bad");
    let key = keys(&["chat-session::s1"]);
    fs::create_dir_all(folder(&dir)).unwrap();
    let target = path(&dir, &key[0]);
    fs::write(&target, b"{\"v\":1,\"later\":[{\"id\":").unwrap();
    assert!(read_in(&dir, &key).is_empty(), "no message is made of half of one");
    // The file is copied beside itself as `NAME.bad` (a copy is kept, the file stays until the write that takes its place), and the copy holds what the file held.
    let kept = fs::read_dir(folder(&dir)).unwrap().flatten().find(|entry| entry.file_name().to_string_lossy().ends_with(".bad")).expect("kept for a person to look at");
    assert_eq!(fs::read(kept.path()).unwrap(), b"{\"v\":1,\"later\":[{\"id\":");
    // And a good one can be written in its place.
    write_in(&dir, &key, Some(&message("a-1", "after"))).unwrap();
    assert_eq!(read_in(&dir, &key).len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_file_is_private_to_the_person_whose_words_it_holds() {
    let dir = state("private");
    let key = keys(&["chat-session::s1"]);
    write_in(&dir, &key, Some(&message("a-1", "private words"))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(path(&dir, &key[0])).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let text = fs::read_to_string(path(&dir, &key[0])).unwrap();
    assert!(text.contains("private words"), "it is the person's own words");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn of_two_windows_that_hold_the_same_message_one_says_it_and_a_restart_does_not_say_it_again() {
    let dir = state("claim");
    assert_eq!(claim(&dir, "run-1"), Claim::Won);
    assert_eq!(claim(&dir, "run-1"), Claim::Lost, "the second finds it taken");
    assert_eq!(claim(&dir, "run-2"), Claim::Won, "another message is another claim");
    // A window that ended after the claim left it: the next run finds it taken, and so says nothing by itself.
    assert_eq!(claim(&dir, "run-1"), Claim::Lost);
    release(&dir, "run-1");
    assert_eq!(claim(&dir, "run-1"), Claim::Won, "a message that was dealt with has no claim left");
    // An id that is not a name of a file is still no way out of the folder.
    assert_eq!(claim(&dir, "../../escape"), Claim::Won);
    assert!(!dir.join("escape").exists() && !dir.parent().unwrap().join("escape.claim").exists());
    let _ = fs::remove_dir_all(&dir);
}
