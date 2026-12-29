//! A draft takes what the field takes. The field holds a hundred KiB of words before it folds them over a chip, and a megabyte where they were asked for as they are (⇧⌘V), and a draft that held
//! sixty-four KiB gave back the first of them at the next start: the end of what was written was gone, and nothing was said.

use super::*;
use crate::testkit::{hostile, scratch};

/// Words of lines, with letters of two bytes among them, as many bytes as asked and cut between whole clusters.
fn prose(bytes: usize) -> String {
    let long = hostile::long_of("Привет, мир! The quick brown fox jumps over the lazy dog, and says a little more.\n", bytes);
    crate::graphemes::head_bytes(&long, bytes).to_string()
}

#[test]
fn a_draft_of_as_many_bytes_as_the_field_takes_as_words_is_read_back_whole() {
    let keys = vec!["chat-session::whole-words".to_string()];
    // A little over what a draft held before (64 KiB), a little under where a field folds its words, and the megabyte that a field takes as they are.
    for bytes in [70 * 1024, 100 * 1024 - 1_000, DRAFT_MAX_BYTES] {
        let state = scratch::fresh("draft-whole");
        let words = prose(bytes);
        assert!(words.len() > 64 * 1024 && words.len() <= DRAFT_MAX_BYTES, "the words are {} bytes", words.len());
        write_draft_in(&state, &keys, &words).unwrap();
        let back = read_draft_in(&state, &keys).expect("the draft is read");
        assert!(back == words, "{} of {} bytes came back as a plain draft", back.len(), words.len());
        let with_a_file = ChatDraft { text: words.clone(), files: vec!["/tmp/shot.png".into()], ..Default::default() };
        write_chat_draft_in(&state, &keys, &with_a_file).unwrap();
        let back = read_chat_draft_in(&state, &keys).expect("the draft is read");
        assert!(back == with_a_file, "{} of {} bytes came back with a file beside them", back.text.len(), words.len());
    }
}

#[test]
fn two_pastes_fit_even_when_json_would_expand_every_byte() {
    let state = scratch::fresh("two-pastes");
    let keys = vec!["large".to_owned()];
    let first = "\x1b".repeat(DRAFT_MAX_BYTES);
    let text = format!("{first}\n\n{first}");
    let draft = ChatDraft { text, files: vec!["shot.png".into()], front: Some(Front { text: first, files: vec![] }), ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    assert!(fs::metadata(draft_path(&state, &keys[0])).unwrap().len() <= DRAFT_FILE_MAX_BYTES as u64);
    let back = read_chat_draft_in(&state, &keys).unwrap();
    assert!(back.text == draft.text);
    assert_eq!(back.files, draft.files);
}

#[test]
fn two_pastes_reject_an_invalid_length_or_incomplete_record() {
    for size in [0_u32, 1, (LONG_CHAT_MAX + 1) as u32, u32::MAX] {
        assert!(read_long_chat(&size.to_le_bytes()).is_none());
    }
    let mut body = ((LONG_CHAT_MAX + 1) as u32).to_le_bytes().to_vec();
    body.resize(4 + LONG_CHAT_MAX + 1, b'x');
    body.extend_from_slice(b"{}");
    assert!(read_long_chat(&body).is_none());
}

#[test]
fn two_pastes_keep_the_v1_text_files_and_front_for_a_rollback() {
    let state = scratch::fresh("two-pastes-rollback");
    let keys = vec!["large".to_owned()];
    let first = "a".repeat(600_000);
    let text = format!("{first}\n\n{}", "b".repeat(600_000));
    let files = vec!["first.txt".to_owned()];
    let front = Some(Front { text: first, files: files.clone() });
    let draft = ChatDraft { text, files, front, ..Default::default() };
    write_chat_draft_in(&state, &keys, &draft).unwrap();
    let raw = fs::read(draft_path(&state, &keys[0])).unwrap();
    let old: ChatDraft = serde_json::from_slice(raw.strip_prefix(CHAT_DRAFT_HEADER).unwrap()).unwrap();
    assert!(old == draft);
    assert_eq!(cap_draft_str(&old.text, DRAFT_MAX_BYTES).len(), DRAFT_MAX_BYTES);
    assert!(read_chat_draft_in(&state, &keys).unwrap() == draft);

    // An unmarked V1 file, even one containing more text than the writer allowed, keeps its old limit.
    let mut unmarked = CHAT_DRAFT_HEADER.to_vec();
    serde_json::to_writer(&mut unmarked, &old).unwrap();
    crate::atomic_file::write_quick(&draft_path(&state, &keys[0]), &unmarked, crate::atomic_file::PRIVATE).unwrap();
    let back = read_chat_draft_in(&state, &keys).unwrap();
    assert!(back.text == cap_draft_str(&draft.text, DRAFT_MAX_BYTES));
    assert!(back.files == draft.files && back.front == draft.front);
}
