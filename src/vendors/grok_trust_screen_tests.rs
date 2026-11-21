//! The question that Grok Build asks on the first run of a folder, as it was REALLY drawn (Grok Build 1.0.89, a first run in a folder it had not met, the folder made over
//! to `/private/tmp/work/grok_tui`; the capture is `fixtures/grok_trust_first.txt`, and `fixtures/grok_answered.txt` is the screen after the answer): a mark, `Do you trust
//! the contents of this directory?`, the folder, one sentence, and two offers, `Yes, proceed` and `No, quit`, each with the key that answers it at the END of its row
//! (`y` and `n`), no number and no cursor. The default is to quit: the real run's Return on the question ended the program, and `y` went on. The question is asked on the
//! screen only: `grok agent stdio` asked nothing (the Thread of a folder that was not trusted still opened), and the hooks of a folder that is not trusted do not run
//! (`grok inspect --json` listed none before the answer).
//!
//! What the card does about it is nothing, on purpose: the answer is the PERSON's (it lets a folder's own hooks, rules and servers run), a Cursio pane never gives it, and a
//! helper never allows what asks (the owner's rule of 2026-10-24). What holds a first prompt back from such a screen is the typing guard (`waiting_trust_tests.rs` has the
//! three agents whose offers are numbered). Here is what it does with Grok's.

use crate::server::{HeldInput, InputDecision, Server};
use std::sync::Arc;
use std::time::Instant;

/// Numbers that no other test of the binary uses (the stores that every test shares are read by pane number).
const MANAGER: u32 = 2330;
const HELPER: u32 = 2340;

const TRUST: &str = include_str!("fixtures/grok_trust_first.txt");
const ANSWERED: &str = include_str!("fixtures/grok_answered.txt");
const PROMPT: &str = "fix the failing build";

fn seat(screen: &str) -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _helper = server.add_test_pane(HELPER, None, "grok", None);
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
    server
}

/// What the typing guard decides for the Manager's first prompt, as `agent start --prompt` sends it.
fn first_prompt(server: &Server) -> InputDecision {
    server.gate_input(HELPER, Some(MANAGER), false, false, HeldInput::Say { text: PROMPT.into(), enter: true }, Instant::now())
}

/// The key that ends a row of an offer: the last word of a row that is one letter.
fn keys_of(screen: &str) -> Vec<(String, char)> {
    screen
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (offer, key) = line.rsplit_once(char::is_whitespace)?;
            let mut letters = key.chars();
            let (first, rest) = (letters.next()?, letters.next());
            (first.is_ascii_lowercase() && rest.is_none()).then(|| (offer.trim().to_string(), first))
        })
        .collect()
}

#[test]
fn the_recorded_question_has_its_two_offers_by_the_key_at_the_end_of_each_row_and_the_default_is_to_quit() {
    assert!(TRUST.contains("Do you trust the contents of this directory?"));
    assert_eq!(keys_of(TRUST), [("Yes, proceed".to_string(), 'y'), ("No, quit".to_string(), 'n')]);
    // Nothing in it is a number or a cursor: the shapes that `menu::find` reads.
    assert!(!TRUST.lines().any(|line| line.trim_start().starts_with(|sign: char| sign.is_ascii_digit() || matches!(sign, '❯' | '›' | '>'))), "{TRUST}");
    // And the screen after the answer has no question and no such row.
    assert!(keys_of(ANSWERED).is_empty(), "{:?}", keys_of(ANSWERED));
}

/// This pins what IS, as `waiting_trust_tests.rs` does for Cursor Agent's `[a] Trust this workspace`: `menu::find` knows numbers, a mark with the keys that move it, a row of
/// buttons and a yes-or-no (`[y/N]`), and not offers that are chosen by a letter at the end of the row, so the guard sees no menu on this screen and a first prompt that
/// a Manager sends WOULD be typed into the question. The first of its letters that is an offer's key is the `n` of `failing` (the 14th of `fix the failing build`), which
/// is `No, quit`: the helper would end before it began. When `menu::find` learns such offers this test is mended to the new fact (held back, with the words of the
/// other three), and the card of Grok says where a Manager's prompt is held back.
#[test]
fn known_gap_offers_chosen_by_a_letter_at_the_end_of_the_row_are_no_menu_to_the_guard_and_the_first_prompt_goes() {
    assert!(crate::menu::find(TRUST).is_none(), "the finder now reads this question: move Grok into the first test of waiting_trust_tests.rs");
    let server = seat(TRUST);
    assert_eq!(first_prompt(&server), InputDecision::Send, "the guard now holds this question: move Grok into the first test of waiting_trust_tests.rs");
    let keys: Vec<char> = keys_of(TRUST).into_iter().map(|(_, key)| key).collect();
    let first = PROMPT.chars().position(|letter| keys.contains(&letter)).expect("a letter of the prompt is a key");
    assert_eq!((first, PROMPT.chars().nth(first)), (13, Some('n')));
}

#[test]
fn the_same_prompt_goes_when_the_screen_has_no_question() {
    let server = seat(ANSWERED);
    assert!(crate::menu::find(ANSWERED).is_none());
    assert_eq!(first_prompt(&server), InputDecision::Send);
}
