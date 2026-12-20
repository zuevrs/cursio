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

// ---- the numbers of the panes: a restart gives them again ----------------------------------------------------------------------------------

/// The key that the pane with this number of this computer keeps its message under.
fn pane(number: u32) -> String {
    format!("chat-pane::{number}")
}

/// What a restart moves: each number that a pane had with the number of the pane that was made from it.
fn moves(numbers: &[(u32, u32)]) -> Vec<(String, String)> {
    numbers.iter().map(|(old, new)| (pane(*old), pane(*new))).collect()
}

/// What a Thread of the window before left: its message, set in the conversation `session`, under the key of that session and under the number that its pane had.
fn left_by(dir: &Path, session: &str, number: u32, id: &str, words: &str) {
    let mut later = message(id, words);
    later.who.session = Some(session.into());
    write_in(dir, &[format!("chat-session::{session}"), pane(number)], Some(&later)).unwrap();
}

/// The ids of the messages that the file of `key` holds.
fn ids_under(dir: &Path, key: &str) -> Vec<String> {
    read_in(dir, &keys(&[key])).into_iter().map(|later| later.id).collect()
}

#[test]
fn two_panes_that_changed_places_hand_their_messages_on_whole_and_the_files_of_the_sessions_stay() {
    let dir = state("carry-swap");
    left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
    left_by(&dir, "sess-b", 3, "b-1", "from the second Thread");
    carry(&dir, &moves(&[(1, 3), (3, 1)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(3)), ["a-1"], "the first Thread has the number that the second had");
    assert_eq!(ids_under(&dir, &pane(1)), ["b-1"], "and the second has the number of the first");
    assert_eq!(ids_under(&dir, "chat-session::sess-a"), ["a-1"], "no number moves what the key of a session holds");
    assert_eq!(ids_under(&dir, "chat-session::sess-b"), ["b-1"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_number_that_no_pane_has_now_holds_nothing_and_a_pane_is_given_nothing_that_a_pane_that_is_gone_left() {
    let dir = state("carry-gone");
    // The pane that had 4 has 9 now, and 9 held the message of a pane that is gone. The pane that had 5 had none and has 6, where a pane that is gone left one too.
    left_by(&dir, "sess-a", 4, "a-1", "mine");
    left_by(&dir, "sess-x", 9, "gone-1", "a pane that is gone");
    left_by(&dir, "sess-y", 6, "gone-2", "another pane that is gone");
    carry(&dir, &moves(&[(4, 9), (5, 6)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(9)), ["a-1"]);
    assert!(ids_under(&dir, &pane(4)).is_empty(), "the number that no pane has now holds nothing: the next new tab is given it");
    assert!(ids_under(&dir, &pane(6)).is_empty(), "a pane that had none is given none");
    assert_eq!(ids_under(&dir, "chat-session::sess-x"), ["gone-1"], "what a session keeps is its own, whatever the numbers do");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_message_that_could_not_be_written_stays_where_it_was_and_goes_once_when_the_carry_is_asked_again() {
    let dir = state("carry-failed");
    left_by(&dir, "sess-a", 4, "a-1", "mine");
    // Where the file of the new number would be a folder stands: nothing can be written there.
    fs::create_dir_all(path(&dir, &pane(9))).unwrap();
    assert!(carry(&dir, &moves(&[(4, 9)])).is_err(), "the carry says that it could not be made");
    assert_eq!(ids_under(&dir, &pane(4)), ["a-1"], "the file that it came from is not let go of");
    assert_eq!(ids_under(&dir, "chat-session::sess-a"), ["a-1"], "and the key of its session holds it");
    fs::remove_dir(path(&dir, &pane(9))).unwrap();
    carry(&dir, &moves(&[(4, 9)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(9)), ["a-1"], "asked again once the fault is gone, it goes");
    assert!(ids_under(&dir, &pane(4)).is_empty(), "and it stands under one number only");
    let _ = fs::remove_dir_all(&dir);
}

/// The pin that stood here said that where one of two messages could not be written the other still went on, over the file of the first. That is a fault: the file that it went over held the only copy
/// under that number of a message that did not move, and a second ask moved what was left the wrong way. A carry that cannot be made whole changes nothing now, and the same carry asked again does it.
#[test]
fn a_carry_that_cannot_be_made_whole_changes_nothing_and_asked_again_it_hands_both_on() {
    let dir = state("carry-chain-failed");
    // The pane that had 1 has 3 now, and the pane that had 4 has 1. A folder stands where the file of 3 would be, so the first cannot be put there.
    left_by(&dir, "sess-a", 1, "a-1", "from the first Thread");
    left_by(&dir, "sess-b", 4, "b-1", "from the second Thread");
    fs::create_dir_all(path(&dir, &pane(3))).unwrap();
    assert!(carry(&dir, &moves(&[(1, 3), (4, 1)])).is_err(), "the carry says that it could not be made");
    assert_eq!(ids_under(&dir, &pane(1)), ["a-1"], "the second is not put over the file of the first, whose own move was refused");
    assert_eq!(ids_under(&dir, &pane(4)), ["b-1"], "and nothing that is the second's is let go of");
    assert_eq!(ids_under(&dir, "chat-session::sess-a"), ["a-1"], "the key of the session of the first still holds its message");
    assert_eq!(ids_under(&dir, "chat-session::sess-b"), ["b-1"], "and that of the second holds its own");
    // The fault is gone: the same carry hands both on, once.
    fs::remove_dir(path(&dir, &pane(3))).unwrap();
    carry(&dir, &moves(&[(1, 3), (4, 1)])).unwrap();
    assert_eq!(ids_under(&dir, &pane(3)), ["a-1"], "the first Thread has the number that it has now");
    assert_eq!(ids_under(&dir, &pane(1)), ["b-1"], "and the second has its own under the number that it has now");
    assert!(ids_under(&dir, &pane(4)).is_empty(), "the number that no pane has now holds nothing");
    assert_eq!(ids_under(&dir, "chat-session::sess-a"), ["a-1"]);
    assert_eq!(ids_under(&dir, "chat-session::sess-b"), ["b-1"]);
    let _ = fs::remove_dir_all(&dir);
}

// A step of the carry that the system refuses, at every place in it, and what a carry leaves behind.
#[path = "later_kept_carry_tests.rs"]
mod carried_whole;
