//! The card of a turn that ended because the agent's provider refused the request, as the agent's own log said it (`fix182_threads_real_runs`, t1,
//! b721). OpenCode's free model at its usage limit: its words say `Free usage limit reached`, which every limit's words did read as `Plan limit
//! reached` with the agent's own sentence, and the link that says what to do, behind `more`, and offered `Try again`, which the provider refuses
//! again. The engine puts a lead-in in front of the agent's words (`vendors::own_log::told`) and the card knows the failure by it: the line is the
//! agent's sentence as it stands, and the two ways out are another model and another agent. What the window draws is
//! `workspace::provider_failure_window_tests`.

use super::*;
use crate::vendors::VendorId;
use crate::vendors::own_log::told;

const NOW: i64 = 1_760_000_000;
const WORDS: &str = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";

fn said() -> String {
    format!("it failed: {}", told("OpenCode", WORDS))
}

#[test]
fn the_line_of_a_refusal_is_the_agents_whole_sentence_with_its_link_and_the_ways_out_are_a_model_and_an_agent() {
    let plain = plain_error_for(&said(), None, Some(VendorId::Codex), NOW);
    assert_eq!(plain.line, format!("OpenCode's provider refused it: {WORDS}"));
    assert_eq!(plain.action, Some(Action::SwitchModel), "the first way out is another model");
    assert_eq!(plain.also, Some(Action::ContinueWith(VendorId::Codex)), "the second is the agent that is ready");
    assert!(plain.details.is_empty(), "the line is all of it: nothing is behind `more`");
    assert!(!plain.line.contains("Plan limit"), "it is not the words that every limit has: {}", plain.line);
    // No agent is ready: the one way out is the model.
    let alone = plain_error_for(&said(), None, None, NOW);
    assert_eq!((alone.action, alone.also), (Some(Action::SwitchModel), None));
    // An account of the same agent is no way out here: the limit is the provider's, not an account of ours.
    let with_account = plain_error_for(&said(), Some("work"), Some(VendorId::Codex), NOW);
    assert_eq!(with_account.action, Some(Action::SwitchModel));
    assert_eq!(with_account.also, Some(Action::ContinueWith(VendorId::Codex)));
}

#[test]
fn a_refusal_that_runs_on_is_cut_at_a_word_and_the_whole_of_it_is_behind_more() {
    let long = format!("{WORDS} {}", "Subscribe to keep going. ".repeat(30)).trim().to_string();
    let plain = plain_error_for(&format!("it failed: {}", told("OpenCode", &long)), None, None, NOW);
    assert!(plain.line.chars().count() <= 260, "{}", plain.line.chars().count());
    assert!(plain.line.ends_with('\u{2026}'), "{}", plain.line);
    assert!(plain.line.starts_with("OpenCode's provider refused it: Free usage limit reached."), "{}", plain.line);
    assert_eq!(plain.details, told("OpenCode", &long), "what was said, whole, behind `more`");
    assert!(!plain.line.ends_with(" \u{2026}") && !plain.line.contains("  "), "{}", plain.line);
}

#[test]
fn only_what_the_engine_told_is_read_so_and_every_other_limit_reads_as_it_did() {
    // The same words that an agent said on the wire are a limit as they always were.
    let wire = plain_error_for(&format!("it failed: {WORDS}"), None, Some(VendorId::Codex), NOW);
    assert!(wire.line.starts_with("Plan limit"), "{}", wire.line);
    assert_eq!(wire.action, Some(Action::ContinueWith(VendorId::Codex)));
    assert_eq!(wire.also, None, "one way out, as every other line has");
    // The lead-in far inside a failure of another kind is not the engine's.
    let inside = plain_error_for(&format!("the agent said {}: the provider refused it: x", "y".repeat(80)), None, None, NOW);
    assert_eq!(inside.also, None);
    // And a refusal with no words is none.
    let empty = plain_error_for("it failed: OpenCode's provider refused it:", None, Some(VendorId::Codex), NOW);
    assert_eq!((empty.action, empty.also), (Some(Action::TryAgain), None));
}

#[test]
fn a_refusal_for_an_agent_with_a_long_name_and_for_one_with_none_reads_the_same() {
    for who in ["Cursor Agent", "Gemini CLI", "omp", ""] {
        let plain = plain_error_for(&format!("it failed: {}", told(who, "Credit used up")), None, None, NOW);
        assert!(plain.line.ends_with("provider refused it: Credit used up"), "{who}: {}", plain.line);
        assert_eq!(plain.action, Some(Action::SwitchModel), "{who}");
    }
}
