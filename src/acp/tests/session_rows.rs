//! The rows of a Thread that opens on a session are what the agent tells of that session when it is loaded, in the order they were lived, whichever form each turn was made
//! in: a turn made in the agent's own screen is there as the Thread's own is, and nothing is kept from an earlier Thread of the pane to be shown instead (the window half of
//! this is `workspace::switch_rows_tests`). The agent here is a stand-in that tells a session with a turn of each form in it.

use super::*;

/// What a Thread has said of its rows, one word each: who said it, and what.
fn rows(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, .. } => Some(format!("user: {text}")),
            chat::Event::Said { text, .. } => Some(format!("said: {text}")),
            _ => None,
        })
        .collect()
}

#[test]
fn a_session_with_a_turn_of_each_form_is_told_in_the_order_it_was_lived_and_re_sends_nothing() {
    let mut talk = Talk::new(Options { resume: Some("ses_both".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    assert_eq!(talk.sent[1]["params"]["sessionId"], "ses_both", "the Thread goes back to the session of the pane, not to a new one");
    // The turn that the Thread lived, then the one that the person lived in the agent's own screen, as the agent replays them.
    in_session(&mut talk, "ses_both", user_said("m1", "first, in the Thread"));
    in_session(&mut talk, "ses_both", said("answer to the first"));
    in_session(&mut talk, "ses_both", user_said("m2", "second, on the screen"));
    in_session(&mut talk, "ses_both", said("answer to the second"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert_eq!(rows(&told), ["user: first, in the Thread", "said: answer to the first", "user: second, on the screen", "said: answer to the second"], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "the rows came as a replay of a session that was loaded: {told:?}");
    assert!(!talk.sent_methods().iter().any(|method| method == "session/prompt"), "history is read, never said to the agent again: {:?}", talk.sent_methods());
}

#[test]
fn a_session_that_the_agent_says_nothing_of_has_no_rows_and_none_are_made_up() {
    // An agent that loads a session and tells nothing (it keeps no history it can replay): the Thread is empty, as the agent says, and no row of an earlier Thread comes in its place.
    let mut talk = Talk::new(Options { resume: Some("ses_quiet".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert_eq!(rows(&told), Vec::<String>::new(), "{told:?}");
}
