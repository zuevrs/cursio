//! `/ask` in a Thread of Cursor Agent (b2396). Cursor Agent has an ask mode beside `agent` and `plan` (it answers and changes nothing), and the word `/ask` is the switch of it,
//! as `/plan` is the switch of plan mode: the window sets the mode as the chip does, and the words after the name go on as the message. Before this the card of Cursor Agent
//! listed `ask` among the commands of its screen, so a typed `/ask` was a note that says it is a screen and no switch. An agent that has no mode of that name keeps `/ask` as
//! words for its model, as it always did.

use super::*;
use crate::chat_options::fixtures;

fn thread_of(who: &str, settings: Vec<Setting>) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, settings, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    Talk::of(&log, true)
}

fn cursor() -> Talk {
    thread_of("Cursor Agent", fixtures::learned(&fixtures::cursor_select()))
}

/// What `text` is when it is a command of the window's own: the first name of the command and the words after the name.
fn own(talk: &Talk, text: &str) -> Option<(&'static str, String)> {
    match said(talk, &[], text) {
        Said::Own(which, words) => Some((which.names()[0], words)),
        _ => None,
    }
}

#[test]
fn ask_is_the_windows_own_in_a_thread_of_cursor_agent_with_the_words_after_it_for_the_message() {
    for (text, words) in [("/ask", ""), ("/ask what does main do?", "what does main do?"), ("  /Ask  ", ""), ("/ASK  why  ", "why")] {
        assert_eq!(own(&cursor(), text), Some(("ask", words.to_string())), "{text:?}: {:?}", said(&cursor(), &[], text));
    }
}

#[test]
fn an_agent_that_has_no_ask_mode_keeps_ask_as_words_and_one_that_is_not_up_yet_is_told_so() {
    for (who, handshake) in [
        ("Claude Code", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("OpenCode", fixtures::opencode()),
        ("omp", fixtures::omp_reasoning()),
        ("pi", fixtures::pi()),
    ] {
        let talk = thread_of(who, fixtures::learned(&handshake));
        assert_eq!(said(&talk, &[], "/ask what is this"), Said::Agent, "{who} has no mode of that name: the words are for its model");
    }
    // Cursor Agent's card says that it has an ask mode, before the agent has listed its modes: the word is no words for the model, and the Thread says what is so.
    let early = Talk { ready: false, ..cursor() };
    assert_eq!(said(&early, &[], "/ask what is this"), Said::Cannot("The Thread is not ready yet.".to_string()));
}

#[test]
fn a_value_called_ask_that_the_agent_names_otherwise_is_no_ask_mode_and_devins_is_one() {
    // Hermes Agent's edit approval has a value `ask` that its own screen calls Default: it asks before an edit and reads nothing only. `/ask` as a switch of the mode would have turned the
    // question off (the first other value is Accept Edits), so the word stays words for its model, and the menu does not list a switch that the agent does not have.
    let hermes = thread_of("Hermes Agent", fixtures::learned(&fixtures::hermes()));
    assert!(ask_switch(&hermes.footer()).is_none());
    assert!(!builtins(&hermes).contains(&Builtin::Ask));
    assert_eq!(said(&hermes, &[], "/ask what is this"), Said::Agent);
    assert!(offers(&hermes, &[], "ask", 40).iter().all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Ask)));
    // Devin's mode is called Ask by the agent, as Cursor Agent's is, and stays the window's own.
    let devin = thread_of("Devin", fixtures::learned(&fixtures::devin()));
    assert!(builtins(&devin).contains(&Builtin::Ask));
    assert_eq!(own(&devin, "/ask why"), Some(("ask", "why".to_string())));
}
