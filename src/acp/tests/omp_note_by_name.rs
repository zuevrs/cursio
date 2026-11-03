//! omp's note under a model that has no thinking levels, found through the name the agent gives itself (`fix137`, item i5).
//!
//! The Thread's `who` is what the agent says it is in `initialize` when no `--name` began the line: `omp 18.13.3`, with its version. The note
//! (`OMP_NON_REASONING_NOTE`, shown under two levels) is a fact of omp's card, and the card was looked up with `by_key`, which wants a card's own
//! word, so for that name it found nothing and the note never showed. The wire is the one recorded from the real omp 18.13.3
//! (`omp-18.13.3-acp-handshake.jsonl`, line 4, the answer to `session/new`); the lists of levels are cut from it as omp words them, two for a
//! model that does not think, four and five for one that does, and the footer of the Thread is read each time.

use super::cassette::Cassette;
use super::*;
use crate::chat_options::footer;

const OMP: &str = "omp-18.13.3-acp-handshake";

/// The five levels as the recorded line has them.
const FIVE: &str = r#""options":[{"value":"off","name":"Off"},{"value":"auto","name":"Auto","description":"Auto-detect per prompt"},{"value":"low","name":"low"},{"value":"medium","name":"medium"},{"value":"high","name":"high"}]"#;
/// What omp lists for a model that does not think: the two first.
const TWO: &str = r#""options":[{"value":"off","name":"Off"},{"value":"auto","name":"Auto","description":"Auto-detect per prompt"}]"#;
/// Four: the level `low` left out.
const FOUR: &str = r#""options":[{"value":"off","name":"Off"},{"value":"auto","name":"Auto","description":"Auto-detect per prompt"},{"value":"medium","name":"medium"},{"value":"high","name":"high"}]"#;
const ON_HIGH: &str = r#""category":"thought_level","type":"select","currentValue":"high""#;
const ON_AUTO: &str = r#""category":"thought_level","type":"select","currentValue":"auto""#;

/// What the Thread calls the agent, and what it can change in the session, after the wire is played.
fn what_the_thread_has(cassette: &Cassette) -> (String, Vec<chat::Setting>) {
    let told = cassette.heard();
    let who = told
        .iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Hello { who, ready: true, .. } => Some(who.clone()),
            _ => None,
        })
        .expect("the Thread is told who the agent is, once it is ready");
    let settings = told
        .iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.clone()),
            _ => None,
        })
        .expect("the Thread is told what can be changed in the session");
    (who, settings)
}

fn control_of(cassette: &Cassette) -> crate::chat_options::ModelControl {
    let (who, settings) = what_the_thread_has(cassette);
    footer(&who, &settings).model.expect("the footer has the control of the model")
}

/// What omp says it is in `initialize`, with its version: the name that `footer` was once given, and still may be given by a line that is not made by the window.
const OWN_NAME: &str = "omp 18.13.3";

#[test]
fn the_name_that_omp_gives_itself_has_a_version_and_is_no_key_of_a_card() {
    let (who, _) = what_the_thread_has(&Cassette::load(OMP));
    // fix176 (t6), the new fact: the Thread says the name of omp's card where no `--name` began the line, and the agent's own words (`omp 18.13.3`) are for the
    // details. It said `omp 18.13.3` here before, which is what the lookups below are still about.
    assert_eq!(who, "omp");
    assert_eq!(crate::vendors::by_key(OWN_NAME), None, "this is why the note never showed");
    assert_eq!(crate::vendors::by_name(OWN_NAME), Some(crate::vendors::VendorId::Omp));
}

#[test]
fn a_model_of_omp_with_two_levels_has_the_note_and_one_with_four_or_five_has_none() {
    let five = Cassette::load(OMP);
    assert!(five.lines.iter().any(|line| line.text.contains(FIVE)), "the five levels are in the recorded line as they are written here");
    let control = control_of(&five);
    assert_eq!(control.levels.len(), 5);
    assert_eq!(control.levels_note, None, "five levels: nothing to say");

    let four = five.changed(FIVE, FOUR);
    let control = control_of(&four);
    assert_eq!(control.levels.len(), 4);
    assert_eq!(control.levels_note, None, "four levels: nothing to say");

    let two = five.changed(FIVE, TWO).changed(ON_HIGH, ON_AUTO);
    let control = control_of(&two);
    assert_eq!(control.levels.len(), 2);
    assert_eq!(control.levels_note.as_deref(), Some(crate::vendors::omp::OMP_NON_REASONING_NOTE), "two levels: the card says what that means");
}

#[test]
fn the_note_is_the_same_by_the_name_the_agent_gives_by_the_name_of_the_line_and_by_none_for_another_agent() {
    let two = Cassette::load(OMP).changed(FIVE, TWO).changed(ON_HIGH, ON_AUTO);
    let (_, settings) = what_the_thread_has(&two);
    let note = |who: &str| footer(who, &settings).model.and_then(|model| model.levels_note);
    let said = Some(crate::vendors::omp::OMP_NON_REASONING_NOTE.to_string());
    assert_eq!(note("omp 18.13.3"), said, "the name the agent gives");
    assert_eq!(note("omp"), said, "the name of the line (`--name omp`)");
    assert_eq!(note("OMP"), said);
    // Two levels are not a fact of any other agent's card.
    for other in ["Claude Agent 0.99.0", "Codex 2.3.0", "dsh 0.0.1", "pi 0.0.34", "A custom agent", ""] {
        assert_eq!(note(other), None, "{other:?}");
    }
}

#[test]
fn the_expectation_is_red_when_the_card_is_looked_up_by_the_whole_name_as_a_key() {
    // What `footer` did before: the whole of the name as a key. Written here as it was, so that the test above is seen to be what tells the two apart.
    let two = Cassette::load(OMP).changed(FIVE, TWO).changed(ON_HIGH, ON_AUTO);
    let (_, settings) = what_the_thread_has(&two);
    // The name the agent gives itself, with its version (the Thread says the card's name since fix176, so the name is written here as the agent says it).
    let who = OWN_NAME;
    let control = footer(who, &settings).model.expect("the control");
    let old = crate::vendors::by_key(&who.to_ascii_lowercase())
        .map(crate::vendors::VendorId::spec)
        .and_then(|card| card.acp_quirks.effort_levels_note(control.levels.len()));
    assert_eq!(old, None, "the old lookup found no card for {who:?}, so the note was lost");
    assert!(control.levels_note.is_some());
}
