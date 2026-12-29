//! The modes and commands of dsh over its SDK, at the bridge: what the engine is told once a session is open, what a message that is a command comes to, how a command ends, what the Mode control does, what the
//! events of the mode, the preset and the goal come to, and what a Stop does to a command or a change of the mode that waits. The shapes that the server says of them are ASSUMED where `commands.rs` says so: these tests
//! are what the bridge DOES with the shapes that it reads, so a real capture that corrects a name changes `commands.rs` and the lines here that say it, and nothing else.

use super::*;

/// The Mode control chooses `value`, as the engine asks it of an agent that has the mode as an option.
fn choose(rig: &mut Rig, id: u64, session: &str, value: &str) {
    rig.engine(&engine_request(id, "session/set_config_option", json!({"sessionId": session, "configId": "mode", "value": value})));
}

/// The notes that the engine was told, as `(level, words)`.
fn notes(rig: &Rig) -> Vec<(String, String)> {
    rig.updates_of("notice").iter().map(|note| (note["level"].as_str().unwrap_or_default().to_string(), note["message"].as_str().unwrap_or_default().to_string())).collect()
}

/// The answer of a prompt that a turn or a command ended well.
fn end_turn() -> Value {
    json!({"stopReason": "end_turn"})
}

/// What a Stop at the bridge asks of the loop that runs the agent, where the bridge said it.
fn stopped(rig: &Rig) -> Option<Stopped> {
    rig.told.iter().find_map(stopped_of)
}

/// How the mode shows in the options that the engine was last told, or in an answer that holds them.
fn mode_in(options: &Value) -> Option<&str> {
    options["configOptions"].as_array()?.iter().find(|option| option["id"] == json!("mode"))?["currentValue"].as_str()
}

/// What the engine was told, one word for each message, in order.
fn story(rig: &Rig) -> Vec<String> {
    rig.told
        .iter()
        .map(|message| match message {
            Message::Notice { method, params } if method == "session/update" => params["update"]["sessionUpdate"].as_str().unwrap_or("?").to_string(),
            Message::Notice { method, .. } => method.clone(),
            Message::Request { method, .. } => format!("asks {method}"),
            Message::Response { id, .. } => format!("answers {id}"),
        })
        .collect()
}

#[test]
fn an_open_session_tells_the_engine_its_mode_and_its_commands_after_its_own_answer() {
    let (rig, _) = open_rig(Server::new());
    assert_eq!(story(&rig), ["answers 1", "answers 2", "config_option_update", "available_commands_update"], "the answer to the session is what it was, and the mode and the commands come after it as any agent's do");
    let options = &rig.updates_of("config_option_update")[0];
    let mode = &options["configOptions"][0];
    assert_eq!((mode["id"].as_str(), mode["category"].as_str()), (Some("mode"), Some("mode")), "{options}");
    assert_eq!(mode["currentValue"], json!("agent"), "a session that was just made edits");
    let values: Vec<&str> = mode["options"].as_array().expect("the modes").iter().filter_map(|option| option["value"].as_str()).collect();
    assert_eq!(values, ["agent", "plan"], "the two modes that dsh has: no ask mode is offered, for there is none (the permissions are an option of their own)");
    assert_eq!(options["configOptions"].as_array().map(Vec::len), Some(2), "the mode and the permissions, told together: {options}");
    assert_eq!(options["configOptions"][1]["id"], json!("permission"), "{options}");
    let listed: Vec<String> = rig.updates_of("available_commands_update")[0]["availableCommands"].as_array().expect("the commands").iter().filter_map(|command| command["name"].as_str().map(str::to_string)).collect();
    assert_eq!(listed, ["compact", "goal", "permission"], "`plan` is the Mode control and is not listed a second time");
    assert!(rig.updates_of("available_commands_update")[0]["availableCommands"].as_array().unwrap().iter().all(|command| command["input"]["hint"].is_string()), "each takes words after its name");
}

