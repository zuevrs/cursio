//! The permission presets and the buttons of the goal's line of dsh over its SDK, at the bridge: the option that the Thread's Permissions control is drawn from, what a pick of a preset comes to, what a bare `/permission`
//! is answered with, what a press on a button of the goal's line comes to, and what a Stop does to a pick or a press that waits. The shapes that the server says are those that `commands.rs` reads (its documented names
//! first); no real dsh was asked, so a real capture that corrects one changes `commands.rs` and the lines here that say it, and nothing else.

use super::*;

/// The Permissions option chooses `value`, as the engine asks it of an agent that has the option.
fn pick(rig: &mut Rig, id: u64, session: &str, value: &str) {
    rig.engine(&engine_request(id, "session/set_config_option", json!({"sessionId": session, "configId": "permission", "value": value})));
}

/// A press on a button of the goal's line, as the engine asks it of an agent that said in `initialize` that its goal is acted on by `_session/goal`.
fn press(rig: &mut Rig, id: u64, session: &str, action: &str) {
    rig.engine(&engine_request(id, "_session/goal", json!({"sessionId": session, "action": action})));
}

/// The value that the option `id` holds in the options that the engine was told, or in an answer that holds them.
fn value_in<'a>(options: &'a Value, id: &str) -> Option<&'a str> {
    options["configOptions"].as_array()?.iter().find(|option| option["id"] == json!(id))?["currentValue"].as_str()
}

/// The notes that the engine was told, as `(level, words)`.
fn notes(rig: &Rig) -> Vec<(String, String)> {
    rig.updates_of("notice").iter().map(|note| (note["level"].as_str().unwrap_or_default().to_string(), note["message"].as_str().unwrap_or_default().to_string())).collect()
}

/// The answer of a prompt that a command ended well.
fn end_turn() -> Value {
    json!({"stopReason": "end_turn"})
}

/// A change of the goal that dsh says, in the shape of its pages: the operation, and the goal whole after it.
fn goal_change(rig: &mut Rig, session: &str, operation: &str, phase: &str) {
    rig.server_says(&event(session, "goal/change", json!({"operation": operation, "goal": {"objective": "make the build green", "phase": phase}})));
}

#[test]
fn an_open_session_offers_the_permission_presets_as_an_option_beside_the_mode_and_marks_none_until_dsh_says_one() {
    let (rig, _) = open_rig(Server::new());
    let told = &rig.updates_of("config_option_update")[0];
    let option = &told["configOptions"][1];
    assert_eq!((option["id"].as_str(), option["category"].as_str(), option["type"].as_str()), (Some("permission"), Some("permission"), Some("select")), "{told}");
    let values: Vec<&str> = option["options"].as_array().expect("the presets").iter().filter_map(|row| row["value"].as_str()).collect();
    assert_eq!(values, ["workspace-write", "danger-full-access"], "the two that the card lists: the wire has no list of presets of its own");
    assert!(option["options"].as_array().unwrap().iter().all(|row| row["name"].is_string() && row["description"].is_string()), "each row has its own words: {option}");
    assert!(option.get("currentValue").is_none(), "the wire says no preset before its first event, so none is marked and none is made up: {option}");
}

#[test]
fn the_preset_that_dsh_says_it_is_in_is_marked_in_the_option_and_one_that_the_card_does_not_list_is_a_row_named_as_dsh_names_it() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    let options = rig.updates_of("config_option_update");
    assert_eq!(options.len(), 1, "the options come with the note: {:?}", rig.updates());
    assert_eq!(value_in(&options[0], "permission"), Some("workspace-write"));
    assert_eq!(value_in(&options[0], "mode"), Some("agent"), "the mode is told with it, as it is");
    assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("workspace-write"));
    assert_eq!(notes(&rig).len(), 1, "and a note that says the preset: {:?}", notes(&rig));
    // The same word again is no change: nothing is told.
    rig.forget();
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    assert!(rig.updates().is_empty(), "{:?}", rig.updates());
    // A preset of the deployment's own is a row, named as dsh names it, after the two of the card.
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "read-only-ask"})));
    let options = rig.updates_of("config_option_update");
    assert_eq!(options.len(), 1, "{:?}", rig.updates());
    let values: Vec<&str> = options[0]["configOptions"][1]["options"].as_array().expect("the presets").iter().filter_map(|row| row["value"].as_str()).collect();
    assert_eq!(values, ["workspace-write", "danger-full-access", "read-only-ask"]);
    assert_eq!(value_in(&options[0], "permission"), Some("read-only-ask"));
}

