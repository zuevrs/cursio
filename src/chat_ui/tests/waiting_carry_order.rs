//! The messages that waited when a switch broke a turn off go into the draft of the pane that takes the Thread's place, in front of its own words (`ChatView::carry_waiting_messages`), and the
//! draft that they join is read the way a Thread reads its own (`view_draft::own_first`): the number of that pane first, the session's key after it. Two Threads of one session keep their words
//! under the session's key as well as under the number of their pane, and the one that wrote it last holds it; a Thread that did not win the key (two began one session with the same id) keeps its
//! words under its number alone, and what the key holds is another Thread's. Each test leaves the files that a switch leaves, in the order the window does (`Workspace::switch_form_with`): the
//! Thread's words are kept as it is let go of, they go on to the new pane (`carry_draft`), and the messages that waited go in front of them. No window is made, and the drafts are the test's own.

use crate::chat_ui::ChatView;
use crate::scrollsave::{ChatDraft, read_chat_draft_in, write_chat_draft_in};
use std::path::Path;

const SESSION: &str = "chat-session::shared";

fn pane(number: u32) -> String {
    format!("chat-pane::{number}")
}

fn words(text: &str, files: &[&str]) -> ChatDraft {
    ChatDraft { text: text.into(), files: files.iter().map(|file| file.to_string()).collect(), ..Default::default() }
}

fn waited(messages: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    messages.iter().map(|(text, files)| (text.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

/// The words and the files that stand under `key`, if any do.
fn under(dir: &Path, key: &str) -> Option<(String, Vec<String>)> {
    read_chat_draft_in(dir, &[key.to_string()]).map(|draft| (draft.text, draft.files))
}

/// The same as a test says them.
fn said(text: &str, files: &[&str]) -> Option<(String, Vec<String>)> {
    Some((text.to_string(), files.iter().map(|file| file.to_string()).collect()))
}

/// The Thread in the pane `from` is switched to the screen that takes the pane `to`: `kept` is written under `keys`, the keys that the Thread writes as it is let go of, then it goes on to the new
/// pane, and `waiting` (the words and files of each message that waited) go in front of it, with the session named as the window names it.
fn switch(dir: &Path, keys: &[String], kept: &ChatDraft, from: u32, to: u32, waiting: &[(&str, &[&str])]) {
    write_chat_draft_in(dir, keys, kept).unwrap();
    ChatView::carry_draft("", from, to);
    ChatView::carry_waiting_messages("", to, Some("shared"), &waited(waiting)).expect("the messages are kept");
}

#[test]
fn a_thread_alone_in_its_session_has_the_messages_that_waited_in_front_of_its_own_words_and_files() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("waiting-carry-alone");
    let dir = drafts.path();
    switch(dir, &[SESSION.to_string(), pane(61)], &words("typed", &["/w/typed.png"]), 61, 71, &[("first", &["/w/first.png"]), ("second", &[])]);
    let all = said("first\n\nsecond\n\ntyped", &["/w/first.png", "/w/typed.png"]);
    assert_eq!(under(dir, &pane(71)), all, "the words in front, the files once each, in the order they were said");
    assert_eq!(under(dir, SESSION), all, "the session has the same, for the Thread that goes back to it");
    assert_eq!(under(dir, &pane(61)), None, "the number of the pane that is gone is nobody's");
}

#[test]
fn a_thread_with_nothing_typed_has_only_the_messages_that_waited_and_what_it_emptied_does_not_come_back() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("waiting-carry-emptied");
    let dir = drafts.path();
    let keys = [SESSION.to_string(), pane(61)];
    write_chat_draft_in(dir, &keys, &words("old words", &["/w/old.png"])).unwrap();
    // The person emptied the field: what is kept as the Thread is let go of is nothing, under every key it writes, and the older words go with it.
    switch(dir, &keys, &ChatDraft::default(), 61, 71, &[("first", &[])]);
    assert_eq!(under(dir, &pane(71)), said("first", &[]));
    assert_eq!(under(dir, SESSION), said("first", &[]));
}

#[test]
fn a_thread_with_no_session_known_has_the_messages_that_waited_under_its_number_alone() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("waiting-carry-no-session");
    let dir = drafts.path();
    write_chat_draft_in(dir, &[pane(61)], &words("typed", &[])).unwrap();
    ChatView::carry_draft("", 61, 71);
    ChatView::carry_waiting_messages("", 71, None, &waited(&[("first", &["/w/first.png"])])).expect("the messages are kept");
    assert_eq!(under(dir, &pane(71)), said("first\n\ntyped", &["/w/first.png"]));
    assert_eq!(under(dir, SESSION), None, "no session was named, and none is written");
}

#[test]
fn two_threads_that_both_hold_the_session_key_each_have_their_own_words_with_their_own_messages_whichever_is_switched_first() {
    for (label, a_first) in [("waiting-carry-both-a", true), ("waiting-carry-both-b", false)] {
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
        let dir = drafts.path();
        let (a_keys, b_keys) = ([SESSION.to_string(), pane(61)], [SESSION.to_string(), pane(62)]);
        let (a_words, b_words) = (words("words of A", &["/w/a.png"]), words("words of B", &["/w/b.png"]));
        // B wrote the session's key first and A last: the key holds A's words, and B's are under its number.
        write_chat_draft_in(dir, &b_keys, &b_words).unwrap();
        write_chat_draft_in(dir, &a_keys, &a_words).unwrap();
        let a = || switch(dir, &a_keys, &a_words, 61, 71, &[("waits for A", &["/w/wait-a.png"])]);
        let b = || switch(dir, &b_keys, &b_words, 62, 72, &[("waits for B", &[])]);
        if a_first {
            a();
            b();
        } else {
            b();
            a();
        }
        assert_eq!(under(dir, &pane(71)), said("waits for A\n\nwords of A", &["/w/wait-a.png", "/w/a.png"]), "{label}: A's pane");
        assert_eq!(under(dir, &pane(72)), said("waits for B\n\nwords of B", &["/w/b.png"]), "{label}: B's pane");
    }
}

#[test]
fn a_thread_that_does_not_hold_the_session_key_keeps_its_own_words_with_its_messages_whichever_is_switched_first() {
    for (label, holder_first) in [("waiting-carry-lost-a", true), ("waiting-carry-lost-b", false)] {
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
        let dir = drafts.path();
        // A holds the key and writes it with its number. B began the session with the same id, did not win the key, and writes its number alone: what the key holds is A's.
        let (a_keys, b_keys) = ([SESSION.to_string(), pane(61)], [pane(62)]);
        let (a_words, b_words) = (words("words of A", &["/w/a.png"]), words("words of B", &["/w/b.png"]));
        write_chat_draft_in(dir, &b_keys, &b_words).unwrap();
        write_chat_draft_in(dir, &a_keys, &a_words).unwrap();
        let a = || switch(dir, &a_keys, &a_words, 61, 71, &[("waits for A", &["/w/wait-a.png"])]);
        let b = || switch(dir, &b_keys, &b_words, 62, 72, &[("waits for B", &["/w/wait-b.png"])]);
        if holder_first {
            a();
            b();
        } else {
            b();
            a();
        }
        assert_eq!(under(dir, &pane(72)), said("waits for B\n\nwords of B", &["/w/wait-b.png", "/w/b.png"]), "{label}: B's pane has B's words and files, and none of A's");
        assert_eq!(under(dir, &pane(71)), said("waits for A\n\nwords of A", &["/w/wait-a.png", "/w/a.png"]), "{label}: A's pane has A's, and none of B's");
    }
}