#[test]
fn a_session_taken_back_is_announced_the_same_way_and_its_answer_is_what_it_was() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    rig.engine(&resume_request(2, "stored-id-7", FOLDER));
    assert_eq!(rig.response_to(2), Some(Ok(json!({}))), "the answer to `session/resume` is empty, as it was");
    assert_eq!(rig.updates_of("config_option_update").len(), 1);
    assert_eq!(rig.updates_of("available_commands_update").len(), 1);
}

#[test]
fn the_answer_to_initialize_says_that_dsh_begins_turns_of_its_own() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    let answer = rig.response_to(1).expect("the engine is answered").expect("initialize is not refused");
    assert_eq!(answer.pointer(STARTS_OWN_TURNS), Some(&json!(true)), "the card reads this pointer: the rounds of a goal and the fire of a reminder are turns that no message of the Thread began");
    assert_eq!(answer.pointer(PROMPT_WHILE_RUNNING), Some(&json!(true)), "and what it said before stays");
    // The card follows the turns of dsh's own only where that answer says so: ACP's answer says nothing of it.
    let card = crate::vendors::VendorId::Dsh.spec();
    assert!(card.acp_quirks.starts_own_turns(&answer));
    assert!(!card.acp_quirks.starts_own_turns(&json!({})));
    assert!(!card.acp_quirks.starts_own_turns(&json!({"agentCapabilities": {"_meta": {"dsh": {"startsOwnTurns": "yes"}}}})), "a word is not the fact");
}

#[test]
fn a_message_that_is_one_command_goes_as_a_query_and_not_as_a_prompt_to_the_model() {
    for line in ["/compact", "/compact keep the failing tests", "/goal make the build green", "/permission strict", "/compact\n"] {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
        rig.forget();
        rig.engine(&prompt_request(3, &session, line));
        assert_eq!(rig.server.methods(), ["initialize", "session/query"], "{line:?}: no prompt reaches the model");
        assert_eq!(rig.server.queries(), [line.trim_end()], "{line:?}: the line as it was typed, to the end of its last word");
        assert_eq!(rig.server.params_of("session/query")[0]["sessionId"], json!(session), "{line:?}");
        assert!(rig.response_to(3).is_none(), "{line:?}: the prompt is answered when the command ends: {:?}", rig.told);
        assert!(rig.bridge.prompts.is_empty(), "{line:?}: a command is no turn, so nothing waits for the end of one");
    }
}

#[test]
fn a_message_that_only_has_a_command_in_it_goes_as_the_message_it_is() {
    for line in ["compact the context", " /compact", "please /compact", "/compaction", "/Compact", "/ compact", "/model", "/compact-now", "/plan look at the loaders first"] {
        let (mut rig, session) = open_rig(Server::new());
        rig.engine(&prompt_request(3, &session, line));
        assert_eq!(rig.server.methods(), ["initialize", "session/prompt"], "{line:?}");
        assert!(rig.server.queries().is_empty(), "{line:?}");
    }
    // A picture or a second block with it is a message for the model too.
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&engine_request(3, "session/prompt", json!({"sessionId": session, "prompt": [{"type": "text", "text": "/compact"}, {"type": "text", "text": "and look at this"}]})));
    assert_eq!(rig.server.methods(), ["initialize", "session/prompt"]);
    assert!(rig.server.queries().is_empty());
}

#[test]
fn a_command_is_over_when_the_server_answers_its_query_and_the_prompt_that_carried_it_is_answered_so() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "/compact"));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
    assert_eq!(rig.server.methods(), ["initialize", "session/query"]);
    assert!(rig.bridge.prompts.is_empty());
    // The bridge goes on: the next message is a message.
    rig.engine(&prompt_request(4, &session, "go on"));
    assert_eq!(rig.server.methods(), ["initialize", "session/query", "session/prompt"]);
}

