//! What `look` says that `read` does not: an empty box is told from a screen that is not at its box, and a box that holds what the screen does not
//! show whole is told from both (`build143` t3: the loop of a pull request types into an agent only where it can read that the box is empty).
//! The screens are the fixtures of `draft_frame_tests.rs`, written by hand: no real agent was started.

use super::draft_frame::{Held, look, read};
use super::{claude as claude_card, codex as codex_card};

const COLUMNS: usize = 76;

const CLAUDE_WORDS: &str = include_str!("fixtures/draft_claude_words.txt");
const CLAUDE_PLACEHOLDER: &str = include_str!("fixtures/draft_claude_placeholder.txt");
const CLAUDE_MENU: &str = include_str!("fixtures/draft_claude_menu.txt");
const CLAUDE_PERMISSION: &str = include_str!("fixtures/draft_claude_permission.txt");
const CLAUDE_WORKING: &str = include_str!("fixtures/draft_claude_working.txt");
const CLAUDE_PASTED: &str = include_str!("fixtures/draft_claude_pasted.txt");
const CLAUDE_EMPTY: &str = include_str!("fixtures/draft_claude_empty.txt");

const CODEX_WORDS: &str = include_str!("fixtures/draft_codex_words.txt");
const CODEX_PLACEHOLDER: &str = include_str!("fixtures/draft_codex_placeholder.txt");
const CODEX_MENU: &str = include_str!("fixtures/draft_codex_menu.txt");
const CODEX_WORKING: &str = include_str!("fixtures/draft_codex_working.txt");
const CODEX_APPROVAL: &str = include_str!("fixtures/draft_codex_approval.txt");
const CODEX_PASTED: &str = include_str!("fixtures/draft_codex_pasted.txt");

fn claude(screen: &str) -> Held {
    look(&claude_card::DRAFT_FRAME, screen, COLUMNS)
}

fn codex(screen: &str) -> Held {
    look(&codex_card::DRAFT_FRAME, screen, COLUMNS)
}

#[test]
fn an_empty_box_and_one_that_shows_only_the_agents_own_placeholder_hold_nothing() {
    assert_eq!(claude(CLAUDE_EMPTY), Held::Nothing);
    assert_eq!(claude(CLAUDE_PLACEHOLDER), Held::Nothing);
    assert_eq!(codex(CODEX_PLACEHOLDER), Held::Nothing);
}

#[test]
fn words_in_the_box_are_the_persons_and_are_the_same_words_that_read_gives() {
    assert_eq!(claude(CLAUDE_WORDS), Held::Words("now fix the tokenizer so an empty input gives an empty list".to_string()));
    assert_eq!(codex(CODEX_WORDS), Held::Words("now fix the tokenizer so an empty input gives an empty list".to_string()));
    assert_eq!(read(&claude_card::DRAFT_FRAME, CLAUDE_WORDS, COLUMNS).as_deref(), Some("now fix the tokenizer so an empty input gives an empty list"));
}

#[test]
fn a_box_that_holds_a_paste_the_screen_does_not_show_whole_is_occupied() {
    assert_eq!(claude(CLAUDE_PASTED), Held::Occupied, "words that stand for a paste are somebody's, and cannot be read");
    assert_eq!(codex(CODEX_PASTED), Held::Occupied);
    assert_eq!(read(&claude_card::DRAFT_FRAME, CLAUDE_PASTED, COLUMNS), None, "read still gives no words for it");
}

#[test]
fn a_screen_that_is_not_at_its_box_is_unknown_and_not_empty() {
    for (name, held) in [
        ("claude menu", claude(CLAUDE_MENU)),
        ("claude permission card", claude(CLAUDE_PERMISSION)),
        ("claude at work", claude(CLAUDE_WORKING)),
        ("codex menu", codex(CODEX_MENU)),
        ("codex at work", codex(CODEX_WORKING)),
        ("codex approval card", codex(CODEX_APPROVAL)),
    ] {
        assert_eq!(held, Held::Unknown, "{name}: nothing may be said of the box");
    }
}

#[test]
fn a_screen_of_something_else_and_a_blank_one_are_unknown() {
    assert_eq!(claude("$ ls\nCargo.toml  src\n$ "), Held::Unknown, "a shell is not an agent's box");
    assert_eq!(claude(""), Held::Unknown);
    assert_eq!(claude("\n\n\n"), Held::Unknown);
    assert_eq!(codex(CLAUDE_WORDS), Held::Unknown, "one agent's box is not read with another agent's frame");
}

#[test]
fn a_box_of_characters_that_cannot_be_shown_is_occupied_and_not_empty() {
    let rule = "\u{2500}".repeat(COLUMNS);
    let screen = format!("\u{25cf} done\n\n{rule}\n> \u{202e}\u{200b}\n{rule}\n  ? for shortcuts\n");
    assert_eq!(claude(&screen), Held::Occupied, "something is there, and it is not a person's words that can be read");
}
