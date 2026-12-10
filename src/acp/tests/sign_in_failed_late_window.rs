//! A window that asks for the Thread after the agent's own sign-in failed. The sign-in that the agent runs itself is told to the windows while it goes on and taken back when it fails,
//! and the ways are asked again; a window that asks for all of it again from then on is told the ways, and no sign-in that goes on: the one that was there would otherwise be
//! put back to waiting for a browser that has nothing to wait for, with the question that it must answer under it.

use super::*;

/// A Thread of an agent that wants signing in and has offered its two ways, with the number of the question and the log of the window that was there.
fn asked_to_sign_in() -> (Talk, chat::ChatLog, u64) {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
    }});
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "API key is missing"}}));
    let mut window = chat::ChatLog::default();
    let told = talk.heard();
    for event in &told {
        window.apply(event.clone());
    }
    let (ask, ..) = ask_of(&told);
    (talk, window, ask)
}

/// What the window that was there is told since it last looked, which it keeps in its log, and returns.
fn heard(talk: &mut Talk, window: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        window.apply(event.clone());
    }
    told
}

#[test]
fn a_sign_in_of_the_agent_that_failed_is_not_told_again_to_a_window_that_asks_after_it() {
    let (mut talk, mut window, ask) = asked_to_sign_in();
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    heard(&mut talk, &mut window);
    assert!(window.agent_signing.is_some(), "the window that was there says that the agent signs itself in");
    // The agent says that it did not work, and the ways are asked again.
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "the key was not taken"}}));
    heard(&mut talk, &mut window);
    assert!(window.agent_signing.is_none(), "the sign-in is over for the window that was there");
    assert!(window.asked().is_some() && !talk.asks_is_empty(), "and the ways are asked again");
    // A second window asks for all of it again.
    talk.says(chat::Input::Resend);
    let told = heard(&mut talk, &mut window);
    assert_eq!(told.first(), Some(&chat::Event::Reset), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { .. })), "no sign-in goes on: {told:?}");
    assert!(window.agent_signing.is_none(), "the window that was there is not put back to waiting for the browser");
    assert!(window.asked().is_some(), "and still has the question");
    let mut late = chat::ChatLog::default();
    for event in &told {
        late.apply(event.clone());
    }
    assert!(late.agent_signing.is_none(), "the window that came later is not told that it goes on either");
    assert_eq!(late.asked().map(|asked| asked.id), window.asked().map(|asked| asked.id), "both have the same question");
    // The answer of either is the answer: the way is gone through again, and that is told to both.
    let (again, ..) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: again, choice: Some(1) });
    let after = heard(&mut talk, &mut window);
    assert!(after.iter().any(|event| matches!(event, chat::Event::SignInByAgent { on: true, .. })), "{after:?}");
    assert!(window.agent_signing.is_some());
}
