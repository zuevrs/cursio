//! Tests only: the word with which an agent's own screen takes its first message on the command line (`first_words_flag`) is the word of its card (`initial_prompt_flag`), and the list of programs
//! says nothing of its own, so an agent that is added is given the line that reads a long first message from a file with no line of this file.

use super::first_words_flag;
use crate::vendors::{VendorId, all, with_tenth};

#[test]
fn the_word_for_a_first_message_is_what_the_card_of_the_program_says_for_every_card() {
    for &vendor in all() {
        let card = vendor.spec();
        assert_eq!(first_words_flag(card.tui_binary), card.initial_prompt_flag, "{}: its program {}", card.key, card.tui_binary);
        // The other programs of a card are not its own screen (the adapters that speak ACP): none of them takes a first message on a line.
        for program in card.binaries.iter().filter(|program| **program != card.tui_binary) {
            assert_eq!(first_words_flag(program), None, "{}: its program {program}", card.key);
        }
    }
    // A program that no card has is given none, as the programs of the list that were never agents are.
    assert_eq!(first_words_flag("aider"), None);
    assert_eq!(first_words_flag(""), None);
}

#[test]
fn an_agent_that_is_added_is_given_the_word_of_its_card_and_no_line_is_written_for_it_in_this_file() {
    // The card of the tests is one more agent whose screen takes its first message as a plain word.
    with_tenth(|| {
        let card = VendorId::Tenth.spec();
        assert_eq!(card.initial_prompt_flag, Some(""));
        assert_eq!(first_words_flag(card.tui_binary), Some(""), "the program of the card that is added: {}", card.tui_binary);
    });
    assert_eq!(first_words_flag("tenth-agent"), None, "a card that is not among the cards is no agent");
}

/// SEEN in the real help of Grok 1.0.89 (`grok_real_card_tests`): `Usage: grok [OPTIONS] [PROMPT] [COMMAND]` and `[PROMPT]  Initial prompt for the interactive session`, so its first message is
/// a plain word of the line, as Claude Code's is. A first message that is long is read from a file as it is for the others, and a short one is put on the line.
#[test]
fn grok_takes_its_first_message_as_a_plain_word_of_the_line_as_its_help_says() {
    assert_eq!(VendorId::Grok.spec().initial_prompt_flag, Some(""));
    assert_eq!(first_words_flag("grok"), Some(""));
    assert_eq!(crate::control::terminal_start_with_prompt("grok", "review the diff please").as_deref(), Some("grok 'review the diff please'"));
    let file = std::path::Path::new("/tmp/message.md");
    let word = crate::handoff::shell_word(&file.display().to_string());
    assert_eq!(
        crate::handoff::start_line_from_file("grok", file, crate::handoff::FileReader::Posix),
        Some(format!("grok \"$(cat {word}; rm -f {word})\"")),
        "a long first message is read from a file"
    );
}