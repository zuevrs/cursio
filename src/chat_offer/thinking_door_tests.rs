//! The words that refuse `/thinking` in a Thread of OpenCode (b4770). Its screen's `/thinking` shows or hides the thinking, and a Thread has no level of it to set; the level that a person who types it
//! wants is OpenCode's `/variants`, a command of its screen that the Thread says where it is. A refusal that sends a person to a command is only as good as the command it names, so these tests read the
//! refusal for the names of commands in it and ask `said` what each is.

use super::screen_lists_tests::{ADVERTISED, thread_of};
use super::*;
use crate::vendors::VendorId;

/// The commands that a refusal names: each word of it that begins with a slash, as a bare name, less the one that was typed.
fn named_in(words: &str, typed: &str) -> Vec<String> {
    words
        .split_whitespace()
        .filter_map(|word| word.strip_prefix('/'))
        .map(|name| name.trim_matches(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).to_ascii_lowercase())
        .filter(|name| !name.is_empty() && name != typed)
        .collect()
}

#[test]
fn the_refusal_of_thinking_in_an_opencode_thread_names_the_command_of_its_screen_that_sets_the_level() {
    let talk = thread_of(VendorId::OpenCode.spec(), &ADVERTISED);
    let Said::Cannot(words) = said(&talk, &[], "/thinking") else { panic!("{:?}", said(&talk, &[], "/thinking")) };
    let named = named_in(&words, "thinking");
    assert!(named.iter().any(|name| name == "variants"), "OpenCode's level is its /variants, and the refusal says so: {words:?}");
    for name in &named {
        assert!(matches!(said(&talk, &[], &format!("/{name}")), Said::Away(away) if away == name), "/{name} is named by the refusal, and it is a door: {words:?}");
    }
}

#[test]
fn a_refusal_of_thinking_where_no_command_of_the_screen_sets_the_level_names_none() {
    // Codex's screen has no such command: its refusal says that it has no level to set, and names no command that would be words for its model.
    let talk = thread_of(VendorId::Codex.spec(), &ADVERTISED);
    let Said::Cannot(words) = said(&talk, &[], "/thinking") else { panic!("{:?}", said(&talk, &[], "/thinking")) };
    assert!(named_in(&words, "thinking").is_empty(), "{words:?}");
}
