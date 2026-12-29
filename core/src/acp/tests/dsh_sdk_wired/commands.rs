//! The modes and commands of dsh over its SDK, the whole way that a Thread goes (`DshWired`): the Mode control that the engine builds from what the bridge announces and what it asks when the person chooses, the
//! commands that the `/` menu lists and what typing one comes to, the goal's line, the turns that dsh begins by itself, and a Stop in plan mode. The server is the stand-in's, and what it says of its commands is ASSUMED
//! where `dsh_sdk/commands.rs` says so: a real capture that corrects a name changes that file, and these tests follow it.

use super::*;

/// A Thread of dsh over its SDK that has had one turn and is at rest.
fn at_rest(server: Server) -> (DshWired, String) {
    let mut wired = DshWired::start(server);
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&turn_end(&session, "completed"));
    wired.heard();
    (wired, session)
}

/// The mode that the Mode control shows in what the Thread was told last, none where it was told no settings.
fn mode_told(told: &[chat::Event]) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Settings { items } => items.iter().find(|item| item.id == "mode").map(|item| item.current.clone()),
        _ => None,
    })
}

fn choose(wired: &mut DshWired, mode: &str) {
    wired.says(chat::Input::Set { id: "mode".into(), value: mode.into() });
}

fn how_it_ended(told: &[chat::Event]) -> Vec<chat::How> {
    dones(told).iter().map(|(how, _)| *how).collect()
}

#[test]
fn a_thread_of_dsh_over_its_sdk_has_a_mode_control_with_two_modes_and_the_commands_that_it_takes() {
    let mut wired = DshWired::start(Server::new());
    let told = wired.heard();
    let settings = settings_told(&told);
    let mode = settings.iter().find(|setting| setting.id == "mode").expect("the Mode control");
    assert_eq!(mode.current, "agent");
    assert_eq!(mode.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["agent", "plan"], "no ask mode: dsh has none, and a control that does nothing is not drawn");
    let permission = settings.iter().find(|setting| setting.id == "permission").expect("the Permissions control, which is dsh's own `/permission`");
    assert_eq!(permission.choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["workspace-write", "danger-full-access"]);
    assert_eq!(permission.current, "", "dsh has not said which preset it is in, so none is marked");
    assert!(settings.iter().all(|setting| setting.id == "mode" || setting.id == "permission"), "nothing else is offered: {settings:?}");
    let commands = commands_told(&told).expect("the `/` menu has its commands");
    assert_eq!(commands.iter().map(|command| command.name.as_str()).collect::<Vec<_>>(), ["compact", "goal", "permission"]);
    assert!(commands.iter().all(|command| command.hint.is_some()), "each takes words after its name, so the agent's own row is the one in the menu: {commands:?}");
}

#[test]
fn choosing_plan_in_the_mode_control_asks_dsh_for_its_own_plan_mode_and_agent_takes_it_off() {
    let (mut wired, _) = at_rest(Server::new());
    choose(&mut wired, "plan");
    assert_eq!(wired.server.queries(), ["/plan"]);
    assert_eq!(mode_told(&wired.heard()).as_deref(), Some("plan"));
    choose(&mut wired, "agent");
    assert_eq!(wired.server.queries(), ["/plan", "/plan off"]);
    assert_eq!(mode_told(&wired.heard()).as_deref(), Some("agent"));
    assert_eq!(wired.prompts_at_server(), ["go"], "no command went to the model as words");
}

#[test]
fn a_change_of_the_mode_that_dsh_refuses_puts_the_control_back_and_says_why() {
    let (mut wired, _) = at_rest(Server::new().answer("session/query", Reply::Failure(-32000, "plan mode is not available here")));
    choose(&mut wired, "plan");
    let told = wired.heard();
    assert_eq!(mode_told(&told).as_deref(), Some("agent"), "the control goes back to what it was: {told:?}");
    assert!(said_notes(&told).iter().any(|note| note.contains("plan mode is not available here")), "{told:?}");
}

#[test]
fn compact_is_a_command_of_the_thread_that_runs_in_it_and_ends_as_a_turn_that_ended_well() {
    let (mut wired, session) = at_rest(Server::new().answer("session/query", Reply::Silence));
    wired.say("/compact");
    assert_eq!(wired.server.queries(), ["/compact"]);
    assert_eq!(wired.prompts_at_server(), ["go"], "what was typed went to the server as a command, and not to the model as words");
    // dsh compacts, and says so as it does.
    wired.server_says(&sdk_event(&session, "compaction/start", json!({"reason": "manual"})));
    wired.server_says(&sdk_event(&session, "compaction/end", json!({"tokensBefore": 90000, "tokensAfter": 12000})));
    let told = wired.heard();
    assert!(dones(&told).is_empty(), "the command is not over until the server says so: {told:?}");
    wired.server_says(&server_notice("session.query.completed", json!({"sessionId": session})));
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "{told:?}");
}

