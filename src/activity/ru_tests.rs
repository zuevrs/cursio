//! What the model says in a Russian window: the line of a turn, the live line and the state words. These are texts that no screen file holds, so the scan of the words test does not see them;
//! this is where a text that lost its row, or a count that was joined to a verb in English order, is found. A test here pins that no English word is left and how the line is put together, and no
//! word of Russian itself.

use super::*;
use crate::i18n::{self, Lang};

/// Whether a text still has a Latin letter in it, which is what an English word left in a Russian line looks like.
fn english_left(said: &str) -> bool {
    said.chars().any(|c| c.is_ascii_alphabetic())
}

#[test]
fn the_line_of_a_turn_has_no_english_in_a_russian_window_open_or_settled() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let turns: [&[&str]; 9] = [
        &["read"],
        &["read", "read", "search", "search", "execute"],
        &["execute", "execute", "read", "execute"],
        &["edit", "move", "delete"],
        &["search", "fetch", "think", "other", "mcp"],
        &["think"],
        &["think", "think"],
        &["subagent", "subagent"],
        &["edit", "read", "search", "fetch", "execute", "subagent"],
    ];
    for kinds in turns {
        for open in [false, true] {
            let said = Tally::of_kinds(kinds).phrase(open).plain();
            assert!(!said.is_empty() && !english_left(&said), "{kinds:?} open={open}: {said}");
        }
    }
}

#[test]
fn a_verb_that_is_going_on_heads_its_count_with_a_colon_in_russian_and_in_english_does_not() {
    let tally = Tally::of_kinds(&["read", "read", "execute"]);
    assert!(!tally.phrase(true).action.contains(':') && !tally.phrase(false).action.contains(':'), "English writes no colon");
    let _speaking = i18n::forced::speak(Lang::Ru);
    assert!(tally.phrase(true).action.ends_with(':'), "the count after a verb that goes on stands alone, in the case it has by itself");
    assert!(!tally.phrase(false).action.contains(':'), "a verb that is past is followed by its count as it is");
}

#[test]
fn the_live_line_is_in_russian_and_keeps_what_the_agent_named_as_it_is() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for (verb, what) in [(Verb::Read, "src/lib.rs"), (Verb::Edit, "src/lib.rs"), (Verb::Search, "TODO"), (Verb::Fetch, "https://example.test/a"), (Verb::Run, "cargo test"), (Verb::Other, "Lint")] {
        let said = going_words(&Act::new(verb, what), 1, None, false);
        let head = said.strip_suffix(what).unwrap_or_else(|| panic!("{verb:?}: the object is said as it was named: {said}"));
        assert!(!head.trim().is_empty() && !english_left(head), "{verb:?}: {said}");
    }
    let named = going_words(&Act::new(Verb::Agent, "reviewer"), 1, None, false);
    assert!(named.ends_with("reviewer") && !english_left(named.trim_end_matches("reviewer")), "{named}");
    assert!(!english_left(&going_words(&Act::new(Verb::Agent, ""), 1, None, false)));
    assert!(!english_left(&going_words(&Act::new(Verb::Agent, "reviewer"), 1, None, true)), "the chip of a subagent");
    assert!(!english_left(&going_words(&Act::new(Verb::Think, ""), 1, None, false)));
}

#[test]
fn several_of_one_verb_at_once_have_a_colon_in_russian_and_the_count_in_its_three_forms() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for verb in [Verb::Think, Verb::Read, Verb::Search, Verb::Fetch, Verb::Run, Verb::Edit, Verb::Agent, Verb::Other] {
        let mut forms = Vec::new();
        for same in [2_u32, 5, 21] {
            let said = going_words(&Act::new(verb, ""), same, None, false);
            assert!(!english_left(&said) && said.contains(": ") && said.contains(&same.to_string()), "{verb:?} x{same}: {said}");
            forms.push(said);
        }
        assert!(forms[0] != forms[1] && forms[1] != forms[2] || verb == Verb::Think, "{verb:?}: the forms of the count: {forms:?}");
    }
}

#[test]
fn what_the_agent_searches_the_web_for_is_said_in_russian_with_its_query_as_it_was() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    let said = object_of(WEB_SEARCH, "Web search: rust gpui");
    assert!(said.contains("rust gpui") && !english_left(&said.replace("rust gpui", "")), "{said}");
    let alone = object_of(WEB_SEARCH, "");
    assert!(!english_left(&alone), "{alone}");
}

