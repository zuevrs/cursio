//! What a person writes in a Thread arrives at the program that runs the agent as it was written: the window says it as a command (`chat::input_command`: JSON inside an operating system command), the pane carries it
//! as bytes, and the decoder gives it back whole, whatever the words hold (a NUL, an escape, a bell, a string terminator, a lone return, a letter one byte of which is a terminator of eight bits) and however the bytes
//! arrive in pieces.

use super::*;
use crate::chat::{self, Input};
use crate::testkit::hostile;

/// What the program makes of `bytes` that come in pieces of `piece` bytes: the one command that came, read as the input that it is.
fn heard(bytes: &[u8], piece: usize) -> Option<Input> {
    let mut decoder = Decoder::default();
    let keys: Vec<Key> = bytes.chunks(piece).flat_map(|chunk| decoder.feed(chunk)).collect();
    match keys.as_slice() {
        [Key::Chat(json)] => chat::input_of(json),
        _ => None,
    }
}

#[test]
fn a_message_of_any_words_comes_whole_to_the_program_in_whatever_pieces_its_bytes_come() {
    for (name, text) in hostile::texts() {
        let said = Input::Say { text: text.clone(), files: vec!["/tmp/a \"b\"\n\u{1b}.txt".to_string()] };
        let command = chat::input_command(&said);
        for piece in [1, 2, 3, 7, 64, 4096, command.len()] {
            assert_eq!(heard(command.as_bytes(), piece), Some(said.clone()), "`{name}` in pieces of {piece}");
        }
    }
}

#[test]
fn the_longest_message_that_a_window_sends_comes_whole_to_the_program() {
    // The capital Em of Russian is the bytes 0xD0 0x9C, and a line break is two bytes in JSON: a decoder that took one byte of a letter for a terminator, or lost a place in the escapes, would cut this.
    let said = |count: usize| Input::Say { text: "\u{41c}\n".repeat(count), files: Vec::new() };
    let (mut fits, mut over) = (0, MOST_SAID);
    while over - fits > 1 {
        let middle = (fits + over) / 2;
        if chat::too_long_to_say(&said(middle)) {
            over = middle;
        } else {
            fits = middle;
        }
    }
    assert!(fits > 1000, "{fits} lines are the most that is sent");
    let longest = said(fits);
    let command = chat::input_command(&longest);
    for piece in [4096, 1 << 16, command.len()] {
        assert_eq!(heard(command.as_bytes(), piece), Some(longest.clone()), "in pieces of {piece}");
    }
}
