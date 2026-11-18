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
use super::hostile_second::{OmpPlace, Place, Way, cells_in, one_frame_of_omp_in};
use super::hostile_third::{Window, need, next_goes};
use super::*;
use crate::acp::cli::event_of;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate::{thread_cpu_time, within};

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

// ---- what omp answers to what the window asked of it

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

/// A Thread of omp whose first turn is at work and that has asked omp for the file of a helper, for the card of its call.
fn helper_asked() -> OmpPlace {
    let mut place = OmpPlace::new();
    place.talk.says(chat::Input::ReadHelper { id: "Scout".into(), card: "tc1".into() });
    place.pump();
    place
}

/// The id that the bridge gave the last command of `kind` that it wrote to omp, or null for a Thread that wrote none.
fn id_of_command(place: &OmpPlace, kind: &str) -> Value {
    place.to_omp.iter().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok()).find(|sent| sent["type"] == kind).map_or(Value::Null, |sent| sent["id"].clone())
}

/// The file of a helper as `get_subagent_messages` answers it, and the same lines as the messages of a session (`get_messages`): a brief, an answer with its thinking and a call,
/// the result, a card of IRC (a line of the file that is no message), and the last answer.
fn helper_file() -> Value {
    let entries = json!([
        {"type": "session", "id": "s1", "version": 3},
        {"type": "message", "id": "e1", "message": {"role": "user", "content": "Look at the loaders"}},
        {"type": "message", "id": "e2", "message": {"role": "assistant", "content": [
            {"type": "thinking", "thinking": "Where are they?"},
            {"type": "text", "text": "I will read the loader."},
            {"type": "toolCall", "id": "c9", "name": "read", "arguments": {"path": "src/load.rs"}}
        ]}},
        {"type": "message", "id": "e3", "message": {"role": "toolResult", "toolCallId": "c9", "isError": false, "content": [{"type": "text", "text": "fn load() {}"}]}},
        {"type": "custom_message", "id": "e4", "customType": "irc:incoming", "content": "<irc>x</irc>", "display": true, "details": {"from": "main", "message": "check src/load.rs too"}},
        {"type": "message", "id": "e5", "message": {"role": "assistant", "content": [{"type": "text", "text": "The loader is in src/load.rs."}]}}
    ]);
    let messages: Vec<Value> = entries.as_array().expect("a list").iter().filter(|entry| entry["type"] == "message").map(|entry| entry["message"].clone()).collect();
    json!({"sessionFile": "/tmp/helper/scout.jsonl", "fromByte": 0, "nextByte": 4096, "reset": false, "entries": entries, "messages": messages})
}