#[test]
fn every_state_word_and_what_an_agent_asks_for_is_in_russian() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for state in [None, Some(AgentState::Working), Some(AgentState::Waiting), Some(AgentState::Done), Some(AgentState::Error)] {
        assert!(!english_left(state_word(state)), "{state:?}");
    }
    assert!(!english_left(tr!("approve the plan")));
    let mut tracker = Tracker::default();
    tracker.hear(Some(AgentState::Waiting), Some("Wants to run git push"), false, Some(Note::Approval("run git push".into())));
    let doing = tracker.doing();
    let view = View { state: Some(AgentState::Waiting), doing: Some(&doing), message: Some("Wants to run git push"), quiet: Duration::ZERO };
    assert!(!english_left(&view.chip()), "the chip of an approval");
    let line = view.line();
    assert!(line.ends_with("run git push") && !english_left(line.trim_end_matches("run git push")), "what is asked is said as the agent worded it: {line}");
}

#[test]
fn a_stop_is_known_by_the_english_of_the_engine_and_by_the_words_of_the_window() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for message in ["Cancelled", " cancelled\n", "Stopped", "Stopped: out of tokens"] {
        let view = View { state: Some(AgentState::Done), doing: None, message: Some(message), quiet: Duration::ZERO };
        assert!(view.stopped().is_some(), "{message:?}");
    }
    for message in ["Finished the work", "Stoppage", "Not stopped"] {
        let view = View { state: Some(AgentState::Done), doing: None, message: Some(message), quiet: Duration::ZERO };
        assert!(view.stopped().is_none(), "{message:?}: only a text that begins with the word is a stop");
    }
    let said = said_words("Cancelled");
    assert!(!english_left(&said), "the window's own word for a stop: {said}");
}

#[test]
fn the_word_over_a_question_an_approval_or_a_failure_that_is_too_long_for_its_line_is_in_russian() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    // What is asked or what went wrong is the agent's own words and is said as they were; the word that heads them, where they do not fit the first line of the card, is the window's.
    let long = "Which of the three branches that the review named should the fix for the lexer go on, and should it be rebased first?";
    for note in [Note::Asks(long.into()), Note::Approval(long.into())] {
        let mut tracker = Tracker::default();
        tracker.hear(Some(AgentState::Waiting), None, false, Some(note));
        let doing = tracker.doing();
        let view = View { state: Some(AgentState::Waiting), doing: Some(&doing), message: None, quiet: Duration::ZERO };
        let card = view.card();
        assert_eq!(card.more.as_deref(), Some(long), "the question is whole on the second line");
        assert!(!card.head.is_empty() && !english_left(&card.head), "the head of a card that asks: {}", card.head);
        let sentence = view.sentence();
        assert!(sentence.ends_with(long) && !english_left(sentence.trim_end_matches(long)), "{sentence}");
    }
    let failed = View { state: Some(AgentState::Error), doing: None, message: Some(long), quiet: Duration::ZERO };
    assert_eq!(failed.card().more.as_deref(), Some(long));
    assert!(!english_left(&failed.card().head), "the head of a card that failed: {}", failed.card().head);
}

#[test]
fn a_call_of_one_agent_to_another_is_said_in_russian_on_the_rail_the_board_and_the_tab_with_no_english_left() {
    let _speaking = i18n::forced::speak(Lang::Ru);
    for tool in ["agent_start", "agent_prompt", "agent_stop", "agent_list"] {
        // What the rail keeps of a call holds no word of a language: the window says it in its own and names no tool and no server.
        let what = Call::of_title(&format!("mcp__cursio__{tool}")).expect("a call of the server's").what();
        let going = Doing { now: Some(Now::At { act: Act::new(Verb::Other, &what), same: 1 }), tally: Tally::default(), lapse: None };
        let asks = Doing { now: Some(Now::Approval(what.clone())), tally: Tally::default(), lapse: None };
        let at_work = View { state: Some(AgentState::Working), doing: Some(&going), message: None, quiet: Duration::ZERO };
        let waiting = View { state: Some(AgentState::Waiting), doing: Some(&asks), message: None, quiet: Duration::ZERO };
        for said in [at_work.chip(), at_work.line(), at_work.card().text(), waiting.chip(), waiting.line(), waiting.card().text(), waiting.sentence()] {
            assert!(!said.is_empty() && !english_left(&said), "{tool}: {said}");
        }
    }
}
