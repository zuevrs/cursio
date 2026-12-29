//! The draft that a pause in the typing asks for is written by a thread of its own (`later`), so that a disk that is busy does not hold the next key up; and whatever comes after the ask
//! finds the draft where the ask put it. The writer is held back at its next ask (`later::hold_back`) so that each of these is the order that a slow disk makes, not the one that a quick
//! disk happens to.

use super::*;
use crate::atomic_file::kit;
use std::time::Duration;

fn keys(one: &str) -> Vec<String> {
    vec![one.to_string()]
}

#[test]
fn asking_for_a_draft_does_not_wait_for_the_disk_and_a_reader_waits_for_the_draft() {
    let state = kit::folder("draft-later-ask");
    let keys = keys("chat-pane::7");
    let target = draft_path(&state, &keys[0]);
    let gate = later::hold_back();
    write_draft_later(state.clone(), keys.clone(), "half-typed words".into());
    assert!(!target.exists(), "the thread that asks has not written the draft, and has not waited for the thread that does");
    let reader = {
        let (state, keys) = (state.clone(), keys.clone());
        std::thread::spawn(move || read_draft_in(&state, &keys))
    };
    std::thread::sleep(Duration::from_millis(60));
    assert!(!reader.is_finished(), "a reader does not take the draft that was there before the ask for the nothing that is there now");
    drop(gate);
    assert_eq!(reader.join().unwrap().as_deref(), Some("half-typed words"), "it reads the words that were asked for");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn of_two_asks_for_the_same_keys_the_newer_is_what_is_left() {
    let state = kit::folder("draft-later-order");
    let keys = keys("chat-pane::8");
    let gate = later::hold_back();
    for words in ["first", "second", "third"] {
        write_chat_draft_later(state.clone(), keys.clone(), ChatDraft { text: words.into(), files: vec!["/tmp/a.rs".into()], ..Default::default() });
    }
    let reader = {
        let (state, keys) = (state.clone(), keys.clone());
        std::thread::spawn(move || read_chat_draft_in(&state, &keys))
    };
    std::thread::sleep(Duration::from_millis(30));
    drop(gate);
    let read = reader.join().unwrap().expect("a draft");
    assert_eq!((read.text.as_str(), read.files.len()), ("third", 1), "the last words that were asked for stand, with their file");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_draft_that_is_let_go_of_after_an_ask_is_gone_and_does_not_come_back() {
    let state = kit::folder("draft-later-clear");
    let keys = keys("chat-pane::9");
    let gate = later::hold_back();
    write_draft_later(state.clone(), keys.clone(), "words that were sent".into());
    let clearing = {
        let (state, keys) = (state.clone(), keys.clone());
        std::thread::spawn(move || clear_draft_in(&state, &keys))
    };
    std::thread::sleep(Duration::from_millis(30));
    drop(gate);
    clearing.join().unwrap();
    assert!(!draft_path(&state, &keys[0]).exists(), "the clear came after the ask: the draft that was still to be written is not written over it");
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_save_of_a_field_that_is_let_go_of_is_not_taken_back_by_an_older_ask() {
    let state = kit::folder("draft-later-blur");
    let keys = keys("chat-pane::10");
    let gate = later::hold_back();
    write_draft_later(state.clone(), keys.clone(), "words of a moment ago".into());
    let saving = {
        let (state, keys) = (state.clone(), keys.clone());
        std::thread::spawn(move || write_draft_in(&state, &keys, "the words of the field now"))
    };
    std::thread::sleep(Duration::from_millis(30));
    drop(gate);
    saving.join().unwrap().unwrap();
    assert_eq!(read_draft_in(&state, &keys).as_deref(), Some("the words of the field now"), "what the save put on the disk is what is there after it returned");
    let _ = fs::remove_dir_all(&state);
}