#[test]
fn choosing_a_preset_in_the_option_runs_dsh_s_own_permission_command_and_the_answer_holds_the_options() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    pick(&mut rig, 4, &session, "danger-full-access");
    assert_eq!(rig.server.queries(), ["/permission danger-full-access"]);
    assert_eq!(rig.server.methods(), ["initialize", "session/query"], "no message reached the model");
    let answer = rig.response_to(4).expect("answered").expect("the preset was taken");
    assert_eq!(value_in(&answer, "permission"), Some("danger-full-access"), "the answer holds the options as they are now: {answer}");
    assert_eq!(value_in(&answer, "mode"), Some("agent"), "{answer}");
    assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("danger-full-access"));
    assert!(notes(&rig).is_empty(), "the control says it, and nothing is said a second time: {:?}", notes(&rig));
    // The preset that the session is in asks nothing.
    pick(&mut rig, 5, &session, "danger-full-access");
    assert_eq!(rig.server.queries().len(), 1, "asked once");
    assert_eq!(value_in(&rig.response_to(5).unwrap().unwrap(), "permission"), Some("danger-full-access"));
    // Another is asked.
    pick(&mut rig, 6, &session, "workspace-write");
    assert_eq!(rig.server.queries(), ["/permission danger-full-access", "/permission workspace-write"]);
    assert_eq!(value_in(&rig.response_to(6).unwrap().unwrap(), "permission"), Some("workspace-write"));
}

#[test]
fn a_preset_that_dsh_refuses_leaves_the_option_as_it_was_and_says_why_in_its_own_words() {
    for (reply, said) in [
        (Reply::Failure(-32000, "that preset is not allowed here"), "that preset is not allowed here"),
        (Reply::Result(json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "error", "text": "unknown preset: danger-full-access\nthe presets are a and b"}}})), "unknown preset: danger-full-access"),
    ] {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", reply));
        rig.server_says(&event(&session, "permission/preset", json!({"preset": "workspace-write"})));
        pick(&mut rig, 4, &session, "danger-full-access");
        let Some(Err(why)) = rig.response_to(4) else { panic!("the change failed: {:?}", rig.told) };
        assert!(why.contains("/permission") && why.contains(said), "{why}");
        assert!(!why.contains("the presets are a and b"), "the first line of the reason is what is said: {why}");
        assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("workspace-write"), "the preset is as it was");
    }
}

#[test]
fn a_notice_after_the_answer_that_says_the_preset_was_not_taken_is_said_and_the_option_is_put_back() {
    let (mut rig, session) = open_rig(Server::new());
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    pick(&mut rig, 4, &session, "danger-full-access");
    assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("danger-full-access"), "the answer said it was taken");
    rig.forget();
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session, "error": "no such preset"})));
    let said = notes(&rig);
    assert!(said.iter().any(|(level, words)| level == "error" && words.contains("/permission") && words.contains("no such preset")), "{said:?}");
    let options = rig.updates_of("config_option_update");
    assert_eq!(options.len(), 1, "{:?}", rig.updates());
    assert_eq!(value_in(&options[0], "permission"), Some("workspace-write"), "the option is as it was: {:?}", options[0]);
    assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("workspace-write"));
    // It is told once.
    rig.forget();
    rig.server_says(&server_notice("session.query.completed", json!({"sessionId": session, "error": "no such preset"})));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
}

