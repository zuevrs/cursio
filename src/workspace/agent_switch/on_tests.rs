//! Which agents of the window's list are on, and which of them ask to sign in (`on_by_state`): decided from how each agent stood when the look was made, and never from the word of its row,
//! which is said in the person's own language and for the eye. The rows here carry a word that means nothing, so that a decision that read it would be wrong.

use super::*;
use crate::catalogue::State;

fn row(name: &str, word: &str) -> AgentRow {
    AgentRow { id: name.to_lowercase(), name: name.to_string(), word: word.to_string(), command: String::new(), note: String::new(), lacks: String::new(), in_use: false, open: 0 }
}

#[test]
fn an_agent_is_on_and_asks_to_sign_in_by_how_it_stood_and_not_by_the_word_of_its_row() {
    // Each row says a word that is not the one that its state gives, as another language or another wording would.
    let rows = [row("Ready", "zz"), row("Found", "Sign in"), row("Waiting", ""), row("Broken", ""), row("Missing", "Sign in")];
    let state_of = |row: &AgentRow| match row.name.as_str() {
        "Ready" => State::Ready,
        "Found" => State::Found,
        "Waiting" => State::NeedsSignIn,
        "Broken" => State::Failed("it did not start".into()),
        _ => State::NotFound,
    };
    let on = on_by_state(&rows, &state_of, &[]);
    let said: Vec<(&str, bool)> = on.iter().map(|(name, asks)| (name.as_str(), *asks)).collect();
    assert_eq!(said, [("Ready", false), ("Found", false), ("Waiting", true)], "one that failed or is not here is not on, and only one that waits for a sign-in asks");
}

#[test]
fn an_agent_that_said_it_is_signed_out_asks_whatever_state_it_was_found_in() {
    let rows = [row("Claude Code", ""), row("Codex", ""), row("Gemini", "")];
    let on = on_by_state(&rows, &|_| State::Ready, &["claude code".to_string()]);
    let asks: Vec<bool> = on.iter().map(|(_, asks)| *asks).collect();
    assert_eq!(asks.len(), 3, "all three are on");
    assert!(asks[0] && !asks[1] && !asks[2], "{on:?}");
}
