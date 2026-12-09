//! What the bridge does for omp's background commands (`jobs.rs`): after a turn that left the session unsettled it asks omp's own `/jobs`, reads the reply for the commands that run and tells the engine, without a card
//! of the Thread; a Stop is the plain prompt `/jobs kill ID` and never a signal or a cancel; and nothing is asked where omp does not name the command as its own, for a word that omp does not know would go to the model
//! as a message of the person's. The frames are stand-ins in the shapes of the saved wire (`available_commands_update`, `prompt_result`, `command_output`). No agent runs.

use super::*;

/// omp 18.13.3's own list: `jobs` with its `full` and `kill`.
const COMMANDS: &str = r#"{"type":"available_commands_update","commands":[{"name":"jobs","description":"Show background jobs","input":{"hint":"[full|kill <id>|kill all]"},"subcommands":[{"name":"full","description":"Show full, untruncated command lines"},{"name":"kill","description":"Cancel a running background job","usage":"<id>|all"}],"source":"builtin"}]}"#;
const NO_KILL: &str = r#"{"type":"available_commands_update","commands":[{"name":"jobs","description":"Show background jobs","subcommands":[{"name":"full"}],"source":"builtin"}]}"#;
const AN_EXTENSIONS: &str = r#"{"type":"available_commands_update","commands":[{"name":"jobs","description":"Mine","subcommands":[{"name":"kill"}],"source":"extension"}]}"#;
const NOT_LISTED: &str = r#"{"type":"available_commands_update","commands":[{"name":"usage","description":"Show token usage","source":"builtin"}]}"#;
const SERVER: &str = "[bash_1] bash (running) - 2s\n  npm run dev\n";

fn bridge() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    bridge
}

/// A bridge whose omp has said what its commands are.
fn knowing(commands: &str) -> OmpRpcBridge {
    let mut bridge = bridge();
    bridge.from_rpc(commands);
    bridge
}

