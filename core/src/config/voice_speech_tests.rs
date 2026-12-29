//! The voice that reads a reply (`voice.speech_voice`, `voice.speech_rate`): two keys of the table `[voice]`. A file that says nothing leaves the Mac its own voice at its own pace, a key of
//! the wrong kind is left out and the keys beside it are read, and what Settings writes is that one key, in place.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_leaves_the_mac_its_own_voice_and_pace() {
    for config in [Config::parse("").unwrap(), Config::default(), Config::parse(TEMPLATE).unwrap()] {
        assert_eq!(config.voice.speech_voice, "");
        assert_eq!(config.voice.speech_rate, SpeechRate::Normal);
    }
}

#[test]
fn the_voice_and_the_pace_are_read_as_they_are_written() {
    let config = Config::parse("[voice]\nspeech_voice = \"com.apple.voice.compact.en-US.Samantha\"\nspeech_rate = \"fast\"\n").unwrap();
    assert_eq!(config.voice.speech_voice, "com.apple.voice.compact.en-US.Samantha");
    assert_eq!(config.voice.speech_rate, SpeechRate::Fast);
    assert!(config.voice.enabled, "the other keys of the table are what they were");
}

#[test]
fn a_pace_that_is_no_word_of_the_list_is_left_out_and_the_keys_beside_it_are_read() {
    let (config, left_out) = Config::parse_keeping_the_good_keys("[voice]\nspeech_rate = \"ludicrous\"\nspeech_voice = \"x\"\n").unwrap();
    assert_eq!(config.voice.speech_rate, SpeechRate::Normal);
    assert_eq!(config.voice.speech_voice, "x");
    assert!(left_out.iter().any(|one| one.key.starts_with("voice.speech_rate")), "{left_out:?}");
}

#[test]
fn what_settings_writes_is_the_one_key_in_place_and_the_macs_own_voice_takes_the_line_out() {
    let start = "[voice]\nsend = true\n";
    let slow = apply(start, &Pick::SpeechRate(SpeechRate::Slow).changes()).unwrap();
    assert!(slow.contains("speech_rate = \"slow\""), "{slow}");
    let named = apply(&slow, &Pick::SpeechVoice("com.example.Voice".into()).changes()).unwrap();
    assert!(named.contains("speech_voice = \"com.example.Voice\""), "{named}");
    let cleared = apply(&named, &Pick::SpeechVoice(String::new()).changes()).unwrap();
    assert!(!cleared.contains("speech_voice"), "{cleared}");
    assert!(cleared.contains("speech_rate = \"slow\"") && cleared.contains("send = true"), "the keys beside it stay: {cleared}");
}

#[test]
fn the_reference_and_the_template_name_both_keys() {
    for key in ["speech_voice", "speech_rate"] {
        assert!(REFERENCE.contains(key), "{key} in the reference");
        assert!(TEMPLATE.contains(key), "{key} in the template");
    }
}

#[test]
fn a_local_call_voice_is_opt_in_and_the_two_paths_are_kept_separately() {
    for config in [Config::default(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.voice.piper_binary.is_empty() && config.voice.piper_model.is_empty());
    }
    let config = Config::parse("[voice]\npiper_binary = '/opt/piper'\npiper_model = '/voices/my voice.onnx'\n").unwrap();
    assert_eq!(config.voice.piper_binary, "/opt/piper");
    assert_eq!(config.voice.piper_model, "/voices/my voice.onnx");
}
