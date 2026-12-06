//! The start: `initialize` answered by the bridge itself, the server opened when a session is asked for, a session taken back by the id that is stored, the folder, and `shutdown` when the Thread closes.

use super::*;

#[test]
fn the_engine_is_answered_initialize_at_once_and_the_server_is_not_asked_until_a_session_is_opened() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    assert!(rig.server.heard.is_empty(), "nothing is written to the server before a session is asked for: {:?}", rig.server.heard);
    let answer = rig.response_to(1).expect("the engine is answered").expect("initialize is not refused");
    assert_eq!(answer.pointer(PROMPT_WHILE_RUNNING), Some(&json!(true)), "the card reads this pointer to know that a message goes into the turn that runs");
    assert_eq!(answer.pointer("/agentCapabilities/loadSession"), Some(&json!(false)), "no session is loaded: what a session said is read from its own file");
    assert!(answer.pointer("/agentCapabilities/sessionCapabilities/resume").is_some(), "a session can be taken back");
}

#[test]
fn a_new_session_opens_the_server_with_the_folder_and_the_two_answers_the_client_gives() {
    let (rig, session) = open_rig(Server::new());
    assert_eq!(rig.server.methods(), ["initialize"], "the server makes the session itself with the first message, so no `session/new` is written");
    let params = &rig.server.params_of("initialize")[0];
    assert_eq!(params["cwd"], json!(FOLDER));
    assert_eq!(params["approvalRequests"], json!(true), "the decisions on operations are the Thread's");
    assert_eq!(params["capabilities"]["userQuestions"], json!(true), "the questions of the agent are the Thread's");
    assert_eq!((params["provider"].as_str(), params["model"].as_str()), (Some(wire::PROVIDER), Some(wire::MODEL)));
    assert!(!session.is_empty());
}

#[test]
fn the_request_that_began_the_session_is_answered_once_the_server_is_up_and_not_before() {
    let server = Server::new().answer("initialize", Reply::Silence);
    let mut rig = Rig::new(server);
    rig.engine(&initialize_request(1));
    rig.engine(&new_session_request(2, FOLDER));
    assert!(rig.response_to(2).is_none(), "the server has not answered `initialize`: the session is not open");
    let answered = json!({"jsonrpc": "2.0", "id": 1, "result": {"serverInfo": {"name": wire::SERVER_NAME}}}).to_string();
    rig.server_says(&answered);
    assert!(matches!(rig.response_to(2), Some(Ok(_))), "{:?}", rig.told);
}

#[test]
fn a_message_goes_to_the_server_as_a_prompt_of_the_session_and_is_answered_when_the_turn_ends() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "hello"));
    let prompts = rig.server.params_of("session/prompt");
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0], json!({"sessionId": session, "contentBlocks": [{"type": "text", "text": "hello"}]}));
    assert!(rig.response_to(3).is_none(), "the receipt is not the answer: the engine waits for the end of the turn");
    rig.server_says(&assistant_says(&session, "a1", "Hi there"));
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn"}))));
    let said = rig.updates_of("agent_message_chunk");
    assert_eq!(said.len(), 1);
    assert_eq!(said[0]["content"]["text"], json!("Hi there"));
}

#[test]
fn a_session_is_taken_back_by_the_id_that_is_stored_and_the_next_message_goes_under_it() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    rig.engine(&resume_request(2, "stored-id-7", FOLDER));
    assert_eq!(rig.server.methods(), ["initialize", "session/resume"]);
    assert_eq!(rig.server.params_of("session/resume"), [json!({"sessionId": "stored-id-7"})]);
    assert_eq!(rig.response_to(2), Some(Ok(json!({}))), "the engine is told the session is back");
    rig.engine(&prompt_request(3, "stored-id-7", "go on"));
    assert_eq!(rig.server.params_of("session/prompt")[0]["sessionId"], json!("stored-id-7"));
}

