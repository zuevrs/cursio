//! A resume that began a new session is a failed resume (fix131 r2). Asked for a session that it does not have, omp's own protocol (`omp --mode rpc`,
//! the bridge of `omp_rpc.rs`) does not refuse: it begins a session of its own and answers the load with that session's id, so the Thread said
//! `hello ready` and `resumed loaded` and looked like the old one (the real check of 2026-10-29, C14). Every other agent says `no session: ...`;
//! this is the same words for omp, for the one dialect that needs them. The stand-in is the answer that the bridge makes of `get_state`: a
//! `session/load` that is answered with the id of the session that omp is in.

use super::*;

const ASKED: &str = "00000000-0000-4000-8000-00000000c014";
/// The session that omp began instead: an id of its own, with nothing of the one that was asked for in it.
const BEGUN: &str = "01a184c8-7000-7000-8000-0123456789ab";

/// An omp Thread that is asked to go back to `session`, with the load not answered yet (it is the second request, after `initialize`).
fn omp_resuming(session: &str) -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, resume: Some(session.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "omp is asked for the session it was given");
    talk
}

/// The stand-in omp's answer to the load: the session that it is in, with the settings of one.
fn answers_with(talk: &mut Talk, session: &str) {
    let mut result = omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default");
    result["sessionId"] = json!(session);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
}

fn bad_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

fn is_up(told: &[chat::Event], session: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: known, .. } if known.as_deref() == Some(session)))
        && told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. }))
}

#[test]
fn a_resume_that_omp_answered_with_a_new_session_is_said_in_the_words_of_every_other_agent() {
    let mut talk = omp_resuming(ASKED);
    answers_with(&mut talk, BEGUN);
    let told = talk.heard();
    assert_eq!(bad_notes(&told), [format!("no session: omp does not have the session {ASKED}")], "{told:?}");
    assert_eq!(told.iter().rev().find(|event| **event != chat::Event::Beat), Some(&chat::Event::Over), "{told:?}");
    assert!(
        !told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. } | chat::Event::Resumed { .. })),
        "the Thread is not said to be up in the session that was asked for: {told:?}"
    );
    assert_eq!(talk.exit, None, "the window stays, to say why and to offer the way out, as it does for every other agent");
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "nothing is asked again");
}

#[test]
fn the_same_stand_in_with_a_known_id_still_resumes() {
    let mut talk = omp_resuming(ASKED);
    answers_with(&mut talk, ASKED);
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    assert!(is_up(&told, ASKED), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
}

#[test]
fn a_session_that_omp_names_by_its_file_or_by_a_part_of_its_id_is_the_session_that_was_asked_for() {
    // By its file (omp opens a session by it), answered with the id that is in the file's name.
    let file = "/home/p/.omp/agent/sessions/--work-project--/2026-10-27T01-00-00_beef.jsonl";
    let mut talk = omp_resuming(file);
    answers_with(&mut talk, "beef");
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty() && is_up(&told, "beef"), "{told:?}");
    // By the first part of its id (the list of sessions says eight characters), answered with the whole id.
    let mut talk = omp_resuming("01a184c8");
    answers_with(&mut talk, BEGUN);
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty() && is_up(&told, BEGUN), "{told:?}");
}

#[test]
fn only_the_dialect_that_does_not_refuse_is_looked_at() {
    // `omp acp` and every other agent that is not in omp's own protocol: an answer with another id is how it was before.
    let mut talk = Talk::new(Options { resume: Some(ASKED.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    answers_with(&mut talk, BEGUN);
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty() && is_up(&told, BEGUN), "{told:?}");
    // And a Thread that began no resume is begun, whatever the id: nothing was asked for.
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    answers_with(&mut talk, BEGUN);
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty() && !told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
}

#[test]
fn going_to_another_session_in_a_thread_that_is_up_has_its_own_way_back_and_is_not_a_failed_resume() {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    answers_with(&mut talk, "s1");
    talk.heard();
    let file = "/home/p/.omp/agent/sessions/--work-project--/2026-10-27T01-00-00_beef.jsonl";
    talk.says(chat::Input::OpenSession { session: file.into() });
    let load = talk.sent.last().expect("it asks the agent").clone();
    assert_eq!(load["method"], "session/load");
    let mut result = omp_session("openai/gpt-5.2", "high", &["low", "high"], "default");
    result["sessionId"] = json!("unrelated");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"].clone(), "result": result}));
    let told = talk.heard();
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("unrelated"))), "{told:?}");
}