#[test]
fn a_compact_that_dsh_does_not_take_fails_in_the_thread_with_its_name_and_the_reason() {
    let (mut wired, _) = at_rest(Server::new().answer("session/query", Reply::Failure(-32601, "method not found")));
    wired.say("/compact");
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Failed], "{told:?}");
    let words: Vec<String> = dones(&told).into_iter().map(|(_, words)| words).collect();
    assert!(words.iter().any(|words| words.contains("/compact") && words.contains("method not found")), "{words:?}");
}

#[test]
fn a_goal_that_dsh_works_towards_is_the_line_of_the_thread_with_its_three_buttons_and_its_end_takes_it_away() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say("/goal make the build green");
    assert_eq!(wired.server.queries(), ["/goal make the build green"]);
    wired.server_says(&sdk_event(&session, "goal/change", json!({"goal": {"id": "g1", "objective": "make the build green", "status": "active"}})));
    let told = wired.heard();
    let goal = told.iter().rev().find_map(|event| match event {
        chat::Event::Goal { goal } => Some(goal.clone()),
        _ => None,
    });
    let goal = goal.expect("the goal's line is told").expect("a goal, not its end");
    assert_eq!(goal.objective, "make the build green");
    assert!(goal.is_session_state() && !goal.goes_on(), "dsh's goal is the agent's state, with no turn of its own: {goal:?}");
    assert!(["pause", "resume", "clear"].iter().all(|action| goal.takes(action)), "a button is offered for each form of /goal that dsh has: {goal:?}");
    wired.server_says(&sdk_event(&session, "goal/change", json!({"goal": null})));
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Goal { goal: None })), "{told:?}");
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(wired: &mut DshWired, by: std::time::Duration) {
    wired.talk.later(by);
    wired.talk.ev(Ev::Tick);
    wired.run();
}

#[test]
fn a_turn_that_dsh_begins_by_itself_is_followed_as_a_turn_of_the_thread_through_a_long_call_and_ends_with_its_end() {
    let (mut wired, session) = at_rest(Server::new());
    wired.server_says(&sdk_event(&session, "request/context", json!({"contextWindow": 128000})));
    // The next round of a goal: no message of the person's is open, and the server says its words and what they used.
    wired.server_says(&sdk_event(&session, "assistant/message", json!({"message": {"id": "a2", "content": [{"type": "text", "text": "the second round of the goal"}]}, "usage": {"totalTokens": 3000}})));
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Started)), "the Thread says that it works: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("second round"))), "{told:?}");
    // A call that runs for a minute is work: the use that came with the step does not end the turn under it.
    wired.server_says(&calls(&session, "c2", "bash", json!({"command": "cargo test"})));
    pass(&mut wired, std::time::Duration::from_secs(60));
    let told = wired.heard();
    assert!(dones(&told).is_empty(), "the turn goes on while its call runs: {told:?}");
    wired.server_says(&sdk_event(&session, "tool/result", json!({"message": {"toolCallId": "c2", "isError": false, "content": [{"type": "text", "text": "12 passed"}]}})));
    // The server says that the turn is over, and the Thread's turn is over a moment after, not after the long quiet that it would otherwise wait for.
    wired.server_says(&turn_end(&session, "completed"));
    assert!(dones(&wired.heard()).is_empty(), "not at once: the agent may still say more in that moment");
    pass(&mut wired, std::time::Duration::from_secs(2));
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "{told:?}");
}

#[test]
fn a_stop_in_plan_mode_leaves_the_control_at_plan_and_asks_the_new_process_for_it() {
    let (mut wired, session) = at_rest(Server::new());
    choose(&mut wired, "plan");
    wired.say("work out the plan");
    wired.server_says(&user_message(&session, "m2", "work out the plan"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert!(how_it_ended(&told).contains(&chat::How::Stopped), "{told:?}");
    assert_eq!(wired.ended.len(), 1);
    assert_eq!(wired.server.methods(), ["initialize", "session/resume", "session/query"], "the new process takes the session back and is asked for plan mode before anything else");
    assert_eq!(wired.server.queries(), ["/plan"]);
    assert!(mode_told(&told).is_none_or(|mode| mode == "plan"), "the control was not moved: {told:?}");
}

#[test]
fn a_stop_in_plan_mode_where_the_new_process_does_not_take_plan_puts_the_control_at_agent_and_says_why() {
    let (wired, session) = at_rest(Server::new());
    let mut wired = wired.then(Server::new().answer("session/query", Reply::Failure(-32000, "plan mode is not available")));
    choose(&mut wired, "plan");
    wired.say("work out the plan");
    wired.server_says(&user_message(&session, "m2", "work out the plan"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert_eq!(mode_told(&told).as_deref(), Some("agent"), "{told:?}");
    assert!(said_notes(&told).iter().any(|note| note.contains("plan mode is not available")), "{told:?}");
}
