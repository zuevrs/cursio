//! A Stop: the server has nothing that cancels, so the process is ended and begun again, and the session is taken back by the id it has always been known by. These tests are what the Thread comes to
//! across that: the engine is answered at once, what is at work is said before it ends, the new bridge opens the server in the order that keeps history and messages, a second Stop while it opens
//! begins nothing, and a session that another dsh holds is told in plain words.

use super::*;
use crate::io_words::with_next;

/// What a Stop at a turn that runs asks of the loop that runs the agent, where the bridge said it.
fn stopped(rig: &Rig) -> Option<Stopped> {
    rig.told.iter().find_map(stopped_of)
}

/// How many times the bridge asked for the process to be ended.
fn asked_to_end(rig: &Rig) -> usize {
    rig.told.iter().filter(|message| stopped_of(message).is_some()).count()
}

/// The process that the loop begins in place of the one that ended: a new bridge, and the line that the marker carries as the first thing it is told, and then what the engine said after the Stop.
fn begun_again(stopped: &Stopped, server: Server, then: &[String]) -> Rig {
    let mut fresh = Rig::new(server);
    fresh.engine(&stopped.resume);
    for line in then {
        fresh.engine(line);
    }
    fresh
}

/// What the engine was told, one word for each message, in order.
fn story(rig: &Rig) -> Vec<String> {
    rig.told
        .iter()
        .map(|message| match message {
            Message::Notice { method, params } if method == "session/update" => params["update"]["sessionUpdate"].as_str().unwrap_or("?").to_string(),
            Message::Notice { method, .. } if method == STOPPED => "stopped".to_string(),
            Message::Notice { method, .. } => method.clone(),
            Message::Request { method, .. } => format!("asks {method}"),
            Message::Response { id, .. } => format!("answers {id}"),
        })
        .collect()
}

/// The server's answer to its first request, which a test says by hand where it is held back (`Reply::Silence`).
fn initialized_by_server() -> String {
    json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string()
}

/// A turn that runs with the prompt of id 3.
fn at_work() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.forget();
    (rig, session)
}

#[test]
fn a_stop_answers_the_turn_cancelled_at_once_and_asks_for_the_process_to_end_and_begin_again() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a Stop at a turn that runs ends the process");
    assert_eq!(stopped.generation, rig.bridge.generation);
    assert_eq!(stopped.answers, [Message::Response { id: json!(3), result: Ok(json!({"stopReason": "cancelled"})) }], "the engine waits for this, and the Thread shows Stopped when it has it");
    assert_eq!(story(&rig), ["stopped"], "nothing else is said: the answers are in the marker, so that the loop gives them to the engine before it ends the process");
    let resume: Value = serde_json::from_str(&stopped.resume).expect("the first line of the next bridge is JSON");
    assert_eq!(resume["method"], json!(RESUME));
    assert_eq!(resume["params"]["session"], json!(session));
    assert_eq!(resume["params"]["cwd"], json!(FOLDER));
    assert!(!rig.server.methods().contains(&"session/cancel".to_string()), "the server has no cancel: {:?}", rig.server.methods());
    assert_eq!(rig.server.methods(), ["initialize", "session/prompt"], "nothing is written to the server that is to end");
}

#[test]
fn a_bridge_that_was_stopped_hears_and_says_nothing_more() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let heard = rig.server.heard.len();
    rig.engine(&prompt_request(4, &session, "again"));
    rig.engine(&cancel_notice(&session));
    rig.server_says(&assistant_says(&session, "late", "a word that the ended process said"));
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(rig.server.heard.len(), heard, "nothing is written to a process that is to end");
    assert_eq!(asked_to_end(&rig), 1, "a second Stop at the old bridge asks for nothing more");
    assert!(rig.updates_of("agent_message_chunk").is_empty(), "{:?}", rig.updates());
    assert!(rig.close().server.methods().iter().all(|method| method != "shutdown"), "there is no process to say shutdown to");
}

#[test]
fn the_new_process_opens_the_server_and_takes_the_session_back_by_the_same_id_before_it_does_anything_else() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).unwrap();
    let mut fresh = begun_again(&stopped, Server::new(), &[]);
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"], "the order that keeps history: the server is up, and then the session is taken back");
    assert_eq!(fresh.server.params_of("initialize")[0]["cwd"], json!(FOLDER), "the same folder");
    assert_eq!(fresh.server.params_of("session/resume"), [json!({"sessionId": session})], "the same id, which is what its log is under");
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "no request of the engine waits for the new process, so it is told nothing: {:?}", fresh.told);
    // The Thread goes on in the same session.
    fresh.engine(&prompt_request(7, &session, "go on"));
    assert_eq!(fresh.server.params_of("session/prompt").len(), 1);
    assert_eq!(fresh.server.params_of("session/prompt")[0]["sessionId"], json!(session));
    assert!(!is_latest(rig.bridge.generation), "the bridge of the process that ended is not the newest any more, so its request is stale if it comes again");
}

