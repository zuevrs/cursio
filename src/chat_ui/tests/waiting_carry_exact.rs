//! The messages that waited, carried into the saved draft of the pane that takes the Thread's place when its form changes (`ChatView::carry_waiting_messages`), leave what the draft held as it was: its
//! words to the byte (no blank line, indent or letter is cut), each chip on the same letters (the places are bytes, so letters of many bytes are the case that moves them wrongly), a picture that a message
//! placed in its words a chip at its place, and every file that came. The drafts are the test's own, in a folder of their own, and no window is made.

use crate::chat_ui::ChatView;
use crate::scrollsave::{ChatDraft, SavedChip, read_chat_draft_in, write_chat_draft_in};
use std::path::Path;

const SESSION: &str = "chat-session::exact";

fn pane(number: u32) -> String {
    format!("chat-pane::{number}")
}

fn words(text: &str, files: &[&str]) -> ChatDraft {
    ChatDraft { text: text.into(), files: files.iter().map(|file| file.to_string()).collect(), ..Default::default() }
}

fn waited(messages: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    messages.iter().map(|(text, files)| (text.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

fn chip(start: usize, end: usize, id: &str, label: &str) -> SavedChip {
    SavedChip { start, end, id: id.into(), label: label.into() }
}

/// What the pane that takes the place holds after the Thread's own draft went on to it and the messages that waited were carried in front of it, as the window does it in a switch of form.
fn carried(label: &str, saved: &ChatDraft, waiting: &[(&str, &[&str])]) -> ChatDraft {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    let dir: &Path = drafts.path();
    write_chat_draft_in(dir, &[SESSION.to_string(), pane(61)], saved).unwrap();
    ChatView::carry_draft("", 61, 71);
    ChatView::carry_waiting_messages("", 71, Some("exact"), &waited(waiting)).expect("the messages are kept");
    read_chat_draft_in(dir, &[pane(71)]).expect("a draft is under the pane")
}

#[test]
fn a_chip_of_the_draft_stays_on_the_letters_it_stood_on_when_messages_come_in_front_of_its_words() {
    let mut saved = words("look at @src/lib.rs now", &[]);
    saved.chips = vec![chip(8, 19, "file:/p/src/lib.rs", "src/lib.rs")];
    let after = carried("exact-chip", &saved, &[("first", &[])]);
    assert_eq!(after.text, "first\n\nlook at @src/lib.rs now");
    assert_eq!(after.chips, vec![chip(15, 26, "file:/p/src/lib.rs", "src/lib.rs")]);
    assert_eq!(&after.text[15..26], "@src/lib.rs", "the chip is on the words that it stood for");
}

#[test]
fn the_words_of_the_draft_are_kept_to_the_byte() {
    let after = carried("exact-bytes", &words("  indented line\n  second\n\n", &[]), &[("first", &[])]);
    assert_eq!(after.text, "first\n\n  indented line\n  second\n\n", "the indent and the blank lines at the end are the draft's");
}

#[test]
fn a_message_that_waited_comes_with_the_indent_of_its_first_line() {
    let after = carried("exact-indent", &words("typed", &[]), &[("  fn main() {\n  }\n", &[])]);
    assert_eq!(after.text, "  fn main() {\n  }\n\ntyped");
}

#[test]
fn the_places_of_the_chips_are_bytes_and_not_letters() {
    let waiting = "h\u{e9}llo \u{2713} \u{65e5}\u{672c}\u{8a9e}";
    let mut saved = words("caf\u{e9} \u{2615} @\u{fc}", &[]);
    let at = "caf\u{e9} \u{2615} ".len();
    saved.chips = vec![chip(at, at + "@\u{fc}".len(), "mention:\u{fc}", "\u{fc}")];
    let after = carried("exact-letters", &saved, &[(waiting, &[])]);
    let shift = waiting.len() + 2;
    assert_eq!(after.chips, vec![chip(at + shift, at + shift + "@\u{fc}".len(), "mention:\u{fc}", "\u{fc}")]);
    assert_eq!(&after.text[after.chips[0].start..after.chips[0].end], "@\u{fc}");
}

#[test]
fn a_picture_that_a_message_placed_in_its_words_is_a_chip_at_its_place_and_the_draft_goes_on_after_it() {
    let after = carried(
        "exact-pictures",
        &words("typed", &["/w/own.png"]),
        &[("see [Attachment 1] and [Attachment 2]", &["/w/a.png", "/w/b.png"]), ("next [Attachment 1]", &["/w/c.png"])],
    );
    assert_eq!(after.text, "see [Attachment] and [Attachment]\n\nnext [Attachment]\n\ntyped", "the labels are chips, which the field draws as the pictures");
    assert_eq!(after.files, ["/w/a.png", "/w/b.png", "/w/c.png", "/w/own.png"]);
    let at: Vec<(&str, &str)> = after.chips.iter().map(|chip| (chip.id.as_str(), &after.text[chip.start..chip.end])).collect();
    assert_eq!(at, [("attach:/w/a.png", "[Attachment]"), ("attach:/w/b.png", "[Attachment]"), ("attach:/w/c.png", "[Attachment]")]);
}

#[test]
fn entries_with_nothing_in_them_leave_no_trace_and_their_files_still_come() {
    let after = carried("exact-empty", &words("typed", &["/w/own.txt"]), &[("", &[]), ("  \n ", &["/w/x.txt"]), ("real", &[])]);
    assert_eq!(after.text, "real\n\ntyped");
    assert_eq!(after.files, ["/w/x.txt", "/w/own.txt"], "the file of an entry with no words comes, and the draft's own stays after it");
}

#[test]
fn every_file_is_carried_whatever_a_message_carries_and_each_once() {
    let nine: Vec<String> = (1..=9).map(|n| format!("/w/q{n}.txt")).collect();
    let nine_refs: Vec<&str> = nine.iter().map(String::as_str).collect();
    let after = carried("exact-nine", &words("typed", &["/w/own1.txt", "/w/q3.txt", "/w/own2.txt"]), &[("one", &nine_refs)]);
    let mut want = nine.clone();
    want.extend(["/w/own1.txt".to_string(), "/w/own2.txt".to_string()]);
    assert_eq!(after.files, want, "eleven files are in the draft: the field that reads it puts the ones past what a message carries aside, and none is let go of here");
}

#[test]
fn messages_that_bring_nothing_write_nothing_under_any_key() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("exact-nothing");
    let dir = drafts.path();
    let (own, other) = (words("words of the pane", &["/w/a.txt"]), words("words of another thread of the session", &["/w/b.txt"]));
    write_chat_draft_in(dir, &[SESSION.to_string()], &other).unwrap();
    write_chat_draft_in(dir, &[pane(71)], &own).unwrap();
    ChatView::carry_waiting_messages("", 71, Some("exact"), &waited(&[("", &[]), ("   ", &[])])).expect("the messages are kept");
    assert_eq!(read_chat_draft_in(dir, &[pane(71)]), Some(own));
    assert_eq!(read_chat_draft_in(dir, &[SESSION.to_string()]), Some(other), "the key of the session is another thread's and is not written for nothing");
}