#[test]
fn a_server_that_refuses_the_query_fails_the_command_in_its_own_words_after_the_name_of_the_command() {
    let refused = Server::new().answer("session/query", Reply::Failure(-32602, "no such preset: bogus"));
    let (mut rig, session) = open_rig(refused);
    rig.engine(&prompt_request(3, &session, "/permission bogus"));
    let Some(Err(why)) = rig.response_to(3) else { panic!("the command failed: {:?}", rig.told) };
    assert!(why.contains("/permission") && why.contains("no such preset: bogus"), "{why}");
    // An older dsh that has no such method says so, and the Thread says which command it was.
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Failure(-32601, "method not found")));
    rig.engine(&prompt_request(3, &session, "/compact"));
    let Some(Err(why)) = rig.response_to(3) else { panic!("the command failed: {:?}", rig.told) };
    assert!(why.contains("/compact") && why.contains("method not found"), "{why}");
    // Nothing is left that waits: the next message goes.
    rig.engine(&prompt_request(4, &session, "go on"));
    assert_eq!(rig.server.params_of("session/prompt").len(), 1);
}

#[test]
fn an_answer_that_says_that_the_command_failed_is_its_failure() {
    for answer in [json!({"error": "no such preset"}), json!({"ok": false, "error": {"message": "no such preset"}}), json!({"success": false, "message": "no such preset"}), json!({"status": "failed", "output": "no such preset"})] {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Result(answer.clone())));
        rig.engine(&prompt_request(3, &session, "/permission bogus"));
        let Some(Err(why)) = rig.response_to(3) else { panic!("{answer}: the command failed: {:?}", rig.told) };
        assert!(why.contains("/permission") && why.contains("no such preset"), "{answer}: {why}");
    }
}

#[test]
fn the_notice_that_a_query_completed_ends_a_command_that_waits_and_the_answer_after_it_changes_nothing() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/compact"));
    // A notice of another session is not this one's.
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": "child-1"})));
    assert!(rig.response_to(3).is_none(), "{:?}", rig.told);
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session})));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
    // The answer comes at last: it ends nothing a second time.
    let id = rig.server.first_query_id().expect("the query was written");
    rig.server_says(&json!({"jsonrpc": "2.0", "id": id, "result": {}}).to_string());
    assert_eq!(rig.responses().iter().filter(|(id, _)| id.as_u64() == Some(3)).count(), 1, "answered once: {:?}", rig.told);
}

#[test]
fn the_event_that_a_command_is_done_ends_it_and_the_event_that_it_began_does_not() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/permission bogus"));
    rig.server_says(&event(&session, "command/run", json!({"name": "permission"})));
    assert!(rig.response_to(3).is_none(), "the start of a command is not its end: {:?}", rig.told);
    rig.server_says(&event(&session, "command/done", json!({"name": "permission", "ok": false, "error": "no such preset"})));
    let Some(Err(why)) = rig.response_to(3) else { panic!("{:?}", rig.told) };
    assert!(why.contains("/permission") && why.contains("no such preset"), "{why}");
    // A command that was done well.
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/compact"));
    rig.server_says(&event(&session, "command/done", json!({"name": "compact"})));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
}

#[test]
fn what_permission_and_goal_printed_is_said_in_the_thread_and_what_compact_printed_is_not() {
    for (line, said) in [("/permission strict", true), ("/goal ship it", true), ("/compact", false)] {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Result(json!({"output": "the answer of the command"}))));
        rig.forget();
        rig.engine(&prompt_request(3, &session, line));
        let said_words: Vec<String> = notes(&rig).into_iter().map(|(_, words)| words).collect();
        assert_eq!(said_words, if said { vec!["the answer of the command".to_string()] } else { Vec::new() }, "{line}");
        assert_eq!(rig.response_to(3), Some(Ok(end_turn())), "{line}");
    }
}

#[test]
fn a_command_typed_while_a_turn_runs_goes_to_the_server_at_once_and_the_turn_goes_on() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.engine(&prompt_request(4, &session, "/compact"));
    assert_eq!(rig.server.methods(), ["initialize", "session/prompt", "session/query"]);
    assert_eq!(rig.response_to(4), Some(Ok(end_turn())), "the command is over when the server says so");
    assert!(rig.response_to(3).is_none(), "and the turn that runs goes on");
    rig.server_says(&user_message(&session, "m1", "work"));
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
}