#[test]
fn what_the_person_typed_while_the_new_process_opens_waits_and_goes_after_the_session_is_taken_back() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).unwrap();
    let server = Server::new().answer("initialize", Reply::Silence);
    let mut fresh = begun_again(&stopped, server, &[prompt_request(6, &session, "first of what waits"), prompt_request(7, &session, "second of what waits")]);
    assert_eq!(fresh.server.methods(), ["initialize"], "nothing goes before the server is up");
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "{:?}", fresh.told);
    fresh.server_says(&initialized_by_server());
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume", "session/prompt", "session/prompt"]);
    let words: Vec<String> = fresh.server.params_of("session/prompt").iter().map(|params| params["contentBlocks"][0]["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(words, ["first of what waits", "second of what waits"], "in the order that they were typed");
    assert!(fresh.server.params_of("session/prompt").iter().all(|params| params["sessionId"] == json!(session)));
}

#[test]
fn a_second_stop_while_the_new_process_opens_begins_no_second_process() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).unwrap();
    let server = Server::new().answer("initialize", Reply::Silence);
    let mut fresh = begun_again(&stopped, server, &[prompt_request(6, &session, "typed meanwhile")]);
    fresh.engine(&cancel_notice(&session));
    assert_eq!(asked_to_end(&fresh), 0, "there is nothing at the server to end, and a process that does not run yet is not ended twice");
    assert_eq!(fresh.response_to(6), Some(Ok(json!({"stopReason": "cancelled"}))), "what waited is answered cancelled, and never sent");
    fresh.engine(&cancel_notice(&session));
    assert_eq!(asked_to_end(&fresh), 0);
    fresh.server_says(&initialized_by_server());
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"], "the process that opens goes on and takes the session back; the message that was cut off is not sent");
    // Once it is open, a message goes, and a Stop of that turn is the first that ends it.
    fresh.engine(&prompt_request(8, &session, "after"));
    assert_eq!(fresh.server.params_of("session/prompt").len(), 1);
    fresh.forget();
    fresh.engine(&cancel_notice(&session));
    assert_eq!(asked_to_end(&fresh), 1);
}

#[test]
fn a_bridge_that_is_not_the_newest_is_known_for_stale() {
    let first = DshSdkBridge::new();
    let second = DshSdkBridge::new();
    assert!(!is_latest(first.generation), "the newer bridge was made after it");
    assert!(second.generation > first.generation);
}

#[test]
fn a_stop_with_nothing_at_the_server_ends_no_process() {
    // A server that is open and quiet.
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.engine(&cancel_notice(&session));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // The turn that was over: its prompt was answered.
    rig.engine(&prompt_request(3, &session, "work"));
    rig.server_says(&user_message(&session, "m1", "work"));
    rig.server_says(&turn_end(&session, "completed"));
    rig.forget();
    rig.engine(&cancel_notice(&session));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // And the bridge works as it did.
    rig.engine(&prompt_request(4, &session, "more"));
    assert_eq!(rig.server.params_of("session/prompt").len(), 2);
}