/// An answer of omp: what it is, the Thread that asked for it, and the message as omp writes it.
type OmpAnswer = (&'static str, fn() -> OmpPlace, Value);

/// What omp can say that answers a question of the window, or that is said to a window that is signing in: each with the Thread that has asked, and the message as omp writes it.
fn answers_of_omp() -> Vec<OmpAnswer> {
    let answer = |place: fn() -> OmpPlace, command: &str, success: bool, body: Value| {
        let mut frame = json!({"type": "response", "id": id_of_command(&place(), command), "command": command, "success": success});
        frame[if success { "data" } else { "error" }] = body;
        frame
    };
    let providers = json!({"providers": [
        {"id": "anthropic", "name": "Anthropic (Claude Pro/Max)", "available": true, "authenticated": true},
        {"id": "github-copilot", "name": "GitHub Copilot", "available": true, "authenticated": false},
    ]});
    let earlier = json!({"messages": [
        {"role": "user", "content": "Fix the loader"},
        {"message": {"role": "assistant", "content": [{"type": "text", "text": "I will read it."}, {"type": "toolCall", "id": "c1", "name": "bash", "arguments": {"command": "ls"}}]}},
        {"role": "toolResult", "toolCallId": "c1", "isError": false, "content": "a.rs\nb.rs"},
        {"role": "assistant", "content": "Done."}
    ]});
    let page = json!({"type": "extension_ui_request", "id": "ui-login", "method": "open_url", "url": "https://claude.ai/oauth/authorize?code=true&client_id=x",
        "launchUrl": "http://127.0.0.1:9/x", "instructions": "Enter the code that the page gives"});
    vec![
        ("the providers that omp can sign in to", providers_asked, answer(providers_asked, "get_login_providers", true, providers)),
        ("the providers, refused", providers_asked, answer(providers_asked, "get_login_providers", false, json!("Unknown command: get_login_providers"))),
        ("the sign-in, done", signing_in, answer(signing_in, "login", true, json!({}))),
        ("the sign-in, failed", signing_in, answer(signing_in, "login", false, json!("The browser was closed"))),
        ("the page of the sign-in", signing_in, page),
        ("the file of a helper", helper_asked, answer(helper_asked, "get_subagent_messages", true, helper_file())),
        ("the file of a helper, refused", helper_asked, answer(helper_asked, "get_subagent_messages", false, json!("exceeded the transport limit"))),
        ("the earlier messages of a session", OmpPlace::new, answer(OmpPlace::new, "get_messages", true, earlier)),
    ]
}

#[test]
fn every_answer_of_omp_to_what_the_window_asked_with_each_of_its_parts_changed_leaves_a_thread_that_stops_ends_once_answers_once_and_goes_on() {
    let mut matrix = Matrix::new("omp answers");
    for (label, asked, frame) in answers_of_omp() {
        let variants = confusions(label, &frame, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, |variant| one_frame_of_omp_in(&asked, variant)));
    }
    matrix.end();
}

#[test]
fn an_answer_of_omp_as_long_as_it_can_be_is_read_in_the_time_of_a_message_and_leaves_the_thread_able_to_go_on() {
    use crate::acp::omp_rpc::MAX_RPC_LINE_BYTES;
    // The longest that omp's protocol lets an answer be is `MAX_RPC_LINE_BYTES`: of the file of a helper that is calls and what they printed, of one answer, and of the messages of a session.
    let calls: Vec<Value> = (0..8_000)
        .flat_map(|n| {
            let id = format!("call-{n}");
            [
                json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "toolCall", "id": id, "name": "read", "arguments": {"path": "a.rs"}}]}}),
                json!({"type": "message", "message": {"role": "toolResult", "toolCallId": id, "content": "ok"}}),
            ]
        })
        .collect();
    let long = "word ".repeat(380_000);
    let many: Vec<Value> = (0..60_000).map(|_| json!({"role": "user", "content": "x"})).collect();
    let answers = [
        ("the file of a helper of 8,000 calls", helper_asked as fn() -> OmpPlace, "get_subagent_messages", json!({"entries": calls})),
        ("the file of a helper of one long answer", helper_asked, "get_subagent_messages", json!({"entries": [{"type": "message", "message": {"role": "assistant", "content": long}}]})),
        ("the messages of a session, 60,000 of them", OmpPlace::new, "get_messages", json!({"messages": many})),
    ];
    for (what, asked, command, data) in answers {
        let frame = json!({"type": "response", "id": id_of_command(&asked(), command), "command": command, "success": true, "data": data});
        let size = frame.to_string().len();
        assert!((1 << 20..MAX_RPC_LINE_BYTES).contains(&size), "{what}: {size} bytes is not a long answer that is read");
        let began = thread_cpu_time();
        within(what, 3, || one_frame_of_omp_in(&asked, &frame)).unwrap_or_else(|why| panic!("{what}: {why}"));
        eprintln!("{what}: {size} bytes, {:?} of the CPU", thread_cpu_time().saturating_sub(began));
    }
}

// ---- what omp answers when the Thread is moved to another turn of its session

