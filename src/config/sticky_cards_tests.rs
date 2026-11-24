//! `sticky_prompt` and `sticky_todos`: whether the card with the message that an answer is for, and the drawer with the agent's to-dos, stick to the top of a Thread while an answer is read (each on
//! unless the file says `false`). What the keys say, that a default is not written out, that a word they do not know is an error and never a quiet default, and what the Settings' picks write. What a
//! Thread does with them is `chat_ui/window_tests/top_cards.rs`; the rows are `settings_ui/window_tests/sticky_cards_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn both_cards_stick_unless_the_file_says_each_is_off_and_a_default_is_not_written_out() {
    let default = Config::default();
    assert!(default.sticky_prompt() && default.sticky_todos());
    assert_eq!((default.sticky_prompt, default.sticky_todos), (None, None), "a default is not written out");
    let empty = Config::parse("").unwrap();
    assert!(empty.sticky_prompt() && empty.sticky_todos());
    let said = Config::parse("sticky_prompt = true\nsticky_todos = true").unwrap();
    assert!(said.sticky_prompt() && said.sticky_todos());
    let (no_message, no_todos) = (Config::parse("sticky_prompt = false").unwrap(), Config::parse("sticky_todos = false").unwrap());
    assert!(!no_message.sticky_prompt() && no_message.sticky_todos(), "one key leaves the other alone");
    assert!(no_todos.sticky_prompt() && !no_todos.sticky_todos(), "and the other way round");
}

#[test]
fn a_word_the_keys_do_not_know_is_an_error_and_never_a_silent_default() {
    for key in ["sticky_prompt", "sticky_todos"] {
        for bad in ["\"yes\"", "1", "\"\"", "\"off\""] {
            let file = format!("{key} = {bad}");
            assert!(Config::parse(&file).is_err(), "{file}");
        }
    }
}

#[test]
fn the_template_says_each_key_in_as_many_words_as_the_default_among_the_choices_of_a_thread() {
    for key in ["sticky_prompt", "sticky_todos"] {
        let prefix = format!("# {key}");
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(prefix.as_str())).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line, format!("{key} = true\n"), "one line, a comment in the template");
        assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
        let bare = format!("{key} ");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(bare.as_str())), "nothing is written until a word is picked");
    }
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# suggest_next") < at("# sticky_prompt") && at("# sticky_prompt") < at("# sticky_todos") && at("# sticky_todos") < at("# diff_view"), "they stand with the Thread's own choices");
}

#[test]
fn the_picks_of_the_settings_write_their_keys_once_and_they_are_read_back() {
    for start in [TEMPLATE, ""] {
        for on in [true, false] {
            let prompt = apply(start, &Pick::StickyPrompt(on).changes()).unwrap();
            assert_eq!(Config::parse(&prompt).unwrap().sticky_prompt(), on, "{prompt}");
            assert_eq!(prompt.lines().filter(|line| line.starts_with("sticky_prompt = ")).count(), 1, "{prompt}");
            let todos = apply(&prompt, &Pick::StickyTodos(on).changes()).unwrap();
            let both = Config::parse(&todos).unwrap();
            assert_eq!((both.sticky_prompt(), both.sticky_todos()), (on, on), "each pick keeps the other's word: {todos}");
            assert_eq!(todos.lines().filter(|line| line.starts_with("sticky_todos = ")).count(), 1, "{todos}");
            // Another pick of the first again changes its one line and adds none.
            let again = apply(&todos, &Pick::StickyPrompt(!on).changes()).unwrap();
            let read = Config::parse(&again).unwrap();
            assert_eq!((read.sticky_prompt(), read.sticky_todos()), (!on, on), "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("sticky_prompt = ")).count(), 1, "{again}");
        }
    }
}

#[test]
fn the_reference_has_a_row_for_each_key() {
    for key in ["sticky_prompt", "sticky_todos"] {
        let row = format!("| `{key}` |");
        assert!(REFERENCE.contains(row.as_str()), "docs/REFERENCE.md has a row for {key}");
    }
}
