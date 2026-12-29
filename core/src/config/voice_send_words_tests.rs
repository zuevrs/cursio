//! The words that send what was dictated (`voice.send_words`, `dictation/send_words.rs`, b3379): a key of the table `[voice]` that a person's own file may carry, read forgivingly and
//! tidied as the names of the computers are. Nothing named, which is what a file that says nothing gives, is none, and then only `send` presses Return; a key of the wrong kind is
//! left out and nothing else is; what Settings writes is that one key, in place.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_has_no_send_word() {
    assert!(Config::parse("").unwrap().voice.send_words.is_empty());
    assert!(Config::default().voice.send_words.is_empty());
    assert!(Config::parse(TEMPLATE).unwrap().voice.send_words.is_empty(), "the template names the key empty");
}

#[test]
fn the_words_are_read_as_they_are_written_and_tidied_as_names_are() {
    let config = Config::parse("[voice]\nsend_words = [\"send\", \"submit\"]\n").unwrap();
    assert_eq!(config.voice.send_words, ["send", "submit"]);
    let config = Config::parse("[voice]\nsend_words = [\" send \", \"\", \"submit\", \"send\"]\n").unwrap();
    assert_eq!(config.voice.send_words, ["send", "submit"], "the blanks are cut off, an empty word and a repeat are dropped");
    assert!(config.voice.enabled && !config.voice.send, "the other keys of the table are what they were");
}

#[test]
fn a_key_of_the_wrong_kind_is_left_out_and_the_keys_beside_it_are_read() {
    for wrong in ["send_words = 3", "send_words = \"send\"", "send_words = [1, 2]", "send_words = true"] {
        let (config, left_out) = Config::parse_keeping_the_good_keys(&format!("[voice]\n{wrong}\nsend = true\n")).unwrap();
        assert!(config.voice.send_words.is_empty(), "{wrong}");
        assert!(config.voice.send, "{wrong}: the key beside it is used");
        assert!(!left_out.is_empty() && left_out.iter().all(|one| one.key.starts_with("voice.send_words")), "{wrong}: {left_out:?}");
    }
}

#[test]
fn what_settings_writes_is_the_one_key_of_the_table_in_place() {
    let start = "[voice]\nsend = true\n";
    let after = apply(start, &Pick::DictationSendWords(vec!["send".into(), "go ahead".into()]).changes()).unwrap();
    assert!(after.contains("send_words = [\"send\", \"go ahead\"]"), "{after}");
    let config = Config::parse(&after).unwrap();
    assert!(config.voice.send, "the switch beside it is not touched: {after}");
    assert_eq!(config.voice.send_words, ["send", "go ahead"]);
    // Taken off again, the same key changes in place and nothing is added to the file.
    let again = apply(&after, &Pick::DictationSendWords(Vec::new()).changes()).unwrap();
    assert_eq!(again.matches("send_words").count(), 1, "{again}");
    assert!(Config::parse(&again).unwrap().voice.send_words.is_empty(), "{again}");
    // A file with no table of dictation yet gets one.
    let made = apply("", &Pick::DictationSendWords(vec!["send".into()]).changes()).unwrap();
    assert_eq!(Config::parse(&made).unwrap().voice.send_words, ["send"], "{made}");
}

#[test]
fn the_template_names_the_key_empty_in_the_table_of_dictation_and_the_reference_says_what_it_does() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# send_words = []").count(), 1);
    assert!(at("# [voice]") < at("# send_words") && at("# send_words") < at("# The rail:"), "it stands in the table of dictation");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[voice]` |")).expect("the table has a row for [voice]");
    for word in ["`send_words`", "presses Return", "not typed", "spaces and punctuation"] {
        assert!(row.contains(word), "the row of [voice] in REFERENCE.md does not say {word}");
    }
}
