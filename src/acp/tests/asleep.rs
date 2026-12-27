//! A Thread that lets its agent go while it is quiet and brings it back at the next message (`g_asleep`): what the engine does when the
//! window asks it to sleep, while the agent is not there, and at the wake. The agent here is a stand-in that has `session/load`; it is
//! given the command of an agent whose card says that it comes back (`vendors::wake`), for a command nobody knows is never let go of.

use super::*;
use crate::testkit::small::log_of;

/// A Claude Code Thread: its card says that it comes back from its session.
pub(super) fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

pub(super) fn comes_back() -> Value {
    json!({"loadSession": true})
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.update(said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// What the agent says of itself, the same at every start of its program.
fn who_it_is(id: u64, capabilities: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": capabilities,
        "authMethods": [],
    }})
}

/// A Thread with one turn behind it that waits for the next: nothing at work, nothing queued.
pub(super) fn waiting_thread(options: Options, capabilities: Value) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, capabilities);
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk
}

fn fell_asleep(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Asleep { on: true }))
}

fn said_rows(log: &chat::ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let chat::Item::Said(text) = item { Some(text.clone()) } else { None }).collect()
}

fn user_rows(log: &chat::ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let chat::Item::User { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

/// Answers the request that begins the start of the agent (who it is) and returns the request for the session that follows it.
fn loads_session(talk: &mut Talk) -> Value {
    talk.hears(who_it_is(last_id(talk), comes_back()));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{load}");
    load
}

#[test]
fn an_agent_that_says_it_goes_back_to_a_session_is_told_to_the_window_as_one_that_can_be_let_go_of() {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Wakeable { can: true })), "{:?}", talk.chat);
}

#[test]
fn an_agent_that_does_not_say_so_or_whose_card_does_not_or_that_nobody_knows_is_told_as_one_that_stays_and_is_never_let_go_of() {
    let kinds = [
        ("claude says nothing of going back", claude(), json!({})),
        ("pi's card does not say that it comes back", Options { command: vec!["/opt/fake/pi".into()], ..chatty() }, comes_back()),
        ("a program nobody knows", Options { command: vec!["/opt/fake/nobody-knows".into()], ..chatty() }, comes_back()),
    ];
    for (why, options, capabilities) in kinds {
        let mut talk = waiting_thread(options, capabilities);
        assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Wakeable { can: false })), "{why}: {:?}", talk.chat);
        talk.heard();
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 0, "{why}");
        assert!(!fell_asleep(&talk.heard()), "{why}");
    }
}

#[test]
fn a_thread_that_waits_lets_its_agent_go_when_asked_and_keeps_its_rows_and_its_session() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the program is let go of once");
    let told = talk.heard();
    assert!(fell_asleep(&told), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Reset | chat::Event::Over)), "the Thread is not begun again: {told:?}");
    // A second request, or one that came late, changes nothing.
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1);
}

#[test]
fn a_thread_with_a_turn_at_work_or_a_command_that_still_runs_is_not_let_go_of() {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "start the server");
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 0, "a turn is at work");
    talk.update(call("c1", "Run the server", "execute", "in_progress"));
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 0, "the turn ended and a command of it still runs: its end would cut it short");
    assert!(!fell_asleep(&talk.heard()));
}

#[test]
fn a_message_to_a_thread_that_sleeps_wakes_it_loads_its_session_without_showing_it_twice_and_goes_once_it_is_up() {
    let mut talk = waiting_thread(claude(), comes_back());
    let mut all = talk.heard();
    talk.says(chat::Input::Sleep);
    all.extend(talk.heard());
    assert_eq!(talk.sleeps, 1);
    let asked = talk.sent.len();
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"], "the program is begun again, for the session it had");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "again")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: false, session: Some(session), .. } if session == "s1")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Reset)), "{told:?}");
    all.extend(told);
    assert_eq!(talk.sent[asked]["method"], "initialize");
    assert_eq!(talk.sent.len(), asked + 1, "nothing else is asked before the agent has said who it is");
    let load = loads_session(&mut talk);
    // The agent tells again what was said in the session; the window has every row of it already.
    in_session(&mut talk, "s1", user_said("m1", "hi"));
    in_session(&mut talk, "s1", said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Said { .. } | chat::Event::User { queued: false, .. })), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    all.extend(told);
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "what waited goes when the agent is up, once");
    let log = log_of(all);
    assert!(log.ready && !log.asleep && !log.waking, "the Thread is up and awake");
    assert_eq!(said_rows(&log), ["hello"], "what the agent said is on the screen once");
    assert_eq!(user_rows(&log), ["hi", "again"]);
}

