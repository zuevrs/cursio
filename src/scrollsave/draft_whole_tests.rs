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