#[test]
fn a_message_said_while_the_server_opens_waits_and_goes_in_the_order_it_was_said() {
    let server = Server::new().answer("initialize", Reply::Silence);
    let mut rig = Rig::new(server);
    rig.engine(&initialize_request(1));
    rig.engine(&resume_request(2, "stored-id-7", FOLDER));
    rig.engine(&prompt_request(3, "stored-id-7", "first"));
    rig.engine(&prompt_request(4, "stored-id-7", "second"));
    assert_eq!(rig.server.methods(), ["initialize"], "nothing else is written while the server is not open");
    rig.server_says(&json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string());
    assert_eq!(rig.server.methods(), ["initialize", "session/resume", "session/prompt", "session/prompt"]);
    let words: Vec<String> = rig.server.params_of("session/prompt").iter().map(|params| params["contentBlocks"][0]["text"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(words, ["first", "second"]);
}

#[test]
fn the_folder_is_the_one_the_session_request_names_and_a_request_that_names_none_keeps_the_folder_it_had() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    rig.engine(&new_session_request(2, "/somewhere/else"));
    assert_eq!(rig.server.params_of("initialize")[0]["cwd"], json!("/somewhere/else"));
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    rig.engine(&engine_request(2, "session/new", json!({"cwd": "   ", "mcpServers": []})));
    assert!(rig.server.params_of("initialize")[0].get("cwd").is_none(), "an empty folder is no folder: the server is left its own");
}

#[test]
fn shutdown_is_written_when_the_thread_closes_after_a_session_opened_and_not_before() {
    let mut fresh = Rig::new(Server::new());
    fresh.close();
    assert!(fresh.server.heard.is_empty(), "a bridge that never opened the server has nothing to shut: {:?}", fresh.server.heard);
    let (mut rig, _) = open_rig(Server::new());
    rig.close();
    assert_eq!(rig.server.methods(), ["initialize", "shutdown"]);
}

#[test]
fn a_method_that_the_bridge_has_no_use_for_is_refused_in_the_words_of_acp_and_does_not_reach_the_server() {
    let (mut rig, session) = open_rig(Server::new());
    let before = rig.server.heard.len();
    rig.engine(&engine_request(9, "terminal/create", json!({"sessionId": session})));
    assert_eq!(rig.server.heard.len(), before);
    assert!(matches!(rig.response_to(9), Some(Err(message)) if message.contains("terminal/create")), "{:?}", rig.told);
}

#[test]
fn a_start_line_is_the_bridge_s_only_when_the_card_says_so_and_the_line_names_the_route() {
    let line = |words: &[&str]| words.iter().map(|word| (*word).to_string()).collect::<Vec<_>>();
    assert!(is_sdk_command(&line(&["dsh", "--profile", "sdk"])));
    assert!(is_sdk_command(&line(&["/usr/local/bin/dsh", "--profile=sdk"])));
    assert!(!is_sdk_command(&line(&["dsh", "--profile", "acp"])), "the way that every agent has is ACP");
    assert!(!is_sdk_command(&line(&["dsh"])));
    assert!(!is_sdk_command(&line(&["omp", "--profile", "sdk"])), "no other card has a second way in");
    assert!(!is_sdk_command(&[]));
}

#[test]
fn a_session_opened_a_second_time_in_one_process_starts_the_bridge_s_memory_afresh() {
    let (mut rig, first) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &first, "one"));
    rig.server_says(&event(&first, "request/context", json!({"contextWindow": 1000})));
    assert_eq!(rig.bridge.tracker.window, Some(1000));
    rig.engine(&new_session_request(4, FOLDER));
    let second = rig.response_to(4).and_then(Result::ok).and_then(|result| result["sessionId"].as_str().map(str::to_string)).expect("a second session");
    assert_ne!(first, second);
    assert_eq!(rig.bridge.tracker.window, None, "what was known of the first is not the second's");
}
