//! A window that comes while an agent that is not signed in goes through its sign-in. The question that asks the way is told again, the same one, and answered from the window that was
//! there as it was. The sign-in that the agent runs itself is told again too: the telling again begins with `Reset`, which takes that word from every window that hears it, the one that
//! was there as much as the one that asked, so a window that is opened beside a Thread that waits for the browser must not leave it saying nothing of what it waits for.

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
fn a_window_that_comes_while_the_ways_to_sign_in_are_asked_is_asked_the_same_question() {
    let (mut talk, mut window, ask) = asked_to_sign_in();
    assert!(window.asked().is_some(), "the window that was there has the question");
    // The second window asks for all of it again: the question comes with the number it had, and nobody has answered it.
    talk.says(chat::Input::Resend);
    let told = heard(&mut talk, &mut window);
    assert_eq!(told.first(), Some(&chat::Event::Reset), "{told:?}");
    let (again, _, title, offers) = ask_of(&told);
    assert_eq!(again, ask, "{told:?}");
    assert_eq!(title, "Gemini CLI is not signed in");
    assert_eq!(offers, ["Log in with Google", "API key"]);
    assert!(window.asked().is_some(), "the window that was there still has the question after the telling again");
    assert!(!talk.asks_is_empty(), "the question still waits");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "nothing was sent to the agent for it");
    // The window that was there answers it as it would have: the way is gone through.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
}

#[test]
fn a_window_that_comes_while_the_agent_signs_itself_in_leaves_the_one_that_was_there_still_waiting_for_it() {
    let (mut talk, mut window, ask) = asked_to_sign_in();
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    heard(&mut talk, &mut window);
    assert!(window.agent_signing.is_some(), "the window that was there says that the agent signs itself in");
    // The second window asks for all of it again. The telling begins with `Reset`, which ends the sign-in for every window that hears it: it is told again after it.
    talk.says(chat::Input::Resend);
    let told = heard(&mut talk, &mut window);
    assert_eq!(told.first(), Some(&chat::Event::Reset), "{told:?}");
    assert!(window.agent_signing.is_some(), "the window that was there goes on saying what it waits for: {told:?}");
    let mut late = chat::ChatLog::default();
    for event in &told {
        late.apply(event.clone());
    }
    assert_eq!(late.agent_signing, window.agent_signing, "the window that came later is told the same: {told:?}");
    // The sign-in is over: a window that asks after it is told nothing of it, and what the windows keep of it is gone.
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    heard(&mut talk, &mut window);
    assert!(window.agent_signing.is_none(), "the sign-in that is over is not said");
    talk.says(chat::Input::Resend);
    let told = heard(&mut talk, &mut window);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::SignInByAgent { .. })), "{told:?}");
    assert!(window.agent_signing.is_none());
}
