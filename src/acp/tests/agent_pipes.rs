//! Faults that other products fixed after their users met them, checked against this engine (`fix165_agent_pipes_and_words`, items B2 and B3):
//! what a replay counts as news, and what an error that says only `<none>` is told as. B1 (an agent that shuts its output) is in `cli.rs`, beside the other tests of the agent's pipes.

use super::*;
use crate::wire::AgentState;

/// The session that an agent loads and tells again: three questions of a person, each with its answer, and a title.
fn replayed(talk: &mut Talk) {
    for n in 0..3 {
        in_session(talk, "sess-9", user_said(&format!("m{n}"), &format!("question {n}")));
        in_session(talk, "sess-9", said(&format!("answer {n}")));
    }
    in_session(talk, "sess-9", titled(json!("What was asked")));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
}

// ---- B2: a replay is no news

/// What a window counts as news about a pane is the word that the server is told (`Told::state`): a `Done` rings the pane, says `Finished` in
/// a banner and marks the tab. The agent names the session in the middle of a replay, and a title that is told with a state said `Done`
/// for a Thread that did nothing, a moment before the end of the load took it back.
#[test]
fn the_replies_of_a_session_that_is_loaded_are_history_and_count_for_no_news() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    replayed(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "the replies came as a replay: {told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Said { .. })).count(), 3, "the three replies are in the Thread: {told:?}");
    // The pane is still called by what the agent called the session.
    assert_eq!(titles_of(&talk.screen), ["What was asked"], "{:?}", talk.screen);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Titled { title: Some(title) } if title == "What was asked")), "{told:?}");
    // And nothing was told as a state: no ring, no banner, no mark.
    assert!(talk.told.iter().all(|told| told.state.is_none()), "a replay is not news: {:#?}", talk.told);
}

#[test]
fn a_title_that_comes_after_the_load_is_still_told_with_the_state_of_the_agent() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    replayed(&mut talk);
    talk.heard();
    talk.told.clear();
    // The session is open: what the agent says now is live, and names the work it did.
    in_session(&mut talk, "sess-9", titled(json!("A better name")));
    assert_eq!(titles_of(&talk.screen).last().map(String::as_str), Some("A better name"));
    let live = talk.told.last().unwrap_or_else(|| panic!("a live title is told: {:?}", talk.told));
    assert_eq!((live.state, live.task.as_deref()), (Some(AgentState::Done), Some("A better name")), "{live:?}");
}

// ---- B3: an error that says only `<none>`

// The words of a failure are the window's (`chat_states`), which the headless build has not.
#[cfg(feature = "gui")]
#[test]
fn a_turn_that_fails_with_none_as_its_reason_is_told_to_the_person_as_no_reason_given() {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(|| false, None);
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": "<none>"}}));
    let told = talk.heard();
    let words = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Done { how: chat::How::Failed, words, .. } => Some(words.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the turn ends as failed: {told:?}"));
    // What the agent said stays as it was said (the line has it behind `more`); what a person reads first is that it gave no reason.
    assert!(words.contains("<none>"), "{words}");
    let plain = crate::chat_states::plain_error(&words);
    assert_eq!(plain.line, "The agent gave no reason", "{words:?}");
    assert_eq!(plain.action, Some(crate::chat_states::Action::TryAgain), "{words:?}");
}