#[test]
fn a_message_typed_while_the_agent_wakes_waits_for_its_turn_and_a_second_request_to_sleep_is_refused() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.says(chat::Input::Sleep);
    say(&mut talk, "again");
    // The agent is still starting.
    say(&mut talk, "and this");
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "a Thread that wakes is not let go of again");
    assert_eq!(prompts_sent(&talk), ["hi"]);
    let load = loads_session(&mut talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    assert_eq!(prompts_sent(&talk), ["hi", "again"], "the first that waited goes");
    ends_turn(&mut talk);
    assert_eq!(prompts_sent(&talk), ["hi", "again", "and this"], "and the next after its end, not before");
}

#[test]
fn an_agent_that_ends_while_it_wakes_leaves_the_thread_its_rows_and_the_card_of_a_session_that_did_not_open() {
    let mut talk = waiting_thread(claude(), comes_back());
    let mut all = talk.heard();
    talk.says(chat::Input::Sleep);
    say(&mut talk, "again");
    talk.ev(Ev::Gone(Some(1)));
    all.extend(talk.heard());
    let log = log_of(all);
    // `thread_states::did_not_open`: not up, a session that was asked for, no sign-in, over.
    assert!(!log.ready && log.session.is_some() && !log.login && log.over, "the Thread is left with the card of a session that did not open");
    assert!(!log.asleep && !log.waking);
    assert_eq!(said_rows(&log), ["hello"], "its rows stay under the card");
    assert_eq!(talk.exit, None, "the program stays for the card's two ways out");
}

/// The pill of a Thread that is woken has the door of a start (`chat::Input::StopWaiting`, from the tenth second): the press ends the wake in the person's words and leaves the Thread what an agent that ends
/// while it wakes leaves it (the test above): its rows, and the card of a session that did not open, with the program kept for the card's ways.
#[test]
fn a_press_of_stop_waiting_while_the_agent_wakes_leaves_the_thread_its_rows_and_the_card_of_a_session_that_did_not_open() {
    let mut talk = waiting_thread(claude(), comes_back());
    let mut all = talk.heard();
    talk.says(chat::Input::Sleep);
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"], "the program is begun again");
    talk.later(crate::wait_ladder::DOOR_AT);
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "the engine is still inside its own wait for the agent to say who it is");
    talk.says(chat::Input::StopWaiting);
    all.extend(talk.heard());
    let said: Vec<String> = all.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect();
    assert!(said.iter().any(|words| words.starts_with("you stopped waiting for")), "the Thread says that it was the person's doing: {said:?}");
    let log = log_of(all);
    assert!(!log.ready && log.session.is_some() && !log.login && log.over, "the Thread is left with the card of a session that did not open");
    assert_eq!(said_rows(&log), ["hello"], "its rows stay under the card");
    assert_eq!(talk.exit, None, "the program stays for the card's two ways out");
}

#[test]
fn what_comes_from_the_agent_that_was_let_go_of_is_not_heard() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.says(chat::Input::Sleep);
    talk.heard();
    talk.update(said("late words"));
    talk.ev(Ev::Noise("a line of the old program".into()));
    talk.ev(Ev::Gone(Some(0)));
    let told = talk.heard();
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(talk.exit, None, "the end of the program that was let go of is no end of the Thread");
}

#[test]
fn a_window_that_comes_after_the_thread_fell_asleep_is_told_that_it_sleeps() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.says(chat::Input::Sleep);
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(fell_asleep(&told), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Wakeable { can: true })), "{told:?}");
}