#[test]
fn the_mode_control_puts_the_session_in_plan_mode_and_out_of_it_by_dsh_s_own_command() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    choose(&mut rig, 4, &session, "plan");
    assert_eq!(rig.server.queries(), ["/plan"]);
    let answer = rig.response_to(4).expect("answered").expect("the mode changed");
    assert_eq!(mode_in(&answer), Some("plan"), "the answer holds the options as they are now: {answer}");
    assert!(rig.bridge.tracker.plan);
    choose(&mut rig, 5, &session, "agent");
    assert_eq!(rig.server.queries(), ["/plan", "/plan off"]);
    assert_eq!(mode_in(&rig.response_to(5).unwrap().unwrap()), Some("agent"));
    assert!(!rig.bridge.tracker.plan);
    // `session/set_mode` is the same, and its answer is empty.
    rig.engine(&engine_request(6, "session/set_mode", json!({"sessionId": session, "modeId": "plan"})));
    assert_eq!(rig.server.queries(), ["/plan", "/plan off", "/plan"]);
    assert_eq!(rig.response_to(6), Some(Ok(json!({}))));
    assert!(rig.bridge.tracker.plan);
}

#[test]
fn a_mode_that_dsh_does_not_have_and_an_option_that_is_not_the_mode_are_refused_and_reach_no_server() {
    let (mut rig, session) = open_rig(Server::new());
    let before = rig.server.heard.len();
    for (id, params) in [
        (4, json!({"sessionId": session, "configId": "mode", "value": "ask"})),
        (5, json!({"sessionId": session, "configId": "mode", "value": ""})),
        (6, json!({"sessionId": session, "configId": "mode"})),
        (7, json!({"sessionId": session, "configId": "model", "value": "plan"})),
        (8, json!({"sessionId": session, "value": "plan"})),
    ] {
        rig.engine(&engine_request(id, "session/set_config_option", params));
        assert!(matches!(rig.response_to(id), Some(Err(_))), "{id}: {:?}", rig.told);
    }
    rig.engine(&engine_request(9, "session/set_mode", json!({"sessionId": session, "modeId": "ask"})));
    assert!(matches!(rig.response_to(9), Some(Err(_))), "{:?}", rig.told);
    assert_eq!(rig.server.heard.len(), before, "nothing reached the server");
    assert!(!rig.bridge.tracker.plan);
}

#[test]
fn a_change_to_the_mode_that_the_session_is_in_asks_nothing() {
    let (mut rig, session) = open_rig(Server::new());
    choose(&mut rig, 4, &session, "agent");
    assert_eq!(mode_in(&rig.response_to(4).unwrap().unwrap()), Some("agent"));
    assert!(rig.server.queries().is_empty(), "{:?}", rig.server.methods());
    choose(&mut rig, 5, &session, "plan");
    choose(&mut rig, 6, &session, "plan");
    assert_eq!(mode_in(&rig.response_to(6).unwrap().unwrap()), Some("plan"));
    assert_eq!(rig.server.queries(), ["/plan"], "asked once");
}

#[test]
fn a_change_of_the_mode_that_dsh_refuses_leaves_the_mode_and_says_why() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Failure(-32000, "plan mode is not available in this session")));
    choose(&mut rig, 4, &session, "plan");
    let Some(Err(why)) = rig.response_to(4) else { panic!("the change failed: {:?}", rig.told) };
    assert!(why.contains("plan mode is not available in this session"), "{why}");
    assert!(!rig.bridge.tracker.plan, "the mode is as it was");
    // It is asked again the next time, for nothing stale is kept.
    choose(&mut rig, 5, &session, "plan");
    assert_eq!(mode_in(&rig.response_to(5).unwrap().unwrap()), Some("plan"));
    assert_eq!(rig.server.queries(), ["/plan", "/plan"]);
}

