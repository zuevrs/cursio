//! What stood in front of the field's own words when a draft was kept (`Front`) goes to the disk with the draft that files make a structured one, and is read back as it was. A draft of plain
//! words has no place for it, a draft written before it existed reads as one with none, and a draft that is too large for its file gives it up before anything else.

use super::*;
use crate::testkit::scratch;

fn of_files(text: &str, files: &[&str], front: Option<Front>) -> ChatDraft {
    ChatDraft { text: text.into(), files: files.iter().map(|file| file.to_string()).collect(), front, ..Default::default() }
}

#[test]
fn the_mark_of_what_stood_in_front_is_written_with_the_draft_and_read_back_as_it_was() {
    let state = scratch::fresh("draft-front-round");
    let keys = vec!["chat-session::front-round".to_string()];
    let front = Front { text: "the draft".into(), files: vec!["/tmp/a.txt".into()] };
    let draft = of_files("the draft\n\nthe reply", &["/tmp/a.txt", "/tmp/b.txt"], Some(front));
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
}

#[test]
fn a_mark_of_files_alone_is_kept_as_well() {
    let state = scratch::fresh("draft-front-files");
    let keys = vec!["chat-session::front-files".to_string()];
    let front = Front { text: String::new(), files: vec!["/tmp/a.txt".into()] };
    let draft = of_files("the reply", &["/tmp/a.txt"], Some(front));
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
}

#[test]
fn a_draft_of_words_alone_is_plain_words_and_leaves_no_mark() {
    let state = scratch::fresh("draft-front-plain");
    let keys = vec!["chat-session::front-plain".to_string()];
    let front = Front { text: "the draft".into(), files: Vec::new() };
    let draft = ChatDraft { text: "the draft\n\nthe reply".into(), front: Some(front), ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    assert_eq!(fs::read(draft_path(&state, &keys[0])).unwrap(), b"the draft\n\nthe reply", "the file is the words, as ever");
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!((back.text.as_str(), back.front), ("the draft\n\nthe reply", None));
}

#[test]
fn a_draft_with_no_mark_is_written_without_a_word_for_it_and_one_that_an_older_build_wrote_reads_as_none() {
    let state = scratch::fresh("draft-front-older");
    let keys = vec!["chat-session::front-older".to_string()];
    let draft = of_files("words", &["/tmp/a.txt"], None);
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let bytes = fs::read(draft_path(&state, &keys[0])).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("front"), "a file that has no mark does not name one");
    // The file as a build that knew no mark wrote it.
    let older = [CHAT_DRAFT_HEADER, br#"{"text":"words","files":["/tmp/a.txt"]}"#].concat();
    fs::write(draft_path(&state, &keys[0]), older).unwrap();
    assert_eq!(read_chat_draft_in(&state, &keys), Some(draft));
}

#[test]
fn a_draft_too_large_for_its_file_gives_up_the_mark_first_and_keeps_its_words_and_files() {
    let state = scratch::fresh("draft-front-large");
    let keys = vec!["chat-session::front-large".to_string()];
    // Letters that a file spells with six bytes each: the most that a draft may hold takes nearly all of the room of its file, and the same words again as the mark do not fit beside them.
    let in_front = "\u{1}".repeat(20_000);
    let rest = "\u{1}".repeat(DRAFT_MAX_BYTES - in_front.len() - 2);
    let text = format!("{in_front}\n\n{rest}");
    assert_eq!(text.len(), DRAFT_MAX_BYTES, "the words are as many as a draft holds");
    let front = Front { text: in_front, files: vec!["/tmp/a.txt".into()] };
    let draft = of_files(&text, &["/tmp/a.txt"], Some(front));
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
    assert_eq!(back.front, None, "the mark is what is left out");
    assert!(back.text == text, "{} of {} bytes of words came back", back.text.len(), text.len());
    assert_eq!(back.files, ["/tmp/a.txt"], "and the file");
}