#[test]
fn reopening_after_a_wake_does_not_replay_a_pending_wake() {
    let mut talk = waiting_thread(claude(), comes_back());
    talk.says(chat::Input::Sleep);
    say(&mut talk, "continue");
    let load = loads_session(&mut talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    ends_turn(&mut talk);
    talk.heard();
    talk.says(chat::Input::Resend);
    let log = log_of(talk.heard());
    assert!(log.ready && !log.asleep && !log.waking);
    assert_eq!(log.session.as_deref(), Some("s1"));
    assert_eq!(prompts_sent(&talk), ["hi", "continue"]);
}

#[test]
fn a_setting_that_was_chosen_while_the_agent_slept_is_asked_of_the_agent_again_when_it_is_back() {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, comes_back());
    let mut session = omps_options();
    session["sessionId"] = json!("s1");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1);
    let asked = talk.sent.len();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    assert_eq!(talk.sent.len(), asked, "nothing is asked of an agent that is not there");
    say(&mut talk, "again");
    let load = loads_session(&mut talk);
    // The session comes up as the agent keeps it: in the mode it had.
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": omps_options()}));
    let set = talk.sent.iter().rev().find(|value| value["method"] == "session/set_config_option").expect("asked of the agent again");
    assert_eq!((set["params"]["configId"].as_str(), set["params"]["value"].as_str()), (Some("mode"), Some("plan")), "{set}");
}

#[test]
fn the_log_of_a_thread_keeps_its_quiet_notes_through_a_sleep_and_a_wake_and_describes_where_it_is() {
    let hello = |ready: bool| chat::Event::Hello { who: "Fake Agent".into(), cwd: "/work".into(), ready, session: Some("s1".into()) };
    let mut log = log_of(vec![hello(true), chat::Event::Note { text: "Opened in a copy of the folder".into(), bad: false }]);
    assert_eq!(log.items.len(), 1, "the note is a row");
    log.apply(chat::Event::Asleep { on: true });
    assert!(log.asleep && !log.waking && log.ready);
    assert!(log.describe().contains(&"asleep".to_string()), "{:?}", log.describe());
    log.apply(chat::Event::Asleep { on: false });
    log.apply(hello(false));
    assert!(!log.asleep && log.waking && !log.ready);
    assert!(log.describe().contains(&"waking".to_string()), "{:?}", log.describe());
    log.apply(hello(true));
    assert!(log.ready && !log.waking, "up again");
    assert_eq!(log.items.len(), 1, "the note of the conversation is not taken for a note of a start that is over");
    // A Thread that is begun again (`Reset`) is no longer asleep, but it still knows that its agent can come back.
    log.apply(chat::Event::Wakeable { can: true });
    log.apply(chat::Event::Asleep { on: true });
    log.apply(chat::Event::Reset);
    assert!(!log.asleep && log.can_wake);
}

/// What the server tells a Thread of one of its helpers (`SubagentWake`): the end of it, its ask, its failure, or that it has shown nothing for a quarter of an hour (`server_quiet`).
fn helper_tells(state: crate::wire::AgentState, message: &str, report: &str) -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 5,
        child_name: Some("helper-5".into()),
        state,
        message: Some(message.into()),
        ask: None,
        report: Some(report.into()),
        waited: false,
    })
}

#[test]
fn what_a_helper_reports_asks_or_fails_with_and_its_silence_of_a_quarter_of_an_hour_each_bring_back_a_thread_that_sleeps() {
    use crate::wire::AgentState;
    // The helper that has finished is not what holds a Manager awake (`asleep_watch::runs_for`), so the Manager goes to sleep with its helpers about: whatever they say next is its
    // reason to be up, and the program is begun again for the session it had, with what was said.
    let tells = [
        ("its report", helper_tells(AgentState::Done, "all done", "[cursio] pane 5 (helper-5) finished in 3s. Its last answer: \"all done\"")),
        ("its ask", helper_tells(AgentState::Waiting, "Run the tests?", "[cursio] pane 5 (helper-5) needs you: Run the tests?")),
        ("its failure", helper_tells(AgentState::Error, "exit 1", "[cursio] pane 5 (helper-5) failed: exit 1")),
        ("its silence of 15 minutes", helper_tells(AgentState::Working, "helper-5 has shown nothing for 15 minutes", "[cursio] pane 5 (helper-5) has shown nothing for 15 minutes")),
    ];
    for (what, tell) in tells {
        let mut talk = waiting_thread(claude(), comes_back());
        talk.says(chat::Input::Sleep);
        assert_eq!(talk.sleeps, 1, "{what}: the Thread sleeps first");
        talk.heard();
        talk.says(tell);
        assert_eq!(talk.wakes, ["s1"], "{what}: the program is begun again, for the session it had");
        let load = loads_session(&mut talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
        let prompts = prompts_sent(&talk);
        assert!(prompts.last().is_some_and(|prompt| prompt.contains("pane 5")), "{what}: the agent is told of it once it is up: {prompts:?}");
    }
}
