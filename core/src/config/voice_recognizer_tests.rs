//! The recognizer that hears the person (`voice.recognizer`): one key of the table `[voice]`. A file that says nothing leaves the system's own recognizer, a word that is neither is left out and
//! the keys beside it are read, and what Settings writes is that one key, in place.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_leaves_the_systems_own_recognizer() {
    for config in [Config::parse("").unwrap(), Config::default(), Config::parse(TEMPLATE).unwrap(), Config::parse("[voice]\nenabled = true\n").unwrap()] {
        assert_eq!(config.voice.recognizer, VoiceRecognizer::System);
    }
}

#[test]
fn the_choice_is_read_as_it_is_written() {
    let local = Config::parse("[voice]\nrecognizer = \"local\"\nsend = true\n").unwrap();
    assert_eq!(local.voice.recognizer, VoiceRecognizer::Local);
    assert!(local.voice.send, "the other keys of the table are what the file says");
    let system = Config::parse("[voice]\nrecognizer = \"system\"\n").unwrap();
    assert_eq!(system.voice.recognizer, VoiceRecognizer::System);
}

#[test]
fn a_word_that_names_no_recognizer_is_left_out_and_the_keys_beside_it_are_read() {
    let (config, left_out) = Config::parse_keeping_the_good_keys("[voice]\nrecognizer = \"cloud\"\nspeech_voice = \"x\"\n").unwrap();
    assert_eq!(config.voice.recognizer, VoiceRecognizer::System, "a word that is no choice does not turn the other one on");
    assert_eq!(config.voice.speech_voice, "x");
    assert!(left_out.iter().any(|one| one.key.starts_with("voice.recognizer")), "{left_out:?}");
}

#[test]
fn what_settings_writes_is_the_one_key_in_place() {
    let start = "[voice]\nsend = true\n";
    let local = apply(start, &Pick::DictationRecognizer(VoiceRecognizer::Local).changes()).unwrap();
    assert!(local.contains("recognizer = \"local\""), "{local}");
    assert!(local.contains("send = true"), "the keys beside it stay: {local}");
    assert_eq!(Config::parse(&local).unwrap().voice.recognizer, VoiceRecognizer::Local);
    let back = apply(&local, &Pick::DictationRecognizer(VoiceRecognizer::System).changes()).unwrap();
    assert!(back.contains("recognizer = \"system\"") && back.contains("send = true"), "{back}");
    assert_eq!(Config::parse(&back).unwrap().voice.recognizer, VoiceRecognizer::System);
}

#[test]
fn the_words_of_the_file_are_the_words_that_are_read_back() {
    for kind in [VoiceRecognizer::System, VoiceRecognizer::Local] {
        let text = format!("[voice]\nrecognizer = \"{}\"\n", kind.word());
        assert_eq!(Config::parse(&text).unwrap().voice.recognizer, kind);
    }
}

#[test]
fn the_reference_and_the_template_name_the_key() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[voice]`")).expect("the row of [voice]");
    assert!(row.contains("`recognizer`"), "the key is listed in the row of its table");
    assert!(TEMPLATE.contains("# recognizer = \"system\""), "the key is in the template");
}
