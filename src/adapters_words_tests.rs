//! The words after `cursio adapters VERB`: the names that a verb takes are read, and a word that it has no use for is not dropped in silence (`install claude codex` read
//! `claude` and said nothing of `codex`, and `list claude` listed them all).

use super::*;

fn surplus(line: &str) -> Option<String> {
    let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    let words: Vec<&String> = words.iter().collect();
    surplus_word(&words).cloned()
}

#[test]
fn a_second_name_is_not_read_in_silence() {
    assert_eq!(surplus("install claude codex").as_deref(), Some("codex"));
    assert_eq!(surplus("update claude codex pi").as_deref(), Some("codex"));
    assert_eq!(surplus("path claude codex").as_deref(), Some("codex"));
}

#[test]
fn a_verb_that_takes_no_name_is_not_given_one_to_ignore() {
    assert_eq!(surplus("list claude").as_deref(), Some("claude"));
    assert_eq!(surplus("help install").as_deref(), Some("install"));
}

#[test]
fn the_words_that_the_usage_shows_are_all_read() {
    for line in ["", "list", "install", "install claude", "update", "update pi", "path claude", "help"] {
        assert_eq!(surplus(line), None, "{line}");
    }
}

#[test]
fn a_word_that_is_no_verb_is_left_to_be_told_so() {
    assert_eq!(surplus("claude codex"), None);
    assert_eq!(surplus("frobnicate a b"), None);
}