/// A Thread of omp (one that can be gone back in) whose first turn is over and that has asked to stand at a turn of its session: omp has been asked to move there, to say the
/// way that ends at that turn, and to say what state it is in.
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
fn move_answer(place: &OmpPlace, command: &str) -> Value {
    let data = match command {
        "navigate_tree" => json!({"cancelled": false, "editorText": "the words of the turn"}),
        "get_messages" => json!({"messages": [{"role": "user", "content": "first"}, {"role": "assistant", "content": [{"type": "text", "text": "Done."}]}]}),
        _ => json!({"sessionId": "s1", "model": {"provider": "anthropic", "id": "claude-sonnet-4-5"}, "thinkingLevel": "high", "isStreaming": false}),
    };
    json!({"type": "response", "id": id_of_command(place, command), "command": command, "success": true, "data": data})
}

/// omp answers the three things that a move asks, one of the answers being `variant`: the Thread is moved or says why not, is not left at work or over, and the next message goes.
/// An answer that the bridge cannot read is none, and a session that is asked for and not given is let go of when the Thread has waited for it (`SESSION_WITHIN`), in words.
fn one_answer_to_a_move(command: &str, variant: &Value) -> Result<(), String> {
    let mut place = going_to_a_turn();
    let mut window = Window::default();
    for asked in MOVE {
        let frame = if asked == command { variant.clone() } else { move_answer(&place, asked) };
        place.hears(&frame.to_string());
    }
    window.take(&mut place.talk);
    place.talk.later(crate::acp::engine::SESSION_WITHIN + Duration::from_secs(10));
    place.talk.ev(Ev::Tick);
    window.take(&mut place.talk);
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    need(window.log.working.is_none(), || "the Thread says it works after a move".to_string())?;
    next_goes(&mut place.talk, &mut window)
}

#[test]
fn every_part_of_what_omp_answers_to_a_move_to_a_turn_of_the_wrong_kind_leaves_a_thread_that_is_moved_or_says_why_not_and_goes_on() {
    let place = going_to_a_turn();
    let refused = |command: &str, why: &str| json!({"type": "response", "id": id_of_command(&place, command), "command": command, "success": false, "error": why});
    let cells = [
        ("the move", "navigate_tree", move_answer(&place, "navigate_tree")),
        ("the move, cancelled", "navigate_tree", {
            let mut cancelled = move_answer(&place, "navigate_tree");
            cancelled["data"] = json!({"cancelled": true});
            cancelled
        }),
        ("the move, refused", "navigate_tree", refused("navigate_tree", "Entry u4 not found")),
        ("the way", "get_messages", move_answer(&place, "get_messages")),
        ("the way, refused", "get_messages", refused("get_messages", "exceeded the transport limit")),
        ("the state", "get_state", move_answer(&place, "get_state")),
        ("the state, refused", "get_state", refused("get_state", "no state")),
    ];
    let mut matrix = Matrix::new("omp answers to a move");
    for (label, command, frame) in cells {
        let variants = confusions(label, &frame, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, |variant| one_answer_to_a_move(command, variant)));
    }
    matrix.end();
}

#[test]
fn a_move_to_a_turn_that_omp_answers_as_it_should_ends_in_a_thread_of_the_new_place_and_one_that_it_refuses_in_a_line() {
    // The cells above change one part of these answers: that they do what is said here is what makes them cells of the code that reads them.
    let mut place = going_to_a_turn();
    for command in MOVE {
        assert!(!id_of_command(&place, command).is_null(), "{command} was not asked of omp: {:?}", place.to_omp);
    }
    let _ = place.talk.heard();
    for asked in MOVE {
        let frame = move_answer(&place, asked);
        place.hears(&frame.to_string());
    }
    let told = format!("{:?}", place.talk.heard());
    assert!(told.contains("Reset") && told.contains("Done."), "the Thread is told the way to the new place: {told}");
    let mut place = going_to_a_turn();
    let _ = place.talk.heard();
    let refusal = json!({"type": "response", "id": id_of_command(&place, "navigate_tree"), "command": "navigate_tree", "success": false, "error": "Entry u4 not found"});
    place.hears(&refusal.to_string());
    for asked in &MOVE[1..] {
        let frame = move_answer(&place, asked);
        place.hears(&frame.to_string());
    }
    let told = format!("{:?}", place.talk.heard());
    assert!(told.contains("Entry u4 not found") && !told.contains("Reset"), "the Thread says why not and stays as it was: {told}");
}

