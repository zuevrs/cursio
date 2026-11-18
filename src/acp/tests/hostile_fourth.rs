//! The fourth pass of the audit `night_wire_hostile_agent` (2026-11-18): the messages that an agent can say since the third pass (2026-11-15) and that no pass has driven.
//! The second pass played every kind of message of an agent with each part of it of the wrong kind, and the third the answers to what the window asks later; since then
//! the two bridges that Cursio starts (`claude-agent-acp`, `codex-acp`) say more in the words of the AIR extensions (`acp/air.rs`: the goal of a session, what the person
//! writes next, a record of a failure, the value that is recommended, the numbers of a compaction, and what the answer that ends a turn says of the prompt cache), and
//! Codex's bridge asks a question that it does not wait for (`acp/engine/air_later.rs`). Each of these is a valid message here, and each part of it, in turn, is taken out or
//! put right by something of another kind (`testkit::confuse`); the Thread that gets it is the Thread of that bridge, with the words of `initialize` that make it read them.
//!
//! What every cell holds to is what the second pass's cells hold to (`hostile_second::one_in`): no panic, the Thread goes on (the turn that is at work can be stopped and
//! ended, a new message goes), the window is told an end once, a request of the agent is answered once and not twice, and no more time goes by than a message is worth.
//! A stand-in agent is a list of messages, never a real one. A run takes one in four of the variants of a message; `CURSIO_HOSTILE_ALL=1` takes all.

use super::hostile::{answers_to, ends_turn};
use super::hostile_second::{Place, Way, cells_in};
use super::hostile_third::{Window, need, next_goes};
use super::*;
use crate::acp::cli::event_of;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;

const CLAUDE: &str = "claude-agent-acp";
const CODEX: &str = "codex-acp";

/// A folder of its own for each Thread of these tests (what waits for a session is kept under a key that has its folder in it, in a place that every test of a process shares).
fn own_folder() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    std::path::PathBuf::from(format!("/work/hostile-fourth-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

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

fn select(id: &str, current: &str, values: &[&str], recommended: Option<&str>) -> Value {
    let options: Vec<Value> = values.iter().map(|value| json!({"value": value, "name": value.to_uppercase()})).collect();
    let mut option = json!({"id": id, "name": id, "type": "select", "currentValue": current, "options": options});
    if let Some(recommended) = recommended {
        option["_meta"] = json!({"jetbrains": {"air": {"recommendedValue": recommended}}});
    }
    option
}

fn notice(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

fn info(meta: Value) -> Value {
    json!({"sessionUpdate": "session_info_update", "title": "A title", "_meta": meta})
}

fn failure() -> Value {
    json!({"id": "limit-1", "revision": 2, "category": "limit", "severity": "error", "title": "Usage limit reached", "details": "It resets at 5pm.", "actions": ["retry", "login", "new_session"]})
}

fn compaction(status: &str, said: Value) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status, "_meta": {"jetbrains": {"air": {"contextCompaction": said}}}})
}

/// A Thread of `program` whose first turn is at work, after the answers of a bridge that speaks the extensions.
fn at_work_as(program: &str) -> (Talk, u64) {
    let mut talk = Talk::new(Options { command: vec![program.into()], prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(initialize_answer(program));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent.last().expect("a message was sent")["method"], "session/prompt");
    talk.heard();
    (talk, 0)
}

// ---- what a bridge says while a session runs

/// Every kind of `session/update` that the extensions add, each as a bridge says it with all its parts.
fn air_updates() -> Vec<(&'static str, Value)> {
    let goal = json!({"objective": "Make all tests pass", "status": "active", "tokensUsed": 12_400, "tokenBudget": 50_000, "timeUsedSeconds": 75});
    let updates = vec![
        ("a goal", info(json!({"jetbrains": {"air": {"goal": goal}}}))),
        (
            "a goal, a failure and a prediction at once",
            info(json!({"jetbrains": {"air": {"goal": goal, "sessionFailure": failure()}}, "promptSuggestions": {"suggestions": [{"text": "Run the tests again"}, {"text": "Explain it"}]}})),
        ),
        ("a goal taken away", info(json!({"jetbrains": {"air": {"goal": null}}}))),
        ("a prediction", info(json!({"promptSuggestions": {"suggestions": [{"text": "Run the tests again"}]}}))),
        ("a failure", info(json!({"jetbrains": {"air": {"sessionFailure": failure()}}}))),
        ("a compaction with its numbers", compaction("completed", json!({"version": 1, "trigger": "automatic", "preTokens": 84_000, "postTokens": 22_000, "durationMs": 4_100}))),
        ("a compaction that failed", compaction("failed", json!({"version": 1, "error": "the model refused the summary"}))),
        (
            "the options with a recommended value",
            json!({"sessionUpdate": "config_option_update", "configOptions": [select("model", "sonnet", &["sonnet", "opus"], Some("opus")), select("effort", "high", &["low", "high"], Some("high"))]}),
        ),
    ];
    updates.into_iter().map(|(label, update)| (label, notice(update))).collect()
}

/// The question that Codex's bridge asks and does not wait for, and the request that takes it back.
fn async_form(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A couple of details would help.",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "Which environment?", "oneOf": [{"const": "Staging", "title": "Staging"}, {"const": "Production", "title": "Production"}]},
            "q1": {"type": "string", "title": "Keep it reversible?", "oneOf": [{"const": "yes", "title": "Yes"}, {"const": "no", "title": "No"}]},
            "q2": {"type": "string", "title": "Anything else?"},
        }},
        "_meta": {"codex": {"delivery": "async"}},
    }})
}

