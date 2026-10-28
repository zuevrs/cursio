//! The Thread's states against the events that reach it (the audit `night_thread_interactions`): the cells that no pack tested together. Each
//! test names a state and an event and says what the engine does there. The agent is a stand-in that `Talk` speaks for; nothing runs. The
//! other halves of the same cells are `chat/interactions_tests.rs` (what the log does) and `chat_ui/window_tests/interactions_*.rs` (what the
//! window draws and says).

use super::*;

/// A Claude Code Thread: its card says that it comes back from its session, so that it may be let go of.
fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The id of the prompt that was sent last: what its end is told by.
fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent")
}

fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.update(said("hello"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// The events as a window applies them, one log for what was told.
fn log_of(told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

/// A Thread that can be let go of, with one turn behind it, waiting for the next.
fn waiting_thread() -> Talk {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk
}

/// A Thread that is up with a command of the agent waiting for the person's leave: what was told so far, and the engine.
fn asking_thread() -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(chatty());
    talk.up();
    say(&mut talk, "run the tests");
    talk.update(call("t1", "Run the tests", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "the card is told: {told:?}");
    (talk, told)
}

#[test]
fn a_permission_that_comes_when_no_turn_is_at_work_keeps_the_thread_awake_until_it_is_answered() {
    let mut talk = waiting_thread();
    talk.heard();
    talk.update(call("late", "Run a task that was left behind", "execute", "in_progress"));
    talk.hears(permission_request(70, "late", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 0, "a card waits for the person: the agent that asked is not let go of");
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Asleep { on: true })));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 0, "the command it asked for still runs, and its end would cut it short");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "late", "status": "completed"}));
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "answered, and the command over, it may sleep as any Thread that waits");
}

#[test]
fn a_stop_where_no_turn_is_at_work_changes_nothing_and_tells_nothing() {
    // Starting (the agent has not said who it is), opening a session, up and waiting, and let go of.
    let mut starting = Talk::new(chatty());
    starting.ev(Ev::Start);
    let mut opening = Talk::new(chatty());
    up_with(&mut opening, json!({}));
    let mut waiting = waiting_thread();
    let mut asleep = waiting_thread();
    asleep.says(chat::Input::Sleep);
    for (state, talk) in [("starting", &mut starting), ("opening the session", &mut opening), ("waiting", &mut waiting), ("asleep", &mut asleep)] {
        talk.heard();
        let sent = talk.sent.len();
        talk.says(chat::Input::Cancel);
        assert_eq!(talk.sent.len(), sent, "{state}: nothing is said to the agent");
        assert!(talk.heard().is_empty(), "{state}: nothing is told to the window");
        assert_eq!(talk.exit, None, "{state}: a first stop never ends the program");
    }
}

#[test]
fn a_message_typed_before_the_agent_is_up_waits_and_goes_once_when_it_is() {
    for (stage, answered) in [("initializing", 0), ("opening the session", 1)] {
        let mut talk = Talk::new(chatty());
        talk.ev(Ev::Start);
        if answered == 1 {
            talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
        }
        say(&mut talk, "early");
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "early")), "{stage}: it is a row that waits: {told:?}");
        assert!(prompts_sent(&talk).is_empty(), "{stage}: nothing goes before the session is open");
        if answered == 0 {
            talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
        }
        let new = talk.sent.iter().rev().find(|value| value["method"] == "session/new").and_then(|value| value["id"].as_u64()).expect("a session was asked for");
        talk.hears(json!({"jsonrpc": "2.0", "id": new, "result": {"sessionId": "s1"}}));
        assert_eq!(prompts_sent(&talk), ["early"], "{stage}: it goes once, when the agent is up");
    }
}

#[test]
fn an_agent_that_ends_while_a_question_waits_leaves_nothing_that_waits_for_the_person() {
    // A leave for a command, and a set of questions: the two ways that an agent asks in the middle of a turn.
    let (mut talk, mut all) = asking_thread();
    talk.ev(Ev::Gone(Some(1)));
    all.extend(talk.heard());
    let log = log_of(all);
    assert!(log.over);
    assert!(log.asked().is_none(), "the card of a command that nobody can allow any more is not left to be pressed");

    let mut talk = Talk::new(chatty());
    talk.up();
    say(&mut talk, "pick");
    talk.hears(cursor_asks(71, two_questions()));
    let mut all = talk.heard();
    assert!(all.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{all:?}");
    talk.ev(Ev::Gone(Some(1)));
    all.extend(talk.heard());
    let log = log_of(all);
    assert!(log.over && log.asked().is_none(), "nor the card of questions");
}

#[test]
fn an_answer_to_a_question_that_is_gone_is_no_answer_and_says_nothing_to_the_agent() {
    let (mut talk, told) = asking_thread();
    let (ask, ..) = ask_of(&told);
    // The turn is stopped: the question is answered with nothing, and the agent is told to stop.
    talk.says(chat::Input::Cancel);
    talk.heard();
    let sent = talk.sent.len();
    // A press that was on its way when the card went (a banner, a second window) is for a question that is not there.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.says(chat::Input::Pick { ask, chosen: vec![0], text: None });
    talk.says(chat::Input::Reply { ask, text: "yes".into() });
    assert_eq!(talk.sent.len(), sent, "nothing goes to the agent for a question that was answered");
    assert!(talk.heard().is_empty());
}

#[test]
fn a_wake_asked_of_a_thread_that_is_awake_does_nothing() {
    let mut talk = waiting_thread();
    talk.heard();
    let sent = talk.sent.len();
    talk.says(chat::Input::Wake);
    assert!(talk.wakes.is_empty(), "no program is begun for a Thread that has one");
    assert_eq!(talk.sent.len(), sent);
    assert!(talk.heard().is_empty());
}

#[test]
fn the_clock_and_the_size_of_the_terminal_do_nothing_to_a_thread_that_sleeps_and_are_kept_for_its_wake() {
    let mut talk = waiting_thread();
    talk.says(chat::Input::Sleep);
    talk.heard();
    let sent = talk.sent.len();
    talk.later(Duration::from_secs(3600));
    talk.ev(Ev::Tick);
    talk.ev(Ev::Resize(100));
    assert_eq!(talk.sent.len(), sent, "nothing is said to a program that is not there");
    let told = talk.heard();
    assert!(told.iter().all(|event| matches!(event, chat::Event::Beat)), "only the heartbeat that says the program is there is told: {told:?}");
    assert_eq!(talk.exit, None);
}