// ---- a real program on Windows: the cells that the third pass runs with `sh` (`hostile_third_pipes`, which is Unix only)

/// The pipes of a program that `cmd` runs, which gives a file to them as it is (`type`): a line of ten megabytes with a child of the program holding the pipes after it, a flood of
/// error lines before an answer, and more messages than the engine takes at once. What is said ends its lines the way a Windows program does, with a return and a line feed.
/// No agent is run: the program is the command interpreter and the words are a file that the test made.
#[cfg(windows)]
mod real_programs {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use crate::testkit::{slack_below, slack_for};
    use std::sync::Arc;

    /// What the engine's channel was given by the program, as tallies: the order of the messages, how many lines of error talk and how long they were, and the end.
    #[derive(Debug, Default)]
    struct Heard {
        order: Vec<String>,
        notices: usize,
        logs: usize,
        log_bytes: usize,
        waiting_when_slow: usize,
        took: Duration,
        gone: Option<Option<i32>>,
    }

    fn note(heard: &mut Heard, event: Ev) {
        match event {
            Ev::Agent(Message::Notice { method, .. }) => {
                heard.notices += 1;
                if heard.notices <= 2 {
                    heard.order.push(format!("notice {method}"));
                }
            }
            Ev::Agent(Message::Response { id, .. }) => heard.order.push(format!("response {id}")),
            Ev::Agent(Message::Request { id, method, .. }) => heard.order.push(format!("request {id} {method}")),
            Ev::Noise(_) => heard.order.push("noise".into()),
            Ev::Log(text) => {
                heard.logs += 1;
                heard.log_bytes += text.len();
            }
            // What the engine looks at under the agent is its own, and no part of what the program said.
            _ => {}
        }
    }

    /// Starts `command` in `cwd` as the Thread starts its agent (the real readers and the real queue) and takes what it says up as the engine does, after `sleeps` where the
    /// engine is slow to begin: the events that waited for it then are counted before they are taken.
    fn heard_from(command: &[&str], cwd: &Path, sleeps: Duration) -> Result<Heard, String> {
        let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let agent = cli::start_agent(&command, cwd, &tx, &backlog).map_err(|error| format!("the program did not start: {error}"))?;
        let began = std::time::Instant::now();
        let within = slack_for(Duration::from_secs(90));
        let mut heard = Heard::default();
        if !sleeps.is_zero() {
            std::thread::sleep(sleeps);
            let waiting: Vec<Ev> = rx.try_iter().collect();
            heard.waiting_when_slow = waiting.len();
            for event in waiting {
                backlog.taken(&event);
                note(&mut heard, event);
            }
        }
        loop {
            match rx.recv_timeout(within) {
                Ok(Ev::Gone(code)) => {
                    heard.gone = Some(code);
                    break;
                }
                Ok(event) => {
                    backlog.taken(&event);
                    note(&mut heard, event);
                }
                Err(_) => return Err(format!("the program said no more in {within:?}: {heard:?}")),
            }
        }
        heard.took = began.elapsed();
        // Let go of as the engine lets go of an agent: the input is closed, and what is left of its group is asked to end.
        let cli::Agent { pid, to, .. } = agent;
        drop(to);
        let _ = crate::os_process::terminate_group(pid);
        Ok(heard)
    }