fn frames(lines: &[String]) -> Vec<Value> {
    lines.iter().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

/// The prompts among what the bridge wrote to omp: the id of the request and the words.
fn prompts(lines: &[String]) -> Vec<(String, String)> {
    frames(lines)
        .into_iter()
        .filter(|frame| frame["type"] == "prompt")
        .map(|frame| (frame["id"].as_str().unwrap_or_default().to_string(), frame["message"].as_str().unwrap_or_default().to_string()))
        .collect()
}

/// The kinds of command among what the bridge wrote to omp.
fn kinds(lines: &[String]) -> Vec<String> {
    frames(lines).iter().filter_map(|frame| frame["type"].as_str().map(str::to_string)).collect()
}

fn updates(told: &[Message]) -> Vec<Value> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

fn notices(told: &[Message]) -> Vec<Value> {
    updates(told).into_iter().filter(|update| update["sessionUpdate"] == "omp_jobs").collect()
}

fn answers(told: &[Message]) -> usize {
    told.iter().filter(|message| matches!(message, Message::Response { .. })).count()
}

fn from(bridge: &mut OmpRpcBridge, frame: Value) -> (Vec<String>, Vec<Message>) {
    bridge.from_rpc(&frame.to_string())
}

/// The person sends a prompt: the id of the request that carries it.
fn says(bridge: &mut OmpRpcBridge, acp: u64, text: &str) -> String {
    let (to_rpc, _) = bridge.from_engine(&request(acp, "session/prompt", json!({"sessionId": "omp-s1", "prompt": [{"type": "text", "text": text}]})));
    prompts(&to_rpc).pop().expect("the prompt went to omp").0
}

/// A turn of the person's that ended with omp saying that something could still wake the session: what the bridge wrote to omp and told the engine at the end.
fn unsettled(bridge: &mut OmpRpcBridge) -> (Vec<String>, Vec<Message>) {
    let id = says(bridge, 5, "start the server");
    from(bridge, json!({"type": "agent_start"}));
    from(bridge, json!({"type": "prompt_result", "id": id, "status": "completed", "sessionSettled": false}))
}

/// What omp writes for a prompt of the bridge's own: the answer to the request, the reply, and the end of the prompt.
fn omp_replies(bridge: &mut OmpRpcBridge, id: &str, command: &str, text: &str) -> (Vec<String>, Vec<Message>) {
    from(bridge, json!({"id": id, "type": "response", "command": "prompt", "success": true}));
    let told = from(bridge, json!({"type": "command_output", "command": command, "text": text}));
    let ended = from(bridge, json!({"type": "prompt_result", "id": id, "status": "completed", "agentInvoked": false, "sessionSettled": false}));
    assert!(updates(&ended.1).is_empty() && answers(&ended.1) == 0, "the end of a prompt of the bridge's own says nothing: {:?}", ended.1);
    told
}

/// A bridge that has been told of one command that runs.
fn with_a_server() -> OmpRpcBridge {
    let mut bridge = knowing(COMMANDS);
    let (to_rpc, _) = unsettled(&mut bridge);
    let read = prompts(&to_rpc).pop().expect("the commands were asked for").0;
    omp_replies(&mut bridge, &read, "jobs", SERVER);
    bridge
}

#[test]
fn a_turn_that_leaves_the_session_unsettled_asks_for_the_jobs_and_the_reply_becomes_rows_and_no_card() {
    let mut bridge = knowing(COMMANDS);
    let (to_rpc, told) = unsettled(&mut bridge);
    assert_eq!(answers(&told), 1, "the turn ends as it did: {told:?}");
    let asked = prompts(&to_rpc);
    assert_eq!(asked.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>(), ["/jobs"], "{to_rpc:?}");
    let (_, told) = omp_replies(&mut bridge, &asked[0].0, "jobs", SERVER);
    let said = notices(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert_eq!(said[0]["jobs"], json!([{"id": "bash_1", "command": "npm run dev"}]));
    assert_eq!(said[0]["canKill"], true);
    assert!(updates(&told).iter().all(|update| update["sessionUpdate"] != "tool_call"), "the reply is no card of the Thread: {told:?}");
}

#[test]
fn a_turn_that_settles_asks_nothing() {
    let mut bridge = knowing(COMMANDS);
    let id = says(&mut bridge, 5, "hello");
    let (to_rpc, _) = from(&mut bridge, json!({"type": "prompt_result", "id": id, "status": "completed", "sessionSettled": true}));
    assert!(prompts(&to_rpc).is_empty(), "{to_rpc:?}");
    let id = says(&mut bridge, 6, "and again");
    let (to_rpc, _) = from(&mut bridge, json!({"type": "prompt_result", "id": id, "status": "completed"}));
    assert!(prompts(&to_rpc).is_empty(), "an omp that does not say is not asked: {to_rpc:?}");
}

#[test]
fn nothing_is_asked_where_omp_does_not_name_jobs_as_its_own_for_the_word_would_go_to_the_model() {
    for (what, commands) in [("no list yet", None), ("a list without it", Some(NOT_LISTED)), ("an extension's command of that name", Some(AN_EXTENSIONS))] {
        let mut bridge = bridge();
        if let Some(commands) = commands {
            bridge.from_rpc(commands);
        }
        let (to_rpc, _) = unsettled(&mut bridge);
        assert!(prompts(&to_rpc).is_empty(), "{what}: {to_rpc:?}");
    }
}

#[test]
fn the_answer_to_the_request_for_the_commands_names_jobs_as_the_update_does() {
    let mut bridge = bridge();
    let commands: Value = serde_json::from_str(COMMANDS).unwrap();
    from(&mut bridge, json!({"id": "rpc_4", "type": "response", "command": "get_available_commands", "success": true, "data": {"commands": commands["commands"]}}));
    let (to_rpc, _) = unsettled(&mut bridge);
    assert_eq!(prompts(&to_rpc).len(), 1, "{to_rpc:?}");
}

#[test]
fn the_end_of_the_prompt_of_its_own_is_no_end_of_the_persons_turn() {
    let mut bridge = knowing(COMMANDS);
    let (to_rpc, _) = unsettled(&mut bridge);
    let read = prompts(&to_rpc).pop().unwrap().0;
    // The person goes on before the reply has come: the prompt of theirs waits for its own end.
    let theirs = says(&mut bridge, 6, "and now?");
    let (_, told) = from(&mut bridge, json!({"type": "prompt_result", "id": read, "status": "completed", "agentInvoked": false, "sessionSettled": false}));
    assert!(told.is_empty(), "the end of ours answers nobody and settles nothing: {told:?}");
    let (_, told) = from(&mut bridge, json!({"type": "prompt_result", "id": theirs, "status": "completed", "sessionSettled": true}));
    assert_eq!(answers(&told), 1, "{told:?}");
}

#[test]
fn a_reply_that_comes_in_the_answer_is_read_and_a_refused_prompt_ends_the_asking_and_is_asked_again_at_the_next_turn() {
    let mut bridge = knowing(COMMANDS);
    let (to_rpc, _) = unsettled(&mut bridge);
    let read = prompts(&to_rpc).pop().unwrap().0;
    let (_, told) = from(&mut bridge, json!({"id": read, "type": "response", "command": "prompt", "success": true, "data": {"agentInvoked": false, "output": SERVER}}));
    assert_eq!(notices(&told).len(), 1, "{told:?}");
    assert_eq!(updates(&told).len(), 1, "and nothing else, no message of the agent's: {told:?}");
    // The next turn asks again; a refusal of that ends it with no word, and the turn after asks once more.
    let (to_rpc, _) = unsettled(&mut bridge);
    let read = prompts(&to_rpc).pop().expect("asked again").0;
    let (to_rpc, told) = from(&mut bridge, json!({"id": read, "type": "response", "command": "prompt", "success": false, "error": "Agent is already processing"}));
    assert!(told.is_empty() && prompts(&to_rpc).is_empty(), "{told:?} {to_rpc:?}");
    let (to_rpc, _) = unsettled(&mut bridge);
    assert_eq!(prompts(&to_rpc).len(), 1, "{to_rpc:?}");
}

#[test]
fn the_frames_of_a_run_that_its_own_prompt_makes_do_not_make_another_asking() {
    let mut bridge = knowing(COMMANDS);
    let (to_rpc, _) = unsettled(&mut bridge);
    assert_eq!(prompts(&to_rpc).len(), 1);
    from(&mut bridge, json!({"type": "agent_start"}));
    let (to_rpc, _) = from(&mut bridge, json!({"type": "agent_end", "messages": [], "awaitingAsyncWork": true}));
    assert!(prompts(&to_rpc).is_empty(), "a prompt that is out is not asked twice: {to_rpc:?}");
}

#[test]
fn a_run_that_omp_began_by_itself_asks_at_its_end_and_a_run_of_the_persons_asks_at_the_end_of_its_prompt() {
    let mut bridge = knowing(COMMANDS);
    from(&mut bridge, json!({"type": "agent_start"}));
    let (to_rpc, _) = from(&mut bridge, json!({"type": "agent_end", "messages": [], "awaitingAsyncWork": true}));
    assert_eq!(prompts(&to_rpc).len(), 1, "a job woke the agent and another still runs: {to_rpc:?}");

    let mut bridge = knowing(COMMANDS);
    let id = says(&mut bridge, 5, "go");
    from(&mut bridge, json!({"type": "agent_start"}));
    let (to_rpc, _) = from(&mut bridge, json!({"type": "agent_end", "messages": [], "yielded": true, "isTerminal": true, "awaitingAsyncWork": true}));
    assert!(prompts(&to_rpc).is_empty(), "its prompt has not ended: {to_rpc:?}");
    let (to_rpc, _) = from(&mut bridge, json!({"type": "prompt_result", "id": id, "status": "completed", "sessionSettled": false}));
    assert_eq!(prompts(&to_rpc).len(), 1, "{to_rpc:?}");

    let mut bridge = knowing(COMMANDS);
    from(&mut bridge, json!({"type": "agent_start"}));
    let (to_rpc, _) = from(&mut bridge, json!({"type": "agent_end", "messages": [], "awaitingAsyncWork": false}));
    assert!(prompts(&to_rpc).is_empty(), "nothing is left to wake it: {to_rpc:?}");
}

#[test]
fn the_persons_own_jobs_is_still_a_card_of_the_thread() {
    let mut bridge = knowing(COMMANDS);
    let (_, told) = from(&mut bridge, json!({"type": "command_output", "command": "jobs", "text": SERVER}));
    assert!(updates(&told).iter().any(|update| update["sessionUpdate"] == "tool_call"), "{told:?}");
    assert!(notices(&told).is_empty());
    // And while a reading is out, a reply of another command is the person's too.
    let (to_rpc, _) = unsettled(&mut bridge);
    assert_eq!(prompts(&to_rpc).len(), 1);
    let (_, told) = from(&mut bridge, json!({"type": "command_output", "command": "context", "text": "# Context\n* system 4,102"}));
    assert!(updates(&told).iter().any(|update| update["sessionUpdate"] == "tool_call") && notices(&told).is_empty(), "{told:?}");
}

#[test]
fn a_stop_is_the_plain_prompt_and_never_a_signal_a_cancel_or_a_kill_of_all() {
    let mut bridge = with_a_server();
    let (to_rpc, told) = bridge.from_engine(&notice("omp/stop_job", json!({"jobId": "bash_1"})));
    assert_eq!(prompts(&to_rpc), [(prompts(&to_rpc)[0].0.clone(), "/jobs kill bash_1".to_string())], "{to_rpc:?}");
    assert_eq!(kinds(&to_rpc), ["prompt"], "no other command goes with it: {to_rpc:?}");
    assert!(told.is_empty(), "{told:?}");
    // The reply to it is no card and no row; the list that is asked for next says that the command is gone.
    let kill = prompts(&to_rpc)[0].0.clone();
    let (to_rpc, told) = omp_replies(&mut bridge, &kill, "jobs", "Cancelled job bash_1");
    assert!(told.is_empty(), "the words of omp's cancelling are not shown: {told:?}");
    let read = prompts(&to_rpc);
    assert_eq!(read.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>(), ["/jobs"], "{to_rpc:?}");
    let (_, told) = omp_replies(&mut bridge, &read[0].0, "jobs", "No background jobs\n");
    let said = notices(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert_eq!((said[0]["jobs"].clone(), said[0]["killed"].clone()), (json!([]), json!(["bash_1"])));
}

#[test]
fn a_stop_that_omp_has_no_kill_for_or_that_names_an_id_that_could_not_go_in_a_prompt_sends_nothing_and_says_so() {
    for (what, mut bridge, id) in [("no kill", knowing(NO_KILL), "bash_1"), ("the word that kills all", knowing(COMMANDS), "all"), ("an id with words in it", knowing(COMMANDS), "x; /jobs kill all")] {
        let (to_rpc, told) = bridge.from_engine(&notice("omp/stop_job", json!({"jobId": id})));
        assert!(to_rpc.is_empty(), "{what}: {to_rpc:?}");
        let said = notices(&told);
        assert_eq!(said.len(), 1, "{what}: {told:?}");
        assert_eq!(said[0]["failed"], json!([{"id": id, "why": ""}]), "{what}");
        assert!(said[0].get("jobs").is_none(), "{what}: a word with no list does not close any row: {told:?}");
    }
}

#[test]
fn a_stop_waits_while_a_turn_runs_and_goes_before_the_next_asking_when_it_ends() {
    let mut bridge = with_a_server();
    let theirs = says(&mut bridge, 6, "go on");
    from(&mut bridge, json!({"type": "agent_start"}));
    let (to_rpc, _) = bridge.from_engine(&notice("omp/stop_job", json!({"jobId": "bash_1"})));
    assert!(to_rpc.is_empty(), "no prompt is sent into a turn that runs: {to_rpc:?}");
    let (to_rpc, _) = from(&mut bridge, json!({"type": "prompt_result", "id": theirs, "status": "completed", "sessionSettled": false}));
    let asked: Vec<String> = prompts(&to_rpc).into_iter().map(|(_, words)| words).collect();
    assert_eq!(asked, ["/jobs kill bash_1"], "one prompt of its own at a time, the Stop first: {to_rpc:?}");
}

#[test]
fn a_stop_that_omp_refused_is_told_in_omps_words_and_a_stop_with_no_job_to_stop_is_not_pressed_twice() {
    let mut bridge = with_a_server();
    let (to_rpc, _) = bridge.from_engine(&notice("omp/stop_job", json!({"jobId": "bash_1"})));
    let kill = prompts(&to_rpc)[0].0.clone();
    // A second press while the first is out asks nothing more.
    let (again, _) = bridge.from_engine(&notice("omp/stop_job", json!({"jobId": "bash_1"})));
    assert!(again.is_empty(), "{again:?}");
    let (to_rpc, told) = from(&mut bridge, json!({"id": kill, "type": "response", "command": "prompt", "success": false, "error": "No job bash_1"}));
    assert!(to_rpc.is_empty(), "{to_rpc:?}");
    let said = notices(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert_eq!(said[0]["failed"], json!([{"id": "bash_1", "why": "No job bash_1"}]));
}

#[test]
fn a_session_that_settles_says_that_no_command_runs_once_and_before_the_end_of_the_turn_that_waits_for_it() {
    let mut bridge = with_a_server();
    let (_, told) = from(&mut bridge, json!({"type": "session_settled", "status": "idle"}));
    let said = notices(&told);
    assert_eq!(said.len(), 1, "{told:?}");
    assert_eq!(said[0]["jobs"], json!([]));
    let (_, told) = from(&mut bridge, json!({"type": "session_settled", "status": "idle"}));
    assert!(notices(&told).is_empty(), "said once: {told:?}");

    // By the result of a prompt: the rows are closed ahead of the answer, so that the Done of that turn does not wait for a command that is not there.
    let mut bridge = with_a_server();
    let theirs = says(&mut bridge, 6, "go on");
    let (_, told) = from(&mut bridge, json!({"type": "prompt_result", "id": theirs, "status": "completed", "sessionSettled": true}));
    let closing = told.iter().position(|message| matches!(message, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "omp_jobs"));
    let ending = told.iter().position(|message| matches!(message, Message::Response { .. }));
    assert!(closing.is_some() && ending.is_some() && closing < ending, "{told:?}");
}

#[test]
fn a_reply_that_lists_nothing_that_runs_says_so_and_a_session_that_never_had_a_command_says_nothing_when_it_settles() {
    let mut bridge = with_a_server();
    let (to_rpc, _) = unsettled(&mut bridge);
    let read = prompts(&to_rpc).pop().expect("asked again").0;
    let (_, told) = omp_replies(&mut bridge, &read, "jobs", "[bash_1] bash (completed) - 9s\n  npm run dev\n");
    assert_eq!(notices(&told)[0]["jobs"], json!([]), "{told:?}");

    let mut bridge = knowing(COMMANDS);
    let (_, told) = from(&mut bridge, json!({"type": "session_settled", "status": "idle"}));
    assert!(notices(&told).is_empty(), "{told:?}");
}