fn withdraws(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": id}})
}

/// What the answer that ends a turn says besides how it ended: what the turn used of the prompt cache, and the record of a failure.
fn turn_answers() -> Vec<(&'static str, Value)> {
    let end = |result: Value| json!({"jsonrpc": "2.0", "id": 3, "result": result});
    vec![
        (
            "the end of a turn with the cache it used",
            end(json!({"stopReason": "end_turn", "usage": {"inputTokens": 12, "outputTokens": 300, "cachedReadTokens": 40_000, "cachedWriteTokens": 1_500, "totalTokens": 41_812,
                "cache_creation": {"ephemeral_1h_input_tokens": 1_500, "ephemeral_5m_input_tokens": 0}}})),
        ),
        ("the end of a turn with the cache in its meta", end(json!({"stopReason": "end_turn", "_meta": {"usage": {"input_tokens": 12, "cache_read_input_tokens": 40_000, "cache_creation_input_tokens": 1_500}}}))),
        ("the end of a turn with a record of a failure", end(json!({"stopReason": "end_turn", "_meta": {"jetbrains": {"air": {"sessionFailure": failure()}}}}))),
        ("the end of a turn that was refused", end(json!({"stopReason": "refusal", "_meta": {"jetbrains": {"air": {"sessionFailure": failure()}}}, "usage": {"inputTokens": 1}}))),
    ]
}

#[test]
fn every_part_of_what_the_extensions_add_to_an_update_of_the_wrong_kind_leaves_the_thread_at_work_stoppable_and_not_stuck() {
    for program in [CLAUDE, CODEX] {
        cells_in(&format!("air updates of {program} at work, Stop"), &air_updates(), Place::AtWork, Way::Stop, &|| at_work_as(program));
    }
}

#[test]
fn every_part_of_what_the_extensions_add_to_an_update_of_the_wrong_kind_leaves_the_thread_at_rest_able_to_go_on() {
    for program in [CLAUDE, CODEX] {
        cells_in(&format!("air updates of {program} at rest, Stop"), &air_updates(), Place::AtRest, Way::Stop, &|| at_work_as(program));
    }
}

#[test]
fn every_part_of_what_the_extensions_add_to_an_update_of_the_wrong_kind_leaves_a_thread_whose_agent_goes_over_in_words() {
    cells_in("air updates of claude at work, the agent goes", &air_updates(), Place::AtWork, Way::Gone, &|| at_work_as(CLAUDE));
}

#[test]
fn every_part_of_the_answer_that_ends_a_turn_of_the_wrong_kind_leaves_the_thread_stoppable_and_able_to_go_on() {
    for program in [CLAUDE, CODEX] {
        cells_in(&format!("the end of a turn of {program}, Stop"), &turn_answers(), Place::AtWork, Way::Stop, &|| at_work_as(program));
        cells_in(&format!("the end of a turn of {program}, the agent goes"), &turn_answers(), Place::AtWork, Way::Gone, &|| at_work_as(program));
    }
}

#[test]
fn every_part_of_the_message_that_takes_a_question_back_of_the_wrong_kind_leaves_the_thread_stoppable_and_able_to_go_on() {
    let corpus = [("a question taken back", withdraws(70))];
    cells_in("a question taken back at work, Stop", &corpus, Place::AtWork, Way::Stop, &|| at_work_as(CODEX));
    cells_in("a question taken back at rest, Stop", &corpus, Place::AtRest, Way::Stop, &|| at_work_as(CODEX));
    cells_in("a question taken back at work, the agent goes", &corpus, Place::AtWork, Way::Gone, &|| at_work_as(CODEX));
}

/// The question that the agent does not wait for comes with a part of it of another kind, and its turn is stopped: the Thread is the Thread it was, the request is never answered
/// twice, and where the bridge takes the question back as its turn ends (it does, and the engine holds a capsule until it does) the request has been answered once and nothing waits.
fn after_the_question(question: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(question.to_string(), false) else { return Ok(()) };
    let (mut talk, _) = at_work_as(CODEX);
    let mut window = Window::default();
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    need(answers_to(&talk, &json!(70)) <= 1, || format!("the question was answered {} times", answers_to(&talk, &json!(70))))?;
    talk.says(chat::Input::Cancel);
    window.take(&mut talk);
    talk.hears(withdraws(70));
    ends_turn(&mut talk, 3);
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
    need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    need(talk.asks_is_empty() && talk.engine.later.is_empty(), || "a question is left standing after Stop, the taking back and the end of the turn".to_string())?;
    need(answers_to(&talk, &json!(70)) == 1, || format!("the question was answered {} times in the end", answers_to(&talk, &json!(70))))?;
    next_goes(&mut talk, &mut window)
}

