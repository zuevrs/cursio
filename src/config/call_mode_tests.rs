//! How the wave button begins a spoken conversation (`voice.call_mode`): a key of the table `[voice]` that holds the way the person chose last. A file that says nothing begins it hands-free, the
//! word of the file is read as it is written, a word that is none of the two is left out and the keys beside it are read, and what the menu of the wave or the gear of the strip writes is that
//! one key, in place. Nothing in the file ever begins a conversation or opens a microphone: it is only what the next press does.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_begins_a_conversation_hands_free() {
    for config in [Config::parse("").unwrap(), Config::default(), Config::parse(TEMPLATE).unwrap()] {
        assert_eq!(config.voice.call_mode, CallMode::HandsFree);
        assert!(config.voice.call_mode.is_hands_free());
    }
}

#[test]
fn the_way_is_read_as_it_is_written_and_the_keys_beside_it_are_read_too() {
    let hold = Config::parse("[voice]\ncall_mode = \"hold\"\nsend = true\n").unwrap();
    assert_eq!(hold.voice.call_mode, CallMode::Hold);
    assert!(!hold.voice.call_mode.is_hands_free());
    assert!(hold.voice.send, "the other keys of the table are read");
    assert_eq!(Config::parse("[voice]\ncall_mode = \"hands-free\"\n").unwrap().voice.call_mode, CallMode::HandsFree);
}

#[test]
fn a_word_that_is_no_way_is_left_out_and_the_keys_beside_it_are_read() {
    let (config, left_out) = Config::parse_keeping_the_good_keys("[voice]\ncall_mode = \"always\"\nspeech_voice = \"x\"\n").unwrap();
    assert_eq!(config.voice.call_mode, CallMode::HandsFree);
    assert_eq!(config.voice.speech_voice, "x");
    assert!(left_out.iter().any(|one| one.key.starts_with("voice.call_mode")), "{left_out:?}");
}

#[test]
fn what_is_written_is_the_one_key_in_place_and_reads_back_as_what_was_chosen() {
    let start = "[voice]\nsend = true\n";
    for mode in [CallMode::Hold, CallMode::HandsFree] {
        let written = apply(start, &Pick::CallMode(mode).changes()).unwrap();
        assert!(written.contains(&format!("call_mode = \"{}\"", mode.word())), "{written}");
        assert!(written.contains("send = true"), "the keys beside it stay: {written}");
        assert_eq!(Config::parse(&written).unwrap().voice.call_mode, mode);
    }
    assert_eq!(CallMode::of(true), CallMode::HandsFree);
    assert_eq!(CallMode::of(false), CallMode::Hold);
}

#[test]
fn the_template_says_the_key_at_its_default_and_the_reference_names_it() {
    let line = crate::testkit::small::template_line("call_mode");
    let read = Config::parse(&format!("[voice]\n{line}")).unwrap();
    assert_eq!(read.voice.call_mode, CallMode::default(), "the template's line is the default");
    assert!(REFERENCE.contains("`call_mode`"), "call_mode is in the reference");
}
