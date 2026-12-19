//! A choice of the way that a call begins in, made in the Settings over a file that holds a word that is no way (`call_mode_tests.rs` holds the word that is left out and read as hands-free): the
//! choice writes the key where it stands and the file reads well from then on, with the comment after the old word, the keys beside it and the other tables as they were. Nothing here reads a
//! person's file.

use super::*;
use crate::config_edit::{Pick, apply};

/// A file edited by hand: the label of the Settings typed where the word belongs, a comment after it, good keys beside it and another table below.
const LABEL_TYPED: &str = "# my settings\n[voice]\nenabled = true\ncall_mode = \"hold to talk\" # tried\nspeech_voice = \"Samantha\"\nspeech_rate = \"fast\"\n\n[notifications]\nenabled = true\n";

/// The same with a word that is none of the two ways.
const NO_SUCH_WAY: &str = "# my settings\n[voice]\nenabled = true\ncall_mode = \"sometimes\" # tried\nspeech_voice = \"Samantha\"\nspeech_rate = \"fast\"\n\n[notifications]\nenabled = true\n";

/// The lines of a file that are not the line of the key.
fn lines_beside_the_key(text: &str) -> Vec<String> {
    text.lines().filter(|line| !line.contains("call_mode")).map(str::to_string).collect()
}

#[test]
fn a_file_with_a_word_that_is_no_way_is_read_by_its_good_keys_until_a_choice_mends_it() {
    for file in [LABEL_TYPED, NO_SUCH_WAY] {
        assert!(Config::parse(file).is_err(), "the file is refused as a whole by the strict reader:\n{file}");
        let (config, left_out) = Config::parse_keeping_the_good_keys(file).expect("the file is TOML");
        assert_eq!(left_out.len(), 1, "one value is left out and the others are read: {left_out:?}");
        assert!(left_out[0].key.contains("call_mode"), "{left_out:?}");
        assert_eq!(config.voice.call_mode, CallMode::HandsFree, "what is left out begins a call by itself, as a file that says nothing does");
        assert_eq!((config.voice.speech_voice.as_str(), config.voice.speech_rate, config.voice.enabled), ("Samantha", SpeechRate::Fast, true), "the keys beside it are read");
    }
}

#[test]
fn a_choice_over_a_word_that_is_no_way_replaces_it_where_it_stands_and_leaves_the_rest_as_it_was() {
    for file in [LABEL_TYPED, NO_SUCH_WAY] {
        for mode in [CallMode::Hold, CallMode::HandsFree] {
            let written = apply(file, &Pick::CallMode(mode).changes()).expect("the file is TOML, which is all that a choice asks of it");
            assert_eq!(written.matches("call_mode").count(), 1, "the one key, and not a second beside the first:\n{written}");
            assert_eq!(Config::parse(&written).expect("the whole file is read now").voice.call_mode, mode, "{written}");
            let (_, left_out) = Config::parse_keeping_the_good_keys(&written).expect("the file is TOML");
            assert!(left_out.is_empty(), "nothing is left out of it any more: {left_out:?}");
            assert_eq!(lines_beside_the_key(&written), lines_beside_the_key(file), "only the line of the key changed:\n{written}");
            assert!(written.contains("# tried"), "and the comment after the old word is still there:\n{written}");
        }
    }
}

#[test]
fn a_choice_after_a_choice_leaves_the_one_key_reading_the_last_and_keeps_what_the_file_had() {
    let mut text = "[voice]\nenabled = true\nspeech_voice = \"Samantha\"\n".to_string();
    for mode in [CallMode::Hold, CallMode::HandsFree, CallMode::Hold, CallMode::HandsFree] {
        text = apply(&text, &Pick::CallMode(mode).changes()).expect("a choice is written");
        assert_eq!(text.matches("call_mode").count(), 1, "{text}");
        assert_eq!(Config::parse(&text).expect("a config").voice.call_mode, mode, "{text}");
    }
    assert!(text.contains("enabled = true") && text.contains("speech_voice = \"Samantha\""), "{text}");
}
