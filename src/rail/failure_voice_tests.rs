//! One failure is told in one voice. The foot of a Thread says it from the table of causes (`chat_states::known_failure_line`: `The service is busy`); the head's card, the Board, the lines of the
//! sidebar and the peek say it from `Agent::say_with`, which words a failure the same way, and leaves the agent's own words alone where the table has no sentence for them. What the agent said is
//! kept as it said it (a limit and the time it lifts at are read from it). The tables here are decisions on text, and none pins a look.

use super::*;

fn failed(said: &str) -> Agent {
    Agent {
        key: (None, 7_100_001),
        name: "Claude Code".to_string(),
        seat: None,
        place: None,
        look: Look::Error,
        message: Some(said.to_string()),
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

/// What the places that say how an agent stands make of its failure: the card with both its lines, the sentence, the line of a list and the line of the Board's card.
fn told(agent: &Agent) -> Vec<String> {
    vec![
        agent.say(|view| view.card().text()),
        agent.say(|view| view.sentence()),
        agent.say(|view| view.line()),
        agent.say(|view| view.on_a_card(false).unwrap_or_default()),
    ]
}

#[test]
fn a_failure_that_the_table_of_causes_knows_is_told_in_its_sentence_by_every_place_and_not_in_the_words_of_the_agent() {
    // The engine's words of an overloaded model, a body of JSON that says the key was refused, and the words of an agent that had nothing to say.
    let overloaded = "the model is overloaded (try later)";
    let refused = r#"API Error: 401 {"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
    for said in [overloaded, refused, "it failed"] {
        let line = crate::chat_states::known_failure_line(said).unwrap_or_else(|| panic!("the table has a sentence for {said:?}"));
        let agent = failed(said);
        for place in told(&agent) {
            assert!(place.contains(&line), "{place:?} says the sentence of the table, {line:?}");
            assert!(!place.contains(said), "{place:?} does not say the agent's words, {said:?}");
        }
        assert_eq!(agent.message.as_deref(), Some(said), "what the agent said is kept as it said it");
    }
}

#[test]
fn a_failure_that_the_table_has_no_sentence_for_is_told_in_the_words_of_the_agent_as_it_said_them() {
    for said in ["The tokenizer ran out of memory.", "the tool server went away", "cargo test: 2 failed"] {
        assert_eq!(crate::chat_states::known_failure_line(said), None, "{said:?} is not in the table");
        assert!(matches!(failure_words(Look::Error, said), std::borrow::Cow::Borrowed(words) if words == said), "{said:?}");
        let trimmed = said.trim_end_matches('.');
        assert!(told(&failed(said)).iter().any(|place| place.contains(trimmed)), "some place says {trimmed:?}");
    }
}

#[test]
fn only_a_failure_is_worded_by_the_table_and_the_words_of_an_agent_that_does_not_fail_are_left_as_they_are() {
    let overloaded = "the model is overloaded (try later)";
    assert_ne!(failure_words(Look::Error, overloaded), overloaded);
    for look in [Look::Waiting, Look::Working, Look::Done, Look::Idle] {
        assert!(matches!(failure_words(look, overloaded), std::borrow::Cow::Borrowed(_)), "{look:?}");
    }
}

#[test]
fn a_limit_is_still_read_from_what_the_agent_said_while_its_failure_is_told_in_the_sentence_of_the_table() {
    let said = "Usage limit reached.";
    let agent = failed(said);
    assert!(stopped_at_limit(agent.look, agent.message.as_deref()), "the amber of a limit is read from the agent's words");
    let line = crate::chat_states::known_failure_line(said).expect("the table has a sentence for a limit");
    assert!(told(&agent).iter().any(|place| place.contains(&line)), "{line:?}");
}