    /// A folder with the file `name` in it, made of `text`: the program is run in the folder, so that its words have no path in them (a folder of a person may have a blank in its name).
    fn with_file<'a>(scratch: &'a Scratch, name: &str, text: &str) -> &'a Path {
        let folder = scratch.create();
        std::fs::write(folder.join(name), text).expect("a file of words");
        folder
    }

    const ANSWER: &str = "{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":{}}\r\n";

    /// A line of ten megabytes in one message, and the answer after it.
    fn long_line_and_answer() -> String {
        format!("{{\"jsonrpc\":\"2.0\",\"method\":\"x/pad\",\"params\":{{\"pad\":\"{}\"}}}}\r\n{ANSWER}", "a".repeat(10 << 20))
    }

    #[test]
    fn a_real_program_that_writes_a_line_of_ten_megabytes_is_heard_and_what_it_says_next_comes_after_it() {
        let scratch = Scratch::new("hostile-fourth-line");
        let folder = with_file(&scratch, "said.txt", &long_line_and_answer());
        let heard = heard_from(&["cmd", "/c", "type said.txt"], folder, Duration::ZERO).expect("the program is heard");
        eprintln!("MEASURE real program | one line of 10 MiB, then an answer | {} ms of wall clock", heard.took.as_millis());
        assert_eq!(heard.order, ["notice x/pad", "response 9"], "{heard:?}");
        assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
        assert!(heard.took < slack_for(Duration::from_secs(20)), "{:?}", heard.took);
    }

    #[test]
    fn a_real_program_that_floods_its_error_pipe_does_not_hold_back_what_it_says_on_its_output() {
        let scratch = Scratch::new("hostile-fourth-flood");
        let folder = with_file(&scratch, "error.txt", &"the provider says: rate limited, retrying in a moment\r\n".repeat(400_000));
        std::fs::write(folder.join("said.txt"), ANSWER).expect("a file of words");
        let heard = heard_from(&["cmd", "/c", "type error.txt 1>&2 & type said.txt"], folder, Duration::ZERO).expect("the program is heard");
        eprintln!("MEASURE real program | 21 MB of error lines, then an answer | {} ms of wall clock, {} lines of talk, {} bytes", heard.took.as_millis(), heard.logs, heard.log_bytes);
        assert_eq!(heard.order, ["response 9"], "the answer is the only message: {heard:?}");
        assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
        assert!(heard.log_bytes > 15 << 20, "the talk is heard, line by line: {heard:?}");
        assert!(heard.took < slack_for(Duration::from_secs(45)), "{:?}", heard.took);
    }

    #[test]
    fn a_real_program_that_says_more_than_the_engine_reads_is_held_to_the_queue_and_loses_nothing() {
        // 400,000 messages of 45 bytes and an answer: the queue holds 16 MiB at about 200 bytes an event. The engine is slow to begin.
        let scratch = Scratch::new("hostile-fourth-many");
        let said = format!("{}{ANSWER}", "{\"jsonrpc\":\"2.0\",\"method\":\"n/n\",\"params\":{}}\r\n".repeat(400_000));
        let folder = with_file(&scratch, "said.txt", &said);
        let heard = heard_from(&["cmd", "/c", "type said.txt"], folder, Duration::from_millis(1500)).expect("the program is heard");
        eprintln!("MEASURE real program | 400,000 notices to an engine that sleeps 1.5 s | {} events waited, {} ms of wall clock", heard.waiting_when_slow, heard.took.as_millis());
        assert_eq!(heard.notices, 400_000, "nothing is lost: {heard:?}");
        assert_eq!(heard.order.last().map(String::as_str), Some("response 9"), "{heard:?}");
        assert!(heard.waiting_when_slow * 128 < cli::MOST_QUEUED + (1 << 20), "{} events waited for the engine, of 16 MiB", heard.waiting_when_slow);
    }

    #[test]
    fn a_real_program_that_leaves_a_child_on_its_pipes_after_a_line_of_ten_megabytes_is_heard_whole_and_gone_within_moments() {
        // The child (`ping` for thirty seconds) holds the pipes that the program was given, says its own lines, and is not waited for after the line and the answer: a line of ten
        // megabytes takes the quiet that the readers are given where the machine is busy, so the bound is far from a quiet machine's time and the child holds the pipes far beyond it.
        let scratch = Scratch::new("hostile-fourth-held");
        let folder = with_file(&scratch, "said.txt", &long_line_and_answer());
        let heard = heard_from(&["cmd", "/c", "start /b ping -n 31 127.0.0.1 > nul & type said.txt"], folder, Duration::ZERO).expect("the program is heard");
        eprintln!("MEASURE real program | one line of 10 MiB, an answer, a child on the pipes | {} ms of wall clock", heard.took.as_millis());
        assert_eq!(heard.order.first().map(String::as_str), Some("notice x/pad"), "{heard:?}");
        assert!(heard.order.iter().any(|said| said == "response 9"), "{heard:?}");
        assert_eq!(heard.gone, Some(Some(0)), "{heard:?}");
        assert!(heard.took < slack_below(Duration::from_secs(20), Duration::from_secs(30)), "the end of the program was waited for for {:?}, and the child held the pipes for about thirty seconds", heard.took);
    }
}

