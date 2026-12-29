//! A Thread of OpenCode that was left alone for an hour and written to again. A person said that after a while away the Thread "started to overload" when they wrote on; `g_asleep` lets the
//! agent of a quiet Thread go and the next message brings it back (`acp/engine/asleep.rs`), so what the return costs is the whole of what that Thread does at it. The agent here is a
//! stand-in with the handshake that a real OpenCode 2.4.4 recorded (it goes back to a session by `session/load`, which tells the saved messages again, and by `session/resume`, which does
//! not), and the hour is this test's own clock. The cost is counted, not timed: the programs begun, the requests asked of the agent and what the window is told, none of which may grow
//! with how much the session holds, or with how long the Thread was quiet.

use super::*;
use crate::acp::engine::ticks::Rate;

/// The agent that was let go of: OpenCode's card says that it comes back from its session (`vendors::wake`), so a Thread of it sleeps.
fn opencode() -> Options {
    Options { command: vec!["/opt/fake/opencode".into(), "acp".into()], ..chatty() }
}

/// What `opencode acp` 2.4.4 said of itself at its start: `loadSession` and the `resume` of its sessions.
fn who_it_is(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "OpenCode", "version": "2.4.4"},
        "agentCapabilities": {
            "loadSession": true,
            "mcpCapabilities": {"http": true, "sse": false},
            "promptCapabilities": {"embeddedContext": true, "image": true},
            "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "delete": {}, "fork": {}, "list": {}, "resume": {}},
        },
        "authMethods": [],
    }})
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.update(said("done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// A Thread of OpenCode with one turn behind it that waits for the next, as the window has it: nothing at work, nothing queued.
fn opencode_thread() -> Talk {
    let mut talk = Talk::new(opencode());
    talk.ev(Ev::Start);
    talk.hears(who_it_is(last_id(&talk)));
    assert_eq!(talk.sent[1]["method"], "session/new", "{:?}", talk.sent_methods());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk
}

/// What the agent tells again of a session that holds `turns` exchanges when it is asked for it by `session/load`: what was said, what was asked, every command and its end. The frames reach
/// the engine one after another with no time between them, as the replay of a program that reads its own files has none to speak of.
fn tells_again(talk: &mut Talk, turns: usize) {
    let mut frames = Vec::new();
    for turn in 0..turns {
        frames.push(user_said(&format!("m{turn}"), "run the tests"));
        frames.push(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "the tests first"}}));
        frames.push(call(&format!("c{turn}"), "bash", "execute", "in_progress"));
        frames.push(json!({"sessionUpdate": "tool_call_update", "toolCallId": format!("c{turn}"), "status": "completed", "content": [
            {"type": "content", "content": {"type": "text", "text": "ok. 12 passed"}},
        ]}));
        frames.push(said("They pass."));
    }
    // What describes the session as it is now comes after the history, once: it is the one part of the replay that the window is told.
    frames.push(json!({"sessionUpdate": "available_commands_update", "availableCommands": [
        {"name": "compact", "description": "compact the session"},
        {"name": "undo", "description": "revert the last message"},
    ]}));
    frames.push(json!({"sessionUpdate": "usage_update", "used": 41_000, "size": 200_000, "cost": {"amount": 0.42, "currency": "USD"}}));
    frames.push(json!({"sessionUpdate": "session_info_update", "title": "Fix the build"}));
    for update in frames {
        let line = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}).to_string();
        let outs = talk.engine.on(Ev::Agent(parse(&line).expect("a message")), talk.now);
        talk.absorb(outs);
    }
}

/// What the return of the person to a Thread that slept for an hour cost, and what was asked of the agent to bring it back.
#[derive(Debug, PartialEq)]
struct Return {
    /// How many times the program was begun again, and for which sessions.
    wakes: Vec<String>,
    /// Every request that was asked of the agent from the first word typed to the prompt that went to it.
    asked: Vec<String>,
    /// What the window was told while the agent told the session again, and from the first word to the end of the turn.
    told_while_it_told_again: usize,
    told_in_all: usize,
}

