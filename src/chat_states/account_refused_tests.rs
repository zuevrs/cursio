//! What a Thread says when the agent's provider refused the KIND of account (Google, on Gemini CLI: `This client is no longer supported for Gemini Code Assist for individuals`, under the code of a want of
//! sign-in). The engine tells it in Google's words with what still works under them (`Engine::account_refused`); the card of a Thread that did not open says what happened in a sentence of ours and keeps the
//! words, whole, behind `more`. The person IS signed in, so it is no `SignedOut` or `SigningInFailed`, and the one button is the retry that every cause that no model or account gets round has.

use super::errors_form::{Cause, cause_of, parts_of, say};
use super::*;

const NOW: i64 = 1_760_000_000;

/// What Gemini CLI 0.73.0 said to a real start.
const WIRE: &str = "This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google\nIf you are using a Google Cloud or Enterprise account, ensure the GOOGLE_CLOUD_PROJECT or GOOGLE_CLOUD_PROJECT_ID environment variable is set";

/// What the engine tells a start that Google refused: its `no session: ` in front, Google's sentence, and under it what still works (`firstrun::refused_words`, which the page of the agent in Settings says too).
fn told_by_the_engine() -> String {
    format!("no session: {}", crate::firstrun::refused_words(crate::vendors::VendorId::Gemini.spec()).join("\n"))
}

#[test]
fn googles_refusal_is_a_cause_of_its_own_in_every_shape_that_the_words_come_in() {
    for said in [told_by_the_engine(), format!("no session: {WIRE}"), format!("signing in failed: {WIRE}"), WIRE.to_string(), format!("Google says: \u{201c}{WIRE}\u{201d}")] {
        assert_eq!(cause_of(&parts_of(&format!("it failed: {said}"))), Cause::AccountRefused, "{said}");
    }
    // A sign-in that is missing is still one, and so is a sentence of another agent that is about a client.
    assert_eq!(cause_of(&parts_of("it failed: HTTP 401 Unauthorized")), Cause::SignedOut);
    assert_ne!(cause_of(&parts_of("it failed: This client is no longer supported, please update the app")), Cause::AccountRefused);
}

#[test]
fn the_card_says_what_happened_and_what_still_works_and_keeps_googles_words_whole_behind_more() {
    // The words as the Thread keeps them: what the card reads is `failure_of`, without the engine's own prefix.
    let said = failure_words(&told_by_the_engine(), None);
    assert!(!said.starts_with("no session"), "{said}");
    let line = Cause::AccountRefused.line(&parts_of(&said));
    assert_eq!(line, tr!(say::ACCOUNT_REFUSED));
    assert!(line.contains("Google") && line.contains("Gemini API key") && line.contains("Antigravity"), "{line}");
    assert!(!line.contains('\n') && !line.ends_with('.'), "one line, with no full stop at its end: {line}");
    let told = plain_error_for(&said, None, None, NOW);
    assert_eq!(told.line, line);
    assert_eq!(told.action, Some(Action::TryAgain), "no model, account or sign-in gets round it");
    assert_eq!(told.also, None);
    assert_eq!(told.details, said, "what was said is whole behind more");
    // The reason that the card of a Thread that did not open gives, and the line of a card that has no `more` of its own, are the same sentence.
    assert_eq!(reason_line("Gemini CLI", &said), line);
    assert_eq!(known_failure_line(&said).as_deref(), Some(line.as_str()));
    // Neither of the two that a person would read as a sign-in that is missing.
    assert_ne!(line, tr!(words::NOT_SIGNED_IN));
    assert_ne!(line, tr!(words::SIGN_IN_FAILED));
}

#[test]
fn a_new_thread_that_google_refused_has_a_band_that_says_the_same_sentence_with_the_words_whole_behind_details() {
    use crate::chat::Event;
    // A Thread that asked for no session by its id and was refused at its start is a start that never came up (`Why::Refused`): its band says the sentence of ours, not `stopped`, and its own
    // words stand behind Details.
    let said = told_by_the_engine();
    let mut log = ChatLog::default();
    for event in [Event::Hello { who: "Gemini CLI".into(), cwd: "~/work".into(), ready: false, session: None }, Event::Note { text: said.clone(), bad: true }, Event::Over] {
        log.apply(event);
    }
    let ended = ended_from_log(&log, None);
    assert_eq!(ended.why, Why::Refused, "a new session that the agent would not give is a start that never came up");
    assert!(ended.why.is_a_start(), "its button is Try again: there was no Thread to resume");
    assert_eq!(crate::thread_states::ended::refused_line("Gemini CLI", &failure_of(&log).0), tr!(say::ACCOUNT_REFUSED), "the band says our sentence");
    let details = ended_details_in(&log).join("\n");
    assert!(details.contains("This client is no longer supported") && details.contains("Antigravity"), "Google's words whole, and what still works: {details}");
    assert!(!details.contains("no session:"), "{details}");
}
