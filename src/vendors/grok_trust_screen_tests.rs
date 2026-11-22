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

use crate::agent_sense::{self, Seen};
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
    show(&server, screen);
    server
}

/// The capture was made in a window about 120 columns wide, where the question stands 38 columns in, and the pane of a test is 80 columns wide: its row of the question, 82 wide, would
/// wrap in the middle of its words, and the pane would not show the question that was drawn. Every row is moved left by that margin, or by all of its own where it has less: the words
/// and the order of the rows are as they were drawn.
fn narrowed(screen: &str) -> String {
    const MARGIN: usize = 38;
    screen
        .lines()
        .map(|row| {
            let blank = row.bytes().take_while(|&byte| byte == b' ').count();
            &row[blank.min(MARGIN)..]
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The screen of the helper's pane as it is drawn from now on.
fn show(server: &Server, screen: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", narrowed(screen).replace('\n', "\r\n")));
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

/// Mended to the new fact (the guard knows this question now): the offers that are chosen by a letter at the end of the row are a menu to `menu::find`, so a first prompt that
/// a Manager sends waits at the question, with the words of a permission that is the user's to allow, and goes when the screen shows the ordinary prompt. What it would do
/// without that is typed into the question: the first of its letters that is an offer's key is the `n` of `failing` (the 14th of `fix the failing build`), which is `No, quit`,
/// and the helper would end before it began.
#[test]
fn a_first_prompt_waits_at_the_question_of_a_new_folder_and_goes_once_the_screen_shows_its_prompt() {
    let keys: Vec<char> = keys_of(TRUST).into_iter().map(|(_, key)| key).collect();
    let first = PROMPT.chars().position(|letter| keys.contains(&letter)).expect("a letter of the prompt is a key");
    assert_eq!((first, PROMPT.chars().nth(first)), (13, Some('n')), "typed into the question, the prompt would answer it with this letter");
    let server = seat(TRUST);
    let held = first_prompt(&server);
    assert!(matches!(&held, InputDecision::Refuse(words) if words.starts_with("refused: ") && words.contains("the user's to allow")), "{held:?}");
    show(&server, ANSWERED);
    assert_eq!(first_prompt(&server), InputDecision::Send, "the question is answered and the prompt is still held");
}

#[test]
fn the_question_is_a_menu_of_its_two_offers_that_no_key_of_cursio_answers() {
    let menu = crate::menu::find(TRUST).expect("the guard reads the question");
    assert_eq!(menu.question.as_deref(), Some("Do you trust the contents of this directory?"));
    assert_eq!(menu.options, ["Yes, proceed", "No, quit"]);
    // The answer is the person's: whatever is pressed for an offer of it sends no key.
    for option in 0..menu.options.len() {
        assert!(crate::menu::answer(&menu, option).is_empty(), "offer {option}");
    }
    assert_eq!(crate::menu::find(ANSWERED), None, "the screen after the answer asks nothing");
}

#[test]
fn the_pane_that_shows_the_question_needs_the_person_and_the_screen_after_the_answer_does_not() {
    assert_eq!(agent_sense::seen(TRUST), Some(Seen::Asking));
    assert_eq!(agent_sense::seen(ANSWERED), None);
}

#[test]
fn the_same_prompt_goes_when_the_screen_has_no_question() {
    let server = seat(ANSWERED);
    assert!(crate::menu::find(ANSWERED).is_none());
    assert_eq!(first_prompt(&server), InputDecision::Send);
}
