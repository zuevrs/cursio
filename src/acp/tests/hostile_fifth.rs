//! Cells of the audit of what an agent says on the wire that no test drove, where the misbehaviour applies: a flood of what the extensions add to an update (`engine/air_updates.rs`), an omp that never answers the
//! providers that it can sign in to, or the sign-in (`engine/login.rs`, `omp_helper.rs`), and the three answers to a move to a turn of a session in every order, and a flood of them
//! (`engine/navigate.rs`). A stand-in agent is a list of messages, never a real one, and each test is held to a bound of CPU time (`within`): a cell that goes over it, or panics, is a fault.
//!
//! What every cell holds to is what the cells of the other hostile files hold to: no panic, the Thread goes on (the turn that is at work can be stopped and ended, a new message goes), the
//! window is told one end of a turn, and no more time goes by than a message is worth.

use super::hostile::ends_turn;
use super::hostile_second::OmpPlace;
use super::hostile_third::{Window, need, next_goes, own_folder};
use super::*;
use crate::testkit::mutate::within;

const CLAUDE: &str = "claude-agent-acp";
const CODEX: &str = "codex-acp";

// ---- a flood of what the extensions add

/// What a bridge says of its extensions in `initialize`: Claude Code's goal takes `set` and `clear`, Codex's takes all four.
fn air_of(program: &str) -> Value {
    if program == CLAUDE {
        json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue", "contextCompaction"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "clear"]}})
    } else {
        json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "pause", "resume", "clear"]}})
    }
}

/// The answer to `initialize` of a bridge that speaks the extensions and takes a system prompt.
fn initialize_answer(program: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": program, "version": "1"},
        "agentCapabilities": {"loadSession": true, "sessionCapabilities": {"resume": {}, "systemPrompt": {}}},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": air_of(program)}},
    }})
}

fn notice(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

/// A Thread of `program` whose first turn is at work, after the answers of a bridge that speaks the extensions.
fn at_work_as(program: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into()], prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(initialize_answer(program));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent.last().expect("a message was sent")["method"], "session/prompt");
    talk.heard();
    talk
}

/// One round of the flood: a goal that moves on, a prediction, the agent's record of a failure with an id of its own, a compaction with its numbers, and a value that it recommends. What a round
/// says is what no round before it said, so that nothing of it is the same as what the Thread holds.
fn air_round(n: usize) -> [Value; 3] {
    let goal = json!({"objective": format!("Goal {n}"), "status": "active", "tokensUsed": n, "tokenBudget": 50_000, "timeUsedSeconds": n});
    let failure = json!({"id": format!("limit-{n}"), "revision": 1, "category": "limit", "severity": "error", "title": format!("Usage limit reached ({n})"), "details": "It resets at 5pm.",
        "actions": ["retry", "login", "new_session"]});
    let recommended = if n.is_multiple_of(2) { "opus" } else { "sonnet" };
    let option = json!({"id": "model", "name": "model", "type": "select", "currentValue": "sonnet", "options": [{"value": "sonnet", "name": "SONNET"}, {"value": "opus", "name": "OPUS"}],
        "_meta": {"jetbrains": {"air": {"recommendedValue": recommended}}}});
    [
        notice(json!({"sessionUpdate": "session_info_update", "title": "A title",
            "_meta": {"jetbrains": {"air": {"goal": goal, "sessionFailure": failure}}, "promptSuggestions": {"suggestions": [{"text": format!("Run it again ({n})")}]}}})),
        notice(json!({"sessionUpdate": "compaction_update", "compactionId": format!("c{n}"), "status": "completed",
            "_meta": {"jetbrains": {"air": {"contextCompaction": {"version": 1, "trigger": "automatic", "preTokens": 84_000 + n, "postTokens": 22_000, "durationMs": 4_100}}}}})),
        notice(json!({"sessionUpdate": "config_option_update", "configOptions": [option]})),
    ]
}