#[test]
fn a_notice_after_the_answer_that_says_the_change_failed_is_said_and_the_mode_is_put_back() {
    let (mut rig, session) = open_rig(Server::new());
    choose(&mut rig, 4, &session, "plan");
    rig.forget();
    let failed = server_notice("session.query.completed", json!({"sessionId": session, "error": "plan mode could not start"}));
    rig.server_says(&failed);
    let said = notes(&rig);
    assert!(said.iter().any(|(level, words)| level == "error" && words.contains("plan mode could not start")), "{said:?}");
    assert_eq!(rig.updates_of("current_mode_update"), [json!({"sessionUpdate": "current_mode_update", "currentModeId": "agent"})]);
    assert!(!rig.bridge.tracker.plan);
    // It is told once.
    rig.server_says(&failed);
    assert_eq!(rig.updates().len(), 2, "{:?}", rig.updates());
}

#[test]
fn a_command_that_the_server_answers_and_then_says_failed_ends_well_and_is_then_told_as_a_failure() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.engine(&prompt_request(3, &session, "/permission strict"));
    // Mended to the new fact: a `/permission` that ended with no words of its own names the update that is its effect (`stateFollows`), for dsh may say it after the answer (`late_state.rs`).
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn", "stateFollows": ["config_option_update"]}))), "the answer ended the command: {:?}", rig.told);
    // The notice of the end comes after the answer, with no session named: it is this Thread's, as a notice that names no other is.
    let late = server_notice("session.query.completed", json!({"error": "no such preset"}));
    rig.server_says(&late);
    let said = notes(&rig);
    assert!(said.iter().any(|(level, words)| level == "error" && words.contains("/permission") && words.contains("no such preset")), "{said:?}");
    // Said once: what the notice said is used up.
    rig.forget();
    rig.server_says(&late);
    assert!(rig.told.is_empty(), "{:?}", rig.told);
}

#[test]
fn a_notice_of_a_query_that_nobody_asked_for_changes_nothing() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session})));
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session, "error": "something"})));
    rig.server_says(&server_notice("session.query.completed", json!(null)));
    rig.server_says(&event(&session, "command/done", json!({"ok": false, "error": "something"})));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
}

#[test]
fn a_failure_that_comes_after_a_message_was_sent_is_not_put_to_the_command_before_it() {
    let (mut rig, session) = open_rig(Server::new());
    choose(&mut rig, 4, &session, "plan");
    rig.engine(&prompt_request(5, &session, "now look at the loaders"));
    rig.forget();
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session, "error": "plan mode could not start"})));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    assert!(rig.bridge.tracker.plan, "the mode stays as the answer said");
}

#[test]
fn the_program_leaving_plan_mode_by_itself_is_told_to_the_mode_control_once() {
    let (mut rig, session) = open_rig(Server::new());
    choose(&mut rig, 4, &session, "plan");
    rig.forget();
    // What the server says is the mode that the Thread shows: nothing is told.
    rig.server_says(&event(&session, "plan/mode", json!({"mode": "plan"})));
    assert!(rig.updates().is_empty(), "{:?}", rig.updates());
    // A plan that the person approved ends plan mode by the program's own doing.
    rig.server_says(&event(&session, "plan/mode", json!({"mode": "agent"})));
    assert_eq!(rig.updates_of("current_mode_update"), [json!({"sessionUpdate": "current_mode_update", "currentModeId": "agent"})]);
    assert!(!rig.bridge.tracker.plan);
    rig.server_says(&event(&session, "plan/mode", json!({"mode": "agent"})));
    assert_eq!(rig.updates().len(), 1, "said again, it is the same");
    // A flag in place of a word is read.
    rig.server_says(&event(&session, "plan/mode", json!({"enabled": true})));
    assert_eq!(rig.updates_of("current_mode_update").len(), 2);
    assert!(rig.bridge.tracker.plan);
    // What says neither mode says nothing.
    for data in [json!({}), json!(null), json!([1, 2]), json!("plan"), json!({"mode": "mystery"}), json!({"mode": 7})] {
        rig.server_says(&event(&session, "plan/mode", data));
    }
    assert_eq!(rig.updates().len(), 2, "{:?}", rig.updates());
}