#[test]
fn what_is_at_work_is_said_before_it_ends_with_the_process() {
    let (mut rig, session) = at_work();
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c1", "name": "subagent", "arguments": {"name": "scout", "task": "find the loaders"}})));
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    rig.server_says(&event(&session, "job/registered", json!({"jobId": "j1"})));
    rig.server_says(&server_request(json!("a1"), "approval/request", json!({"toolName": "bash", "callId": "c2", "reason": "run the build"})));
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let notes: Vec<String> = rig.updates_of("notice").iter().filter_map(|note| note["message"].as_str().map(str::to_string)).collect();
    assert_eq!(notes, ["Stopping dsh ends its process, so its subagents end with it: scout", "Stopping dsh ends its process, so the background jobs it runs end with it"]);
    assert_eq!(story(&rig), ["notice", "notice", "$/cancel_request", "subagent_update", "stopped"], "what is at work is said, the card that waits is taken back, the helper is ended, and the process after all of it");
    let ended = rig.updates_of("subagent_update");
    assert_eq!(ended[0]["sessionId"], json!("child-1"));
    assert_eq!(ended[0]["state"]["stopReason"], json!("cancelled"), "no row of the roster stays at work");
    // The card that waited is gone: a late answer to it is nobody's, here and in the process that follows.
    let late = json!({"jsonrpc": "2.0", "id": "dsh-ask-1", "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}).to_string();
    let mut fresh = begun_again(&stopped(&rig).unwrap(), Server::new(), &[]);
    fresh.engine(&late);
    assert!(fresh.server.answers_heard().is_empty(), "nothing is granted that nobody asked for: {:?}", fresh.server.heard);
}

#[test]
fn the_window_that_the_old_process_knew_goes_with_the_session_to_the_new_one() {
    let (mut rig, session) = at_work();
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    rig.engine(&cancel_notice(&session));
    let resume: Value = serde_json::from_str(&stopped(&rig).unwrap().resume).unwrap();
    assert_eq!(resume["params"]["window"], json!(128000));
    let mut fresh = begun_again(&stopped(&rig).unwrap(), Server::new(), &[]);
    fresh.server_says(&event(&session, "assistant/message", json!({"message": {"id": "a1", "content": [{"type": "text", "text": "hello again"}]}, "usage": {"totalTokens": 5000}})));
    let usage = fresh.updates_of("usage_update");
    assert_eq!(usage.len(), 1, "{:?}", fresh.updates());
    assert_eq!((usage[0]["used"].as_u64(), usage[0]["size"].as_u64()), (Some(5000), Some(128000)), "the size is not asked again: the server does not say it when it did not change");
}

#[test]
fn a_session_that_another_dsh_holds_is_told_in_plain_words_and_is_tried_again_with_the_next_message() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).unwrap();
    let held = "session \"s1\" is already owned by an active write handle";
    let server = Server::new().answer("session/resume", Reply::Failure(-32000, held));
    let mut fresh = begun_again(&stopped, server, &[]);
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"]);
    let words = with_next("This session is open in another dsh", "Close it there, or wait for it to end, and send your message again");
    let notes: Vec<Value> = fresh.updates_of("notice");
    assert_eq!(notes.len(), 1, "{:?}", fresh.told);
    assert_eq!(notes[0]["message"], json!(words));
    assert_eq!(notes[0]["level"], json!("error"));
    assert!(!words.contains("write handle") && !words.contains("-32000"), "the wire's words are not the person's: {words}");
    // The next message tries once more: the other dsh may have let go.
    fresh.forget();
    fresh.engine(&prompt_request(7, &session, "once more"));
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume", "session/resume", "session/prompt"]);
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "{:?}", fresh.told);
}

#[test]
fn a_message_that_waited_for_a_session_that_would_not_come_back_is_answered_with_the_words() {
    let (mut rig, session) = at_work();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).unwrap();
    let server = Server::new().answer("initialize", Reply::Silence).answer("session/resume", Reply::Failure(-32000, "no such session"));
    let mut fresh = begun_again(&stopped, server, &[prompt_request(6, &session, "typed meanwhile")]);
    fresh.server_says(&initialized_by_server());
    let words = with_next("dsh has no record of this session any more", "Start a new Thread to go on");
    assert_eq!(fresh.response_to(6), Some(Err(words)), "the message that waited has the words as its answer");
    assert!(fresh.updates_of("notice").is_empty(), "and the Thread is not told twice: {:?}", fresh.updates());
    assert_eq!(fresh.server.params_of("session/prompt").len(), 0, "the message is not sent to a server that has no session");
}

#[test]
fn a_new_bridge_given_no_session_in_its_first_line_does_nothing_and_a_first_line_is_heard_once() {
    let mut fresh = Rig::new(Server::new());
    fresh.engine(&engine_notice(RESUME, json!({"cwd": FOLDER})));
    assert!(fresh.server.heard.is_empty() && fresh.told.is_empty(), "no session is named: nothing begins");
    fresh.engine(&engine_notice(RESUME, json!({"session": "s-9", "cwd": FOLDER})));
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"]);
    fresh.engine(&engine_notice(RESUME, json!({"session": "s-10", "cwd": FOLDER})));
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"], "a bridge that has begun is not begun again by a second line");
    assert_eq!(fresh.server.params_of("session/resume"), [json!({"sessionId": "s-9"})]);
}