/// How many of the records of a failure the window holds as rows of the conversation.
fn failure_rows(window: &Window) -> usize {
    window.log.items.iter().filter(|item| matches!(item, chat::Item::Failure(_))).count()
}

/// The most rows of the agent's records of failures that a Thread may be given by a flood of them.
const MOST_FAILURE_ROWS: usize = 2000;

/// A flood of the updates that the extensions add is taken in the time that it is worth, and the Thread is at work still: it is stopped, the end comes once, a window that comes late is told what is kept
/// of it and no more, the rows that the flood made are bounded, and the next message goes.
fn after_the_flood(program: &str, rounds: usize) -> Result<(), String> {
    let mut talk = at_work_as(program);
    let mut window = Window::default();
    for n in 0..rounds {
        for message in air_round(n) {
            talk.hears(message);
        }
        if n.is_multiple_of(1000) {
            window.take(&mut talk);
        }
    }
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    need(failure_rows(&window) <= MOST_FAILURE_ROWS, || format!("{} rows of failures in the window after {rounds} records of failures", failure_rows(&window)))?;
    need(talk.engine.chat.kept.len() <= MOST_KEPT_EVENTS, || format!("{} events are kept for a window that comes late", talk.engine.chat.kept.len()))?;
    talk.says(chat::Input::Cancel);
    window.take(&mut talk);
    ends_turn(&mut talk, 3);
    window.take(&mut talk);
    need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
    need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let weight: usize = told.iter().map(Telling::weight).sum();
    need(told.len() <= MOST_KEPT_EVENTS + 100, || format!("{} events for a window that comes late", told.len()))?;
    need(weight <= MOST_KEPT + (1 << 20), || format!("{weight} bytes for a window that comes late"))?;
    next_goes(&mut talk, &mut window)
}

#[test]
fn a_flood_of_what_the_extensions_add_is_taken_in_its_own_time_and_leaves_the_thread_stoppable_with_rows_that_are_bounded() {
    for program in [CLAUDE, CODEX] {
        within(&format!("a flood of the extensions' updates to {program}"), 8, || after_the_flood(program, 20_000)).unwrap_or_else(|why| panic!("{program}: {why}"));
    }
}

// ---- omp that never answers

/// The id that the bridge gave the last command of `kind` that it wrote to omp, or null for a Thread that wrote none.
fn id_of_command(place: &OmpPlace, kind: &str) -> Value {
    place.to_omp.iter().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|sent| sent["type"] == kind).map_or(Value::Null, |sent| sent["id"].clone())
}

/// How many commands of `kind` were written to omp.
fn commands_of(place: &OmpPlace, kind: &str) -> usize {
    place.to_omp.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter(|sent| sent["type"] == kind).count()
}

/// A Thread of omp whose first turn is at work and that has asked omp for the providers it can sign in to.
fn providers_asked() -> OmpPlace {
    let mut place = OmpPlace::new();
    place.talk.says(chat::Input::ReadLoginProviders);
    place.pump();
    place
}

/// A Thread of omp whose first turn is at work and that has told omp to sign in to a provider.
fn signing_in() -> OmpPlace {
    let mut place = OmpPlace::new();
    place.talk.says(chat::Input::SignIn { provider: "anthropic".into(), name: "Anthropic".into() });
    place.pump();
    place
}