#[test]
fn a_permission_preset_that_dsh_says_is_a_note_once_for_each_change() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "strict"})));
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "strict"})));
    assert_eq!(notes(&rig).len(), 1, "the same word again is no change: {:?}", notes(&rig));
    assert!(notes(&rig)[0].1.contains("strict"));
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "open"})));
    assert_eq!(notes(&rig).len(), 2);
    for data in [json!({"unknown": 1}), json!(null), json!({"preset": ""}), json!({"preset": 5})] {
        rig.server_says(&event(&session, "permission/preset", data));
    }
    assert_eq!(notes(&rig).len(), 2, "a payload that names no preset says nothing: {:?}", notes(&rig));
}

#[test]
fn a_goal_that_dsh_says_it_works_towards_is_told_as_the_agents_state_with_its_three_actions_and_a_cleared_one_is_taken_away() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&event(&session, "goal/change", json!({"goal": {"id": "g1", "objective": "make the build green", "status": "active"}})));
    assert_eq!(
        rig.updates_of("goal_updated"),
        [json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "make the build green", "status": "active", "actions": ["pause", "resume", "clear"]}})],
        "the goal is the line of the Thread, with the three actions that `/goal` has a form for: its buttons are drawn for them"
    );
    rig.server_says(&event(&session, "goal/change", json!({"tokens": 5})));
    assert_eq!(rig.updates_of("goal_updated").len(), 1, "a payload with no words of a goal says nothing");
    rig.server_says(&event(&session, "goal/change", json!({"goal": null})));
    assert_eq!(rig.updates_of("goal_updated").last(), Some(&json!({"sessionUpdate": "goal_updated", "goal": null})));
}

#[test]
fn a_stop_while_a_command_runs_answers_it_cancelled_and_asks_for_the_process_to_end() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/compact"));
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a command that runs is at the server: its process is ended, as a turn's is");
    assert_eq!(stopped.answers, [Message::Response { id: json!(3), result: Ok(json!({"stopReason": "cancelled"})) }]);
    assert!(!rig.server.methods().contains(&"session/cancel".to_string()), "the server has no cancel: {:?}", rig.server.methods());
    // The process that ended says nothing more that is heard.
    let id = rig.server.first_query_id().expect("the query was written");
    rig.server_says(&json!({"jsonrpc": "2.0", "id": id, "result": {}}).to_string());
    assert_eq!(rig.responses().iter().filter(|(id, _)| id.as_u64() == Some(3)).count(), 0, "{:?}", rig.told);
}

#[test]
fn a_stop_while_the_mode_changes_leaves_the_mode_as_it_was() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    choose(&mut rig, 4, &session, "plan");
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a change that waits is at the server");
    assert_eq!(stopped.answers.len(), 1, "{:?}", stopped.answers);
    let Message::Response { id, result: Ok(options) } = &stopped.answers[0] else { panic!("{:?}", stopped.answers) };
    assert_eq!(id, &json!(4));
    assert_eq!(mode_in(options), Some("agent"), "the options go back as they were: {options}");
    assert!(!rig.bridge.tracker.plan);
}