/// A Thread of OpenCode that sleeps for an hour of its own clock, is written to, brings its agent back for a session of `turns` exchanges, and goes through one more turn.
fn returns_after_an_hour(turns: usize) -> Return {
    let mut talk = opencode_thread();
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Wakeable { can: true })), "the window is told that OpenCode comes back: {:?}", talk.chat);
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the program is let go of once");
    talk.heard();
    let asked_before = talk.sent.len();

    // The hour: a tick for each beat of a Thread that sleeps, five seconds. Nothing is asked of an agent that is not there and no program is begun.
    let mut beats = 0;
    for _ in 0..720 {
        talk.later(Duration::from_secs(5));
        talk.ev(Ev::Tick);
        let told = talk.heard();
        assert!(told.iter().all(|event| matches!(event, chat::Event::Beat)), "a Thread that sleeps tells nothing but the beat: {told:?}");
        beats += told.len();
    }
    assert!(beats <= 720, "no more beats than ticks: {beats}");
    assert_eq!(talk.sent.len(), asked_before, "nothing is asked of the agent in the hour");
    assert!(talk.wakes.is_empty(), "no program is begun in the hour");
    assert_eq!(talk.engine.tick_rate(), Rate::Asleep, "the program is ticked once in five seconds, not eight times a second");

    // The return: the first message brings the agent back, the session is asked for once, and what it tells again is not told to the window.
    say(&mut talk, "I am back");
    let wakes = talk.wakes.clone();
    assert_eq!(talk.sent.len(), asked_before + 1, "nothing is asked before the agent has said who it is");
    talk.hears(who_it_is(last_id(&talk)));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{load}");
    assert_eq!(load["params"]["cwd"], "/work/project", "the agent is asked for the session in the folder it was made in: OpenCode refuses any other");
    let sent_before_replay = talk.sent.len();
    talk.heard();
    tells_again(&mut talk, turns);
    assert_eq!(talk.sent.len(), sent_before_replay, "nothing the agent tells again is answered");
    let told_while_it_told_again = talk.heard().len();
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    assert_eq!(prompts_sent(&talk), ["hi", "I am back"], "the message that waited goes as the session is up, once, with no tick between");
    assert_eq!(talk.engine.tick_rate(), Rate::Quick, "the turn is at work");
    ends_turn(&mut talk);
    assert_eq!(talk.engine.tick_rate(), Rate::Resting, "and when it is over the program is ticked once for each beat again");
    let told_in_all = told_while_it_told_again + talk.heard().len();

    let asked = talk.sent_methods()[asked_before..].to_vec();
    Return { wakes, asked, told_while_it_told_again, told_in_all }
}

fn times(asked: &[String], method: &str) -> usize {
    asked.iter().filter(|asked| asked.as_str() == method).count()
}

#[test]
fn an_opencode_thread_left_for_an_hour_wakes_with_one_start_one_load_and_the_message_once() {
    let back = returns_after_an_hour(3);
    assert_eq!(back.wakes, ["s1"], "the program is begun once, for the session it had");
    for (method, count) in [("initialize", 1), ("session/load", 1), ("session/prompt", 1), ("session/new", 0), ("session/resume", 0)] {
        assert_eq!(times(&back.asked, method), count, "{method}: {:?}", back.asked);
    }
    // Of all that the agent tells again, the window hears what describes the session as it is now and not one word of the conversation: a session with no history says the same.
    let no_history = returns_after_an_hour(0);
    assert_eq!(back.told_while_it_told_again, no_history.told_while_it_told_again, "the conversation that is told again reached the window");
}

#[test]
fn what_a_return_costs_does_not_grow_with_what_the_session_holds() {
    let short = returns_after_an_hour(2);
    let long = returns_after_an_hour(400);
    assert_eq!(long, short, "the same starts, the same requests and the same events whether the agent tells again two exchanges or four hundred");
}