/// The Thread that the stop and the end of the turn leave, as every cell holds to it: not ended, one end told, nothing standing, and the next message goes (a manual compaction that omp says is at
/// work holds it for the time that the engine gives it).
fn then_goes_on(place: &mut OmpPlace, window: &mut Window) -> Result<(), String> {
    place.talk.says(chat::Input::Cancel);
    window.take(&mut place.talk);
    place.pump();
    place.hears(r#"{"type":"agent_end","messages":[]}"#);
    window.take(&mut place.talk);
    need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
    need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    need(place.talk.asks_is_empty(), || "an ask is left standing after Stop and the end of the turn".to_string())?;
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    let sent = place.talk.sent.len();
    place.talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    for _ in 0..7 {
        if place.talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt") {
            break;
        }
        place.talk.later(Duration::from_secs(60));
        place.talk.ev(Ev::Tick);
    }
    need(place.talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt"), || "a new message did not go in seven minutes".to_string())
}

/// A Thread that asked omp for something and is never answered: a day goes by in the hours of the engine's own clock, the window asks again and again, and the Thread is then stopped, ended and
/// goes on. What the window is told is what the Thread said when it asked and nothing that omp did not say.
fn never_answered(asked: &dyn Fn() -> OmpPlace, asks_again: &dyn Fn(&mut OmpPlace)) -> Result<OmpPlace, String> {
    let mut place = asked();
    let mut window = Window::default();
    window.take(&mut place.talk);
    let at_first = window.log.items.len();
    for _ in 0..24 {
        place.talk.later(Duration::from_secs(3600));
        place.talk.ev(Ev::Tick);
        place.pump();
    }
    for _ in 0..3_000 {
        asks_again(&mut place);
    }
    window.take(&mut place.talk);
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    need(window.log.items.len() <= at_first + 3_001, || format!("{} rows of the Thread for {} before the asks", window.log.items.len(), at_first))?;
    then_goes_on(&mut place, &mut window)?;
    Ok(place)
}

#[test]
fn an_omp_that_never_answers_the_providers_leaves_a_thread_that_is_stopped_ended_once_and_goes_on_however_often_it_was_asked() {
    let place = within("omp never answers the providers", 4, || never_answered(&providers_asked, &|place| {
        place.talk.says(chat::Input::ReadLoginProviders);
        place.pump();
    }))
    .unwrap_or_else(|why| panic!("{why}"));
    assert!(commands_of(&place, "get_login_providers") >= 1, "omp was asked: {:?}", place.to_omp.iter().take(4).collect::<Vec<_>>());
    assert!(!id_of_command(&place, "get_login_providers").is_null());
}

#[test]
fn an_omp_that_never_answers_the_sign_in_leaves_a_thread_that_is_stopped_ended_once_and_goes_on_and_a_second_pick_is_said_in_words_and_not_sent() {
    let place = within("omp never answers the sign-in", 4, || never_answered(&signing_in, &|place| {
        place.talk.says(chat::Input::SignIn { provider: "github-copilot".into(), name: "GitHub Copilot".into() });
        place.pump();
    }))
    .unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(commands_of(&place, "login"), 1, "a second sign-in is not written to an omp that waits for the first: {:?}", place.to_omp.iter().take(6).collect::<Vec<_>>());
    let told = format!("{:?}", place.talk.chat);
    assert!(!told.contains("Signed in"), "no end of the sign-in was invented: {told}");
}

// ---- the three answers to a move

/// A Thread of omp (one that can be gone back in) whose first turn is over and that has asked to stand at a turn of its session: omp has been asked to move there, to say the way that ends at that
/// turn, and to say what state it is in.
fn going_to_a_turn() -> OmpPlace {
    let mut place = OmpPlace::capable();
    // The session that omp is in is the Thread's own, which is what a move inside a session needs.
    place.hears(&json!({"type": "response", "id": "state-0", "command": "get_state", "success": true, "data": {"sessionId": "s1"}}).to_string());
    place.hears(r#"{"type":"agent_end","messages":[]}"#);
    place.talk.says(chat::Input::GoToTurn { id: "u4".into() });
    place.pump();
    place
}

/// The three things that a move asks of omp, in the order that they are asked in.
const MOVE: [&str; 3] = ["navigate_tree", "get_messages", "get_state"];

/// What omp answers to `command` when all goes well, for the Thread `place` that asked.
fn move_answer(place: &OmpPlace, command: &str) -> String {
    let data = match command {
        "navigate_tree" => json!({"cancelled": false, "editorText": "the words of the turn"}),
        "get_messages" => json!({"messages": [{"role": "user", "content": "first"}, {"role": "assistant", "content": [{"type": "text", "text": "Done."}]}]}),
        _ => json!({"sessionId": "s1", "model": {"provider": "anthropic", "id": "claude-sonnet-4-5"}, "thinkingLevel": "high", "isStreaming": false}),
    };
    json!({"type": "response", "id": id_of_command(place, command), "command": command, "success": true, "data": data}).to_string()
}

/// What the window was told, taken into `window`: how many times it was told to begin the conversation again (`Reset`), and the words of all of it.
fn told_now(place: &mut OmpPlace, window: &mut Window) -> (usize, String) {
    let told = place.talk.heard();
    let resets = told.iter().filter(|event| matches!(event, chat::Event::Reset)).count();
    let words = format!("{told:?}");
    for event in told {
        window.ends += usize::from(matches!(event, chat::Event::Done { .. }));
        window.log.apply(event);
    }
    (resets, words)
}

/// The Thread that a move leaves, whatever omp said of it: not ended, not at work, and the next message goes (a session that is asked for and not given is let go of when the Thread has waited for it).
fn after_the_move(place: &mut OmpPlace, window: &mut Window) -> Result<(), String> {
    window.take(&mut place.talk);
    place.talk.later(crate::acp::engine::SESSION_WITHIN + Duration::from_secs(10));
    place.talk.ev(Ev::Tick);
    window.take(&mut place.talk);
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    need(window.log.working.is_none(), || "the Thread says it works after a move".to_string())?;
    next_goes(&mut place.talk, window)
}

/// The three answers of a move, which all go well, arrive in the order `order` (the places in `MOVE`): what the window was told, and whether the Thread went on as every cell holds to.
fn the_three_in_an_order(order: [usize; 3]) -> Result<String, String> {
    let mut place = going_to_a_turn();
    let mut window = Window::default();
    let _ = place.talk.heard();
    let mut told = String::new();
    for at in order {
        place.hears(&move_answer(&place, MOVE[at]));
        told.push_str(&told_now(&mut place, &mut window).1);
    }
    after_the_move(&mut place, &mut window)?;
    Ok(told)
}

#[test]
fn the_three_answers_to_a_move_in_every_order_leave_a_thread_that_is_moved_to_the_new_place_once_and_goes_on() {
    let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut not_moved = Vec::new();
    for order in orders {
        let told = within(&format!("the answers of a move in the order {order:?}"), 2, || the_three_in_an_order(order)).unwrap_or_else(|why| panic!("{order:?}: {why}"));
        if !(told.contains("Reset") && told.contains("Done.")) {
            not_moved.push(format!("{:?}: {told}", order.map(|at| MOVE[at])));
        }
    }
    assert!(not_moved.is_empty(), "the Thread is told the way to the new place whatever the order of the answers:\n{}", not_moved.join("\n"));
}

/// The three answers of a move, which all go well, come again and again, each as often as the others. The time that it takes, how often the window was told to begin the conversation again, and that
/// the Thread goes on are what is asked of it. The rows are not held to a number: the bridge reads the answer that brings the history by the name of the command and not by the id of the request, so a repeat of
/// it brings the history again.
fn a_flood_of_the_three(rounds: usize) -> Result<usize, String> {
    let mut place = going_to_a_turn();
    let mut window = Window::default();
    let _ = place.talk.heard();
    let frames: Vec<String> = MOVE.iter().map(|command| move_answer(&place, command)).collect();
    let mut resets = 0;
    for round in 0..rounds {
        for frame in &frames {
            place.hears(frame);
        }
        if round.is_multiple_of(500) {
            resets += told_now(&mut place, &mut window).0;
        }
    }
    resets += told_now(&mut place, &mut window).0;
    after_the_move(&mut place, &mut window)?;
    Ok(resets)
}

#[test]
fn a_flood_of_the_three_answers_to_a_move_is_taken_in_its_own_time_and_moves_the_thread_once_and_it_goes_on() {
    let resets = within("a flood of the answers of a move", 6, || a_flood_of_the_three(10_000)).unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(resets, 1, "the window is told once to begin the conversation again");
}
