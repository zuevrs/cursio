//! The permission presets and the buttons of the goal's line of dsh over its SDK, the whole way that a Thread goes (`DshWired`): the Permissions control that the engine builds from what the bridge announces and what it
//! asks when the person picks a preset, and the buttons of the goal's line and what a press on each asks of dsh. The server is the stand-in's, and what it says of its commands is read as `dsh_sdk/commands.rs` says: a
//! real capture that corrects a name changes that file, and these tests follow it.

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

/// The preset that the Permissions control shows in what the Thread was told last, none where it was told no settings.
fn preset_told(told: &[chat::Event]) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Settings { items } => items.iter().find(|item| item.id == "permission").map(|item| item.current.clone()),
        _ => None,
    })
}

/// The person picks `preset` in the Permissions control.
fn pick(wired: &mut DshWired, preset: &str) {
    wired.says(chat::Input::Set { id: "permission".into(), value: preset.into() });
}

/// The person presses the button of the goal's line that does `op` (`pause`, `resume` or `clear`).
fn press(wired: &mut DshWired, op: &str) {
    wired.says(chat::Input::Goal { op: op.into(), objective: None });
}

/// The goal's line that the Thread was told last: none where it was told nothing of it, `Some(None)` where it was told that the goal is gone.
fn goal_told(told: &[chat::Event]) -> Option<Option<chat::Goal>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Goal { goal } => Some(goal.clone()),
        _ => None,
    })
}

/// dsh says that the goal changed, in the shape of its pages.
fn goal_changes(wired: &mut DshWired, session: &str, operation: &str, phase: &str) {
    wired.server_says(&sdk_event(session, "goal/change", json!({"operation": operation, "goal": {"objective": "make the build green", "phase": phase}})));
}

#[test]
fn the_permissions_control_of_a_thread_of_dsh_shows_the_preset_that_dsh_says_and_a_pick_asks_dsh_for_its_own_command() {
    let (mut wired, session) = at_rest(Server::new());
    wired.server_says(&sdk_event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    assert_eq!(preset_told(&wired.heard()).as_deref(), Some("workspace-write"));
    pick(&mut wired, "danger-full-access");
    assert_eq!(wired.server.queries(), ["/permission danger-full-access"]);
    assert_eq!(preset_told(&wired.heard()).as_deref(), Some("danger-full-access"), "the control shows the pick once dsh has taken it");
    assert_eq!(wired.prompts_at_server(), ["go"], "no command went to the model as words");
    // dsh says by itself that it is in another preset: the control follows it.
    wired.server_says(&sdk_event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    assert_eq!(preset_told(&wired.heard()).as_deref(), Some("workspace-write"));
    assert_eq!(wired.server.queries().len(), 1, "what dsh says by itself is asked of nobody");
}

#[test]
fn a_preset_that_dsh_refuses_puts_the_control_back_and_says_why() {
    let (mut wired, session) = at_rest(Server::new().answer("session/query", Reply::Failure(-32000, "that preset is not allowed here")));
    wired.server_says(&sdk_event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    wired.heard();
    pick(&mut wired, "danger-full-access");
    let told = wired.heard();
    assert_eq!(preset_told(&told).as_deref(), Some("workspace-write"), "the control goes back to what it was: {told:?}");
    assert!(said_notes(&told).iter().any(|note| note.contains("that preset is not allowed here")), "{told:?}");
}

#[test]
fn a_bare_permission_command_in_a_thread_of_dsh_is_answered_with_its_presets_and_reaches_no_server() {
    let (mut wired, session) = at_rest(Server::new());
    wired.server_says(&sdk_event(&session, "permission/preset", json!({"preset": "workspace-write"})));
    wired.heard();
    wired.say("/permission");
    let told = wired.heard();
    assert!(said_notes(&told).iter().any(|note| note.contains("workspace-write") && note.contains("danger-full-access")), "{told:?}");
    assert_eq!(dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Fine], "the command is over as a turn that ended well is: {told:?}");
    assert!(wired.server.queries().is_empty(), "{:?}", wired.server.methods());
    assert_eq!(wired.prompts_at_server(), ["go"], "no word of it went to the model");
}

#[test]
fn the_buttons_of_the_goal_line_of_dsh_ask_dsh_for_its_own_goal_command_and_the_line_follows_what_dsh_says() {
    let (mut wired, session) = at_rest(Server::new());
    goal_changes(&mut wired, &session, "create", "active");
    let goal = goal_told(&wired.heard()).expect("the goal's line is told").expect("a goal, not its end");
    assert!(goal.is_session_state() && !goal.is_paused(), "{goal:?}");
    assert!(["pause", "resume", "clear"].iter().all(|action| goal.takes(action)), "{goal:?}");
    // A press asks dsh; the line is drawn when dsh says that it changed the goal, and not before.
    press(&mut wired, "pause");
    assert_eq!(wired.server.queries(), ["/goal pause"]);
    assert!(goal_told(&wired.heard()).is_none(), "the press itself changes nothing of the line");
    goal_changes(&mut wired, &session, "pause", "paused");
    assert!(goal_told(&wired.heard()).expect("the line is told").expect("a goal").is_paused());
    press(&mut wired, "resume");
    goal_changes(&mut wired, &session, "resume", "active");
    assert!(!goal_told(&wired.heard()).expect("the line is told").expect("a goal").is_paused());
    press(&mut wired, "clear");
    goal_changes(&mut wired, &session, "clear", "active");
    assert!(matches!(goal_told(&wired.heard()), Some(None)), "the goal is gone");
    assert_eq!(wired.server.queries(), ["/goal pause", "/goal resume", "/goal clear"]);
    assert_eq!(wired.prompts_at_server(), ["go"], "no press went to the model as words");
}

#[test]
fn a_press_on_the_goal_line_that_dsh_refuses_is_said_in_a_red_note_with_dsh_s_own_words() {
    let (mut wired, session) = at_rest(Server::new().answer("session/query", Reply::Failure(-32000, "there is no goal to pause")));
    goal_changes(&mut wired, &session, "create", "active");
    wired.heard();
    press(&mut wired, "pause");
    let told = wired.heard();
    assert!(notes(&told).iter().any(|(text, bad)| *bad && text.contains("did not pause the goal: there is no goal to pause")), "{told:?}");
}

#[test]
fn a_goal_that_is_set_by_typing_goes_as_dsh_s_own_command_and_one_that_is_blocked_or_complete_can_still_be_cleared() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say("/goal make the build green");
    assert_eq!(wired.server.queries(), ["/goal make the build green"], "a goal is set by typing, as a command of the agent's own");
    for (operation, phase, status) in [("create", "active", "active"), ("block", "blocked", "blocked"), ("complete", "complete", "completed")] {
        goal_changes(&mut wired, &session, operation, phase);
        let goal = goal_told(&wired.heard()).expect("the line is told").expect("a goal");
        assert_eq!(goal.status, status);
        assert!(goal.takes("clear"), "{phase}: a goal can be cleared whatever state it is in: {goal:?}");
        assert!(!goal.goes_on(), "{phase}: dsh's goal is the agent's state, with no turn of its own: {goal:?}");
    }
}