#[test]
fn a_process_begun_again_after_a_stop_in_plan_mode_asks_for_plan_mode_again_before_anything_else() {
    let (mut rig, session) = open_rig(Server::new());
    choose(&mut rig, 4, &session, "plan");
    assert!(rig.bridge.tracker.plan);
    rig.engine(&prompt_request(5, &session, "work"));
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a turn that runs is at the server");
    let resume: Value = serde_json::from_str(&stopped.resume).expect("the first line of the next bridge is JSON");
    assert_eq!(resume["params"]["plan"], json!(true), "the new bridge is told what the Thread shows");
    // The new process takes the session back and then asks for the mode, for nothing says that a session that was taken back is in the mode it was in.
    let mut fresh = Rig::new(Server::new());
    fresh.engine(&stopped.resume);
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume", "session/query"]);
    assert_eq!(fresh.server.queries(), ["/plan"]);
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "nothing is told while it holds: {:?}", fresh.told);
    assert!(fresh.bridge.tracker.plan);
    // Where the new process does not take it, the control is put right and the person is told.
    let mut refused = Rig::new(Server::new().answer("session/query", Reply::Failure(-32000, "plan mode is not available")));
    refused.engine(&stopped.resume);
    assert_eq!(refused.updates_of("current_mode_update"), [json!({"sessionUpdate": "current_mode_update", "currentModeId": "agent"})]);
    assert!(notes(&refused).iter().any(|(level, words)| level == "error" && words.contains("plan mode is not available")), "{:?}", notes(&refused));
    assert!(!refused.bridge.tracker.plan);
}

#[test]
fn a_stop_that_is_not_in_plan_mode_asks_for_no_mode_of_the_new_process() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a turn that runs is at the server");
    let resume: Value = serde_json::from_str(&stopped.resume).expect("JSON");
    assert_eq!(resume["params"]["plan"], json!(false));
    let mut fresh = Rig::new(Server::new());
    fresh.engine(&stopped.resume);
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"]);
}

#[test]
fn a_command_and_a_mode_change_typed_while_the_new_process_opens_wait_and_go_after_the_session_is_back() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a turn that runs is at the server");
    let mut fresh = Rig::new(Server::new().answer("initialize", Reply::Silence));
    fresh.engine(&stopped.resume);
    fresh.engine(&prompt_request(6, &session, "/compact"));
    choose(&mut fresh, 7, &session, "plan");
    assert_eq!(fresh.server.methods(), ["initialize"], "nothing goes before the server is up");
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "{:?}", fresh.told);
    fresh.server_says(&json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string());
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume", "session/query", "session/query"]);
    assert_eq!(fresh.server.queries(), ["/compact", "/plan"], "in the order that they were typed");
    assert_eq!(fresh.response_to(6), Some(Ok(end_turn())));
    assert_eq!(mode_in(&fresh.response_to(7).unwrap().unwrap()), Some("plan"));
}

#[test]
fn a_command_and_a_mode_change_that_waited_for_a_server_that_does_not_open_are_answered_with_the_failure() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.engine(&cancel_notice(&session));
    let stopped = stopped(&rig).expect("a turn that runs is at the server");
    let mut fresh = Rig::new(Server::new().answer("initialize", Reply::Silence));
    fresh.engine(&stopped.resume);
    fresh.engine(&prompt_request(6, &session, "/compact"));
    choose(&mut fresh, 7, &session, "plan");
    fresh.server_says(&json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32000, "message": "the key was refused"}}).to_string());
    assert!(matches!(fresh.response_to(6), Some(Err(_))), "{:?}", fresh.told);
    assert!(matches!(fresh.response_to(7), Some(Err(_))), "{:?}", fresh.told);
    assert!(fresh.server.queries().is_empty());
}

#[test]
fn a_stop_while_a_command_and_a_mode_change_wait_for_the_new_process_answers_both_and_ends_nothing() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.engine(&cancel_notice(&session));
    let first = stopped(&rig).expect("a turn that runs is at the server");
    let mut fresh = Rig::new(Server::new().answer("initialize", Reply::Silence));
    fresh.engine(&first.resume);
    fresh.engine(&prompt_request(6, &session, "/compact"));
    choose(&mut fresh, 7, &session, "plan");
    fresh.engine(&cancel_notice(&session));
    assert_eq!(fresh.response_to(6), Some(Ok(json!({"stopReason": "cancelled"}))), "{:?}", fresh.told);
    assert_eq!(mode_in(&fresh.response_to(7).expect("the change is answered").expect("and not refused")), Some("agent"), "the change did not happen: {:?}", fresh.told);
    assert!(stopped(&fresh).is_none(), "nothing was at the server, so no process is ended again");
    assert!(fresh.server.queries().is_empty());
}