#[test]
fn every_part_of_the_question_that_is_not_waited_for_of_the_wrong_kind_is_answered_once_and_leaves_the_thread_stoppable() {
    let mut matrix = Matrix::new("a question that is not waited for");
    let message = async_form(70);
    let variants = confusions("the question", &message, 60);
    let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
    matrix.cell(&format!("the question, {} variants", variants.len()), size, || judged(&variants, after_the_question));
    matrix.end();
}

/// The question is held as a capsule and the agent takes it back with a message of which a part is of another kind: the Thread is the Thread it was and the request is
/// never answered twice (a message that is not understood takes nothing back: the capsule stays, as the bridge's own end of the turn is what takes it).
fn after_a_withdrawal(withdrawal: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(withdrawal.to_string(), false) else { return Ok(()) };
    let (mut talk, _) = at_work_as(CODEX);
    let mut window = Window::default();
    talk.hears(async_form(70));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?} when the question came", talk.exit))?;
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    need(answers_to(&talk, &json!(70)) <= 1, || format!("the question was answered {} times", answers_to(&talk, &json!(70))))?;
    talk.says(chat::Input::Cancel);
    window.take(&mut talk);
    ends_turn(&mut talk, 3);
    window.take(&mut talk);
    need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
    need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    need(talk.asks_is_empty(), || "an ask is left standing after Stop and the end of the turn".to_string())?;
    need(answers_to(&talk, &json!(70)) <= 1, || format!("the question was answered {} times in the end", answers_to(&talk, &json!(70))))?;
    next_goes(&mut talk, &mut window)
}

#[test]
fn a_question_that_is_held_and_taken_back_by_a_message_of_the_wrong_kind_is_never_answered_twice_and_leaves_the_thread_able_to_go_on() {
    let mut matrix = Matrix::new("a held question that is taken back");
    let message = withdraws(70);
    let variants = confusions("the question taken back", &message, 60);
    let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
    matrix.cell(&format!("the question taken back, {} variants", variants.len()), size, || judged(&variants, after_a_withdrawal));
    matrix.end();
}

// ---- what a bridge says as it comes up

/// What the first answers of a bridge can be: the one to `initialize`, with the words of its extensions and of its system prompt, and the one to `session/new`, with the options
/// that recommend a value.
fn start_answers() -> Vec<(&'static str, Value)> {
    let session = json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "configOptions": [
        select("model", "sonnet", &["sonnet", "opus"], Some("opus")),
        select("effort", "high", &["low", "high"], Some("turbo")),
    ], "modes": {"availableModes": [{"id": "default", "name": "Default"}, {"id": "plan", "name": "Plan"}], "currentModeId": "default"}}});
    vec![("the answer to initialize", initialize_answer(CLAUDE)), ("the answer to session/new", session)]
}

/// The first two answers of a bridge, one of them changed: the Thread is up and its first message goes, or it ends in words and the window is told.
fn after_a_start_answer(which: usize, variant: &Value) -> Result<(), String> {
    let Ev::Agent(parsed) = event_of(variant.to_string(), false) else { return Ok(()) };
    let mut talk = Talk::new(Options { command: vec![CLAUDE.into()], prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
    let mut window = Window::default();
    talk.ev(Ev::Start);
    if which == 0 {
        talk.ev(Ev::Agent(parsed));
        window.take(&mut talk);
        if talk.exit.is_none() && talk.sent.last().is_some_and(|line| line["method"] == "session/new") {
            talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        }
    } else {
        talk.hears(initialize_answer(CLAUDE));
        talk.ev(Ev::Agent(parsed));
    }
    window.take(&mut talk);
    if talk.exit.is_some() || window.log.over {
        need(window.log.over, || "the Thread ended and the window was not told that it is over".to_string())?;
        let said_why = window.log.items.iter().any(|item| matches!(item, chat::Item::Note { bad: true, .. }));
        return need(said_why, || "the Thread is over and said nothing in words".to_string());
    }
    // A Thread that is not over has asked for its first message, or waits for what it asked (a session that was not made says so), and can be stopped.
    if talk.sent.last().is_some_and(|line| line["method"] == "session/prompt") {
        let turn = last_id(&talk);
        talk.says(chat::Input::Cancel);
        window.take(&mut talk);
        ends_turn(&mut talk, turn);
        window.take(&mut talk);
        need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
        need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
        return next_goes(&mut talk, &mut window);
    }
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))
}

#[test]
fn every_part_of_the_first_answers_of_a_bridge_of_the_wrong_kind_is_the_end_in_words_or_a_thread_that_is_up() {
    let mut matrix = Matrix::new("the first answers of a bridge");
    for (which, (label, message)) in start_answers().into_iter().enumerate() {
        let variants = confusions(label, &message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, |variant| after_a_start_answer(which, variant)));
    }
    matrix.end();
}
