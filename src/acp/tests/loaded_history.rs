//! What a window is told when a session is gone back to, read the way the window reads it (`ChatLog`): the agent tells what was said and
//! done in it, the engine says that it is up and how the going back went, and NO turn of it ends in a `Done`, because a replay is not a
//! turn. `ChatLog::history` is how many items that told, so that the Thread can read the turns in it as over (`chat_ui::list_slots`).

use super::*;

/// The Thread that was found open in the window of the owner (`fix28_loaded_runs_fold`): a sentence, three pages, eighteen commands and the
/// answer, told by an agent that loads its sessions.
fn his_session(talk: &mut Talk) {
    in_session(talk, "sess-9", user_said("m1", "Fetch the three pages and run the checks"));
    in_session(talk, "sess-9", said("I will read the pages first."));
    for n in 0..3 {
        in_session(talk, "sess-9", call(&format!("f{n}"), &format!("Fetch https://example.com/{n}"), "fetch", "completed"));
    }
    for n in 0..18 {
        in_session(talk, "sess-9", call(&format!("c{n}"), &format!("Run check {n}"), "execute", "completed"));
    }
    in_session(talk, "sess-9", said("All of it is done."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
}

/// The events as a window applies them, one log for what was told.
fn log_of(told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

#[test]
fn a_session_that_is_loaded_tells_its_turn_with_no_end_and_the_log_keeps_all_of_it_as_history() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    his_session(&mut talk);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Done { .. })), "a replay is no turn, and a turn that ends is told by its end: {told:?}");
    let ready = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("it says that it is up");
    let resumed = told.iter().position(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })).expect("and how the going back went");
    let last_told = told.iter().rposition(|event| matches!(event, chat::Event::Said { text, .. } if text == "All of it is done.")).expect("the answer");
    assert!(last_told < ready && ready < resumed, "what was said in the session, then that it is up, then how it went: {told:?}");
    let log = log_of(told);
    assert_eq!(log.items.len(), 24, "his message, the sentence, 3 pages, 18 commands and the answer");
    assert_eq!(log.history, 24, "all of what the session told is its history");
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Footer { .. })), "no turn that was told again has a footer");
}

#[test]
fn a_window_that_comes_after_the_session_was_loaded_is_given_the_history_it_has_and_not_a_log_with_none() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    his_session(&mut talk);
    talk.heard();
    // Another window, or the same one after a hang-up of its connection, asks for all of it again (`window_resend`).
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(!again.iter().any(|event| matches!(event, chat::Event::Done { .. })), "{again:?}");
    let log = log_of(again);
    assert_eq!(log.items.len(), 24, "everything that was told");
    assert_eq!(log.history, 24, "and the log knows that it was history: its runs of work are shut as the first window's are");
}

#[test]
fn what_is_said_after_a_loaded_session_is_a_turn_of_this_window_and_not_history() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    his_session(&mut talk);
    let mut told = talk.heard();
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    in_session(&mut talk, "sess-9", call("l1", "Run live 1", "execute", "completed"));
    in_session(&mut talk, "sess-9", call("l2", "Run live 2", "execute", "completed"));
    told.extend(talk.heard());
    let log = log_of(told);
    assert_eq!(log.history, 24, "the message that was typed here and the work after it are lived, not told again");
    assert!(log.items.len() > 24, "{:?}", log.describe());
}