#[test]
fn a_value_that_is_no_word_of_a_preset_is_refused_and_reaches_no_server_and_a_word_that_stands_in_a_line_is_asked() {
    let (mut rig, session) = open_rig(Server::new());
    let before = rig.server.heard.len();
    let too_long = "z".repeat(81);
    for (id, value) in [(4, ""), (5, "two words"), (6, "full-access\n/goal ship it"), (7, "a/b"), (8, "x;y"), (9, too_long.as_str())] {
        pick(&mut rig, id, &session, value);
        assert!(matches!(rig.response_to(id), Some(Err(_))), "{value:?}: {:?}", rig.told);
    }
    rig.engine(&engine_request(10, "session/set_config_option", json!({"sessionId": session, "configId": "permission"})));
    assert!(matches!(rig.response_to(10), Some(Err(_))), "{:?}", rig.told);
    assert_eq!(rig.server.heard.len(), before, "nothing reached the server");
    assert_eq!(rig.bridge.tracker.preset, None);
    // A word of a deployment's own preset that stands in a line goes as it is.
    pick(&mut rig, 11, &session, "read-only.v2_x");
    assert_eq!(rig.server.queries(), ["/permission read-only.v2_x"]);
}

#[test]
fn a_permission_command_with_no_preset_is_answered_in_the_thread_with_the_presets_and_sent_to_nobody() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    for (id, line) in [(3, "/permission"), (4, "/permission  \n")] {
        rig.engine(&prompt_request(id, &session, line));
        assert_eq!(rig.response_to(id), Some(Ok(end_turn())), "{line:?}: {:?}", rig.told);
    }
    assert_eq!(rig.server.methods(), ["initialize"], "no query and no prompt reached the server: the server would read the bare word as words for the model");
    let said = notes(&rig);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().all(|(level, words)| level == "info" && words.contains("workspace-write") && words.contains("danger-full-access")), "{said:?}");
    assert!(rig.bridge.prompts.is_empty(), "a command is no turn");
    // Where dsh has said which preset it is in, the words say it.
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "danger-full-access"})));
    rig.forget();
    rig.engine(&prompt_request(5, &session, "/permission"));
    let said = notes(&rig);
    assert!(said.len() == 1 && said[0].1.contains("danger-full-access") && said[0].1.contains("workspace-write"), "{said:?}");
    // With a preset the line is the command it always was.
    rig.engine(&prompt_request(6, &session, "/permission strict"));
    assert_eq!(rig.server.queries(), ["/permission strict"]);
}

#[test]
fn a_stop_while_a_preset_is_picked_leaves_the_option_as_it_was_and_the_next_process_is_told_the_preset() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.server_says(&event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    pick(&mut rig, 4, &session, "danger-full-access");
    assert!(rig.response_to(4).is_none(), "the pick waits for dsh: {:?}", rig.told);
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let stopped = rig.told.iter().find_map(stopped_of).expect("a pick that waits is at the server: its process is ended, as a turn's is");
    assert_eq!(stopped.answers.len(), 1, "{:?}", stopped.answers);
    let Message::Response { id, result: Ok(options) } = &stopped.answers[0] else { panic!("{:?}", stopped.answers) };
    assert_eq!(id, &json!(4));
    assert_eq!(value_in(options, "permission"), Some("workspace-write"), "the options go back as they were: {options}");
    assert_eq!(rig.bridge.tracker.preset.as_deref(), Some("workspace-write"));
    // The first line of the next bridge says which preset the Thread shows; nothing is asked of the new process by itself.
    let resume: Value = serde_json::from_str(&stopped.resume).expect("the first line of the next bridge is JSON");
    assert_eq!(resume["params"]["preset"], json!("workspace-write"));
    let mut fresh = Rig::new(Server::new());
    fresh.engine(&stopped.resume);
    assert_eq!(fresh.bridge.tracker.preset.as_deref(), Some("workspace-write"));
    assert_eq!(fresh.server.methods(), ["initialize", "session/resume"], "a preset is asked only where the person picks one");
    // The two notices of a second start (`RESTARTING`, `OPEN`) are not of the conversation, which is what is told nothing here (`told_but_restart`).
    assert!(fresh.told_but_restart().is_empty(), "{:?}", fresh.told);
}

#[test]
fn the_answer_to_initialize_says_that_the_goal_is_acted_on_by_the_three_actions_that_dsh_has_forms_of() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    let answer = rig.response_to(1).expect("the engine is answered").expect("initialize is not refused");
    assert_eq!(answer.pointer("/_meta/jetbrains/air/goal/controlMethod"), Some(&json!("_session/goal")));
    assert_eq!(answer.pointer("/_meta/jetbrains/air/goal/actions"), Some(&json!(["pause", "resume", "clear"])));
    // The engine reads it as it reads the same words of any agent that keeps its goal as the state of its session.
    let said = crate::acp::air::Said::of(&answer);
    assert!(["pause", "resume", "clear"].iter().all(|action| said.takes_goal(action)), "{said:?}");
    assert!(!said.takes_goal("set"), "a goal is set by typing `/goal` and its words, which is a command of its own: {said:?}");
}

