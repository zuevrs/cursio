//! A decision of dsh that waits when the person presses Stop, with a message behind it: the process that ends takes nothing granted with it, the card is taken back, what waited comes back
//! to the field and goes once, in the session that the new process takes back, when it is sent again. The engine of the Thread, the bridge and a stand-in for the server are joined as in the
//! program (`DshWired`); no real dsh runs.

use super::*;

fn hows(told: &[chat::Event]) -> Vec<chat::How> {
    dones(told).into_iter().map(|(how, _)| how).collect()
}

#[test]
fn a_decision_that_waits_when_the_person_stops_is_granted_by_no_process_and_what_waited_goes_once_to_the_session_that_comes_back() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&server_request(json!(31), "approval/request", json!({"toolName": "bash", "callId": "c31", "reason": "run the build"})));
    let (ask, ..) = ask_of(&wired.heard());
    // What is said while the decision waits waits too.
    wired.say("then this");
    assert_eq!(wired.prompts_at_server(), ["go"], "it waits behind the decision");

    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert_eq!(hows(&told), [chat::How::Stopped], "the turn ends once, as a stopped one: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == ask)), "the card is taken back: {told:?}");
    let back: Vec<Vec<String>> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, .. } => Some(texts.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(back, [vec!["then this".to_string()]], "what waited comes back to the field: {told:?}");
    assert_eq!(wired.ended.len(), 1, "the process ended");
    assert!(wired.ended[0].answers_heard().is_empty(), "the process that ended was granted or refused nothing: {:?}", wired.ended[0].answers_heard());
    assert!(wired.server.answers_heard().is_empty(), "and the one that begins was told nothing of it: {:?}", wired.server.answers_heard());

    // A press on a card that was still in the window comes too late, and is an answer to nobody.
    wired.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(wired.ended[0].answers_heard().is_empty() && wired.server.answers_heard().is_empty(), "a late press grants nothing");

    // The new process takes the session back by its id, and nothing of what waited went to it.
    assert_eq!(wired.server.methods(), ["initialize", "session/resume"]);
    assert_eq!(wired.server.params_of("session/resume"), [json!({"sessionId": session})]);
    assert_eq!(wired.prompts_at_server(), Vec::<String>::new());

    // The person sends it again: once, in the same session, and its end is its own.
    wired.say("then this");
    assert_eq!(wired.prompts_at_server(), ["then this"]);
    assert_eq!(wired.server.params_of("session/prompt")[0]["sessionId"], json!(session));
    wired.heard();
    wired.server_says(&user_message(&session, "m2", "then this"));
    wired.server_says(&turn_end(&session, "completed"));
    assert_eq!(hows(&wired.heard()), [chat::How::Fine]);
    assert_eq!(wired.prompts_at_server(), ["then this"], "nothing was sent twice");
}