// ---- the seed of the audit: the most parts that one message is made of

#[test]
fn a_line_of_twelve_megabytes_of_open_brackets_is_refused_in_words_and_the_line_after_it_is_still_read() {
    use crate::acp::cli::{MOST_MESSAGE, each_line};
    let after = notice(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "after"}})).to_string();
    let mut bytes = vec![b'['; 12 << 20];
    bytes.push(b'\n');
    bytes.extend_from_slice(after.as_bytes());
    bytes.push(b'\n');
    let events = within("a line of 12 MB of [", 2, || {
        let mut events = Vec::new();
        each_line(std::io::Cursor::new(&bytes), MOST_MESSAGE, |line, long| {
            events.push(event_of(line, long));
            true
        });
        events
    });
    assert_eq!(events.len(), 2, "{events:?}");
    match &events[0] {
        Ev::Noise(text) => assert!(text.contains("a message of more than 262144 parts, it is not read"), "the talk says why it is no message, with the number: {text}"),
        other => panic!("a line that is no message is talk: {other:?}"),
    }
    assert!(
        matches!(&events[1], Ev::Agent(Message::Notice { method, params }) if method == "session/update" && params["update"]["content"]["text"] == "after"),
        "the line after it is read as it is: {:?}",
        events[1]
    );
}

#[test]
fn the_answers_of_omp_reach_what_they_are_for_before_any_part_of_them_is_changed() {
    // Each cell above changes one part of a message that does what is said here, so that a cell is about the code that reads the answer and not about a frame that is let go of.
    let wanted = [
        ("the providers that omp can sign in to", "LoginProviders"),
        ("the sign-in, done", "Signed in to Anthropic."),
        ("the sign-in, failed", "Signing in to Anthropic failed: The browser was closed"),
        ("the page of the sign-in", "OpenUrl { url: \"https://claude.ai/oauth/authorize?code=true&client_id=x\" }"),
        ("the file of a helper", "The loader is in src/load.rs."),
        ("the file of a helper, refused", "it is over the 1 MiB that omp sends in one answer"),
        ("the earlier messages of a session", "Done."),
    ];
    for (label, asked, frame) in answers_of_omp() {
        let Some((_, words)) = wanted.iter().find(|(what, _)| *what == label) else { continue };
        let mut place = asked();
        place.talk.heard();
        place.hears(&frame.to_string());
        let told = format!("{:?}", place.talk.heard());
        assert!(told.contains(words), "{label}: {words} is not in {told}");
    }
}

#[test]
fn the_answers_of_omp_are_for_the_questions_that_the_threads_asked() {
    // The frames above are the answers to the question of the Thread that is made for them: an id that is not found would make each cell a frame that nobody asked for.
    for (command, asked) in [("get_login_providers", providers_asked as fn() -> OmpPlace), ("login", signing_in), ("get_subagent_messages", helper_asked)] {
        let (first, second) = (id_of_command(&asked(), command), id_of_command(&asked(), command));
        assert!(!first.is_null(), "{command}: the Thread wrote no such command");
        assert_eq!(first, second, "{command}: the Thread asks with an id that is the same each time it is made");
    }
}