#[test]
fn a_press_on_a_button_of_the_goal_line_runs_dsh_s_own_goal_command_and_is_answered_when_dsh_says_it_is_done() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    for (id, action, line) in [(4, "pause", "/goal pause"), (5, "resume", "/goal resume"), (6, "clear", "/goal clear")] {
        press(&mut rig, id, &session, action);
        let asked = rig.server.queries();
        assert_eq!(asked.last().map(String::as_str), Some(line), "{action}");
        assert_eq!(rig.response_to(id), Some(Ok(json!({}))), "{action}: {:?}", rig.told);
    }
    assert_eq!(rig.server.methods(), ["initialize", "session/query", "session/query", "session/query"], "no message reached the model");
    assert!(notes(&rig).is_empty(), "the line is the news of it, and nothing is said twice: {:?}", notes(&rig));
    assert!(rig.bridge.prompts.is_empty(), "a press is no turn");
}

#[test]
fn a_press_that_names_no_action_of_dsh_s_goal_is_refused_and_one_that_dsh_refuses_is_failed_in_its_own_words() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Failure(-32000, "there is no goal to pause")));
    let before = rig.server.heard.len();
    for (id, action) in [(4, "set"), (5, "bogus"), (6, "")] {
        press(&mut rig, id, &session, action);
        assert!(matches!(rig.response_to(id), Some(Err(_))), "{action:?}: {:?}", rig.told);
    }
    rig.engine(&engine_request(7, "_session/goal", json!({"sessionId": session})));
    assert!(matches!(rig.response_to(7), Some(Err(_))), "{:?}", rig.told);
    assert_eq!(rig.server.heard.len(), before, "nothing reached the server");
    press(&mut rig, 8, &session, "pause");
    let Some(Err(why)) = rig.response_to(8) else { panic!("dsh refused: {:?}", rig.told) };
    assert_eq!(why, "there is no goal to pause", "the engine's own sentence names the agent and the action, so the reason alone is what it is given");
}

#[test]
fn a_stop_while_a_press_on_the_goal_line_waits_answers_it_with_nothing_done_and_asks_for_the_process_to_end() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    press(&mut rig, 4, &session, "pause");
    assert!(rig.response_to(4).is_none(), "{:?}", rig.told);
    rig.forget();
    rig.engine(&cancel_notice(&session));
    let stopped = rig.told.iter().find_map(stopped_of).expect("a press that waits is at the server");
    assert_eq!(stopped.answers, [Message::Response { id: json!(4), result: Ok(json!({})) }]);
}

#[test]
fn the_goal_events_in_the_shape_of_the_pages_draw_the_line_from_the_phase_and_the_operation_clear_takes_it_away() {
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    let told = |rig: &Rig| rig.updates_of("goal_updated").iter().map(|update| update["goal"]["status"].as_str().map(str::to_string)).collect::<Vec<_>>();
    goal_change(&mut rig, &session, "create", "active");
    goal_change(&mut rig, &session, "pause", "paused");
    goal_change(&mut rig, &session, "resume", "active");
    goal_change(&mut rig, &session, "block", "blocked");
    goal_change(&mut rig, &session, "complete", "complete");
    assert_eq!(told(&rig), [Some("active".to_string()), Some("paused".to_string()), Some("active".to_string()), Some("blocked".to_string()), Some("completed".to_string())]);
    assert!(rig.updates_of("goal_updated").iter().all(|update| update["goal"]["actions"] == json!(["pause", "resume", "clear"]) && update["goal"]["objective"] == json!("make the build green")), "{:?}", rig.updates());
    goal_change(&mut rig, &session, "clear", "complete");
    assert_eq!(rig.updates_of("goal_updated").last(), Some(&json!({"sessionUpdate": "goal_updated", "goal": null})));
}
