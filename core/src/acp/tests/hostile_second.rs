//! The second pass of the audit `night_wire_hostile_agent` (2026-11-14): what the engine does with the messages that came after the first pass.
//!
//! The first pass (`hostile.rs`, `hostile_bounds.rs`, `hostile_results.rs`, `src/acp/fuzz.rs`) drove the kinds of message that there were with the
//! wrong shapes that someone thought of, and the BYTES of a line, the parser and the bridge of omp with a fuzz. Nothing drove the ENGINE with a
//! valid message whose parts are of the wrong kind. This does: every kind of notice and request that an agent can send today (the ones that came
//! since too: the queue, the goal, the compaction, `plan_removed`, the facts that omp's bridge tells, `$/cancel_request`, the calls of
//! Cursor's `cursor/*`), with each part of it, in turn, taken out or put right by something of another kind, a number past what fits or a word that
//! is a long run of letters. The recorded handshakes of every agent are played with the same done to each of their lines.
//!
//! What every cell holds to (the first pass's rules): no panic, the Thread goes on (the turn that is at work can be stopped and ended, a new prompt
//! goes), the window is told an end once, a request of the agent is answered once and not twice, and no more time goes by than a message is worth.
//! The cells are `Matrix` cells: a run with `--nocapture` prints the table. A cell runs one in `STRIDE` of its variants, from a place that is the
//! message's own; `CURSIO_HOSTILE_ALL=1` in the environment of a run runs them all.

use super::cassette::{Cassette, wire_names};
use super::hostile::{answers_to, ends_turn};
use super::*;
use crate::acp::cli::event_of;
use crate::acp::omp_rpc::{OmpRpcBridge, parse_stdout_frame};
use crate::acp::wire::Message;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate::within;

// ---- what a message may do

/// A folder of its own for each Thread of these tests. A Thread keeps the messages that wait under a key that has its folder and its session in it
/// (`Engine::queue_keys`), in a place that every test of a process shares, and a Thread that is resumed reads back what an earlier Thread of the same
/// folder and session left there: the cells of these tests leave messages that wait, and the tests of `loaded_history` and `stop_marker_replay`, which
/// resume the same session in the folder of `chatty`, would read them as their own.
fn own_folder() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    std::path::PathBuf::from(format!("/work/hostile-second-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

/// A Thread of an agent whose first turn is at work, in a folder of its own.
pub(super) fn at_work() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
    talk.up();
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    talk.heard();
    talk
}

/// Where the Thread is when the message comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The first turn is at work.
    AtWork,
    /// The first turn ended, and the Thread waits for the person.
    AtRest,
    /// A session that was asked for is being loaded: the agent tells its history, and has not said that it is done.
    Replaying,
}

/// How the Thread comes out of it: the person presses Stop (or, at rest and when the session is loaded, goes on), or the agent goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Stop,
    Gone,
}

/// What a window keeps of what it is told, and how many ends of a turn it was told.
#[derive(Default)]
struct Window {
    log: chat::ChatLog,
    ends: usize,
}

impl Window {
    fn take(&mut self, talk: &mut Talk) {
        for event in talk.heard() {
            self.ends += usize::from(matches!(event, chat::Event::Done { .. }));
            self.log.apply(event);
        }
    }
}

fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(words()) }
}

/// The id of the request that a message is, none for a notice.
fn request_of(message: &Value) -> Option<Value> {
    message.get("method")?;
    message.get("id").filter(|id| !id.is_null()).cloned()
}

/// A Thread that was asked to load a session, whose agent has said what it can do and has not yet said it is done: the request is the last
/// thing that was sent.
fn replaying() -> (Talk, u64) {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), cwd: own_folder(), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    let load = last_id(&talk);
    talk.heard();
    (talk, load)
}

/// The message goes to a Thread in `place`, and the Thread comes out of it `way`: the cell of the matrix for one message.
fn one(message: &Value, place: Place, way: Way) -> Result<(), String> {
    one_in(&|| match place {
        Place::Replaying => replaying(),
        _ => (at_work(), 0),
    }, message, place, way)
}

/// `one` for a Thread that `make` brings up (with the id of its `session/load` where it is one that loads): an agent that has a card of its own, or one that says more in `initialize`.
pub(super) fn one_in(make: &dyn Fn() -> (Talk, u64), message: &Value, place: Place, way: Way) -> Result<(), String> {
    // A line that is no message is the process layer's (`event_of` says noise); what is given to the engine is a message.
    let Ev::Agent(parsed) = event_of(message.to_string(), false) else { return Ok(()) };
    let (mut talk, load) = make();
    let mut window = Window::default();
    if place == Place::AtRest {
        ends_turn(&mut talk, 3);
        window.take(&mut talk);
    }
    let request = request_of(message);
    talk.ev(Ev::Agent(parsed));
    window.take(&mut talk);
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))?;
    if let Some(id) = &request {
        need(answers_to(&talk, id) <= 1, || format!("the request was answered {} times", answers_to(&talk, id)))?;
    }
    if way == Way::Gone {
        talk.ev(Ev::Gone(Some(1)));
        window.take(&mut talk);
        need(talk.exit.is_some(), || "the agent went and the Thread did not end".to_string())?;
        need(window.log.over, || "the agent went and the window was not told that it is over".to_string())?;
        need(window.log.working.is_none(), || "the agent went and the Thread still says it works".to_string())?;
        let said_why = window.log.items.iter().any(|item| matches!(item, chat::Item::Note { bad: true, .. }));
        need(said_why, || "the agent went and the Thread did not say so in words".to_string())?;
        if let Some(id) = &request {
            need(answers_to(&talk, id) <= 1, || format!("the request was answered {} times after the agent went", answers_to(&talk, id)))?;
        }
        return Ok(());
    }
    match place {
        Place::AtWork => {
            talk.says(chat::Input::Cancel);
            window.take(&mut talk);
            need(cancels(&talk) <= 1, || format!("Stop sent {} cancels", cancels(&talk)))?;
            ends_turn(&mut talk, 3);
            window.take(&mut talk);
            need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
            need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
            need(talk.asks_is_empty(), || "an ask is left standing after Stop and the end of the turn".to_string())?;
            if let Some(id) = &request {
                need(answers_to(&talk, id) == 1, || format!("the request was answered {} times", answers_to(&talk, id)))?;
            }
        }
        Place::AtRest => {}
        Place::Replaying => {
            talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
            window.take(&mut talk);
            need(talk.exit.is_none(), || format!("the Thread ended with {:?} when the session was loaded", talk.exit))?;
        }
    }
    need(!window.log.over, || "the Thread says it is over".to_string())?;
    if talk.asks_is_empty() {
        let sent = talk.sent.len();
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        // An agent that says it compacts its context holds what is said until it says it is done, or for five minutes (`SELF_COMPACTION_WITHIN`): that is
        // how the Thread is made, and a message that goes after the time is not stuck.
        for _ in 0..7 {
            if talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt") {
                break;
            }
            talk.later(Duration::from_secs(60));
            talk.ev(Ev::Tick);
        }
        window.take(&mut talk);
        let went = |talk: &Talk| talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt" && line["params"]["prompt"][0]["text"] == "next");
        if !went(&talk) {
            // An agent that says it holds messages for itself (`queue_update`) has the Thread put the person's behind them, as a waiting row, and the
            // Thread sends the ones that it mirrors as it sends its own when it comes to them. What is asked of it here is that the row is there and
            // that its `Send now` is the way out: the person is never left with a message that cannot be sent. The turn that the press asks to stop is
            // ended by the agent, as an agent ends a turn that it was asked to cancel.
            let waiting = window.log.items.iter().filter(|item| matches!(item, chat::Item::User { queued: true, .. }));
            let at = waiting.enumerate().find(|(_, item)| matches!(item, chat::Item::User { text, .. } if text == "next")).map(|(at, _)| at);
            let Some(at) = at else {
                return Err(format!("a new message did not go in seven minutes and is no waiting row: sent {:?}", talk.sent[sent..].iter().map(|line| line.to_string()).collect::<Vec<_>>()));
            };
            talk.says(chat::Input::SendNow { at, text: "next".into() });
            if !went(&talk) {
                // The last prompt that went is the turn at work: its end is answered under its id.
                let turn = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64());
                let Some(turn) = turn else {
                    return Err(format!("`Send now` sent nothing and no turn is at work: sent {:?}", talk.sent[sent..].iter().map(|line| line.to_string()).collect::<Vec<_>>()));
                };
                ends_turn(&mut talk, turn);
            }
            need(went(&talk), || format!("`Send now` on the waiting row sent nothing: sent {:?}", talk.sent[sent..].iter().map(|line| line.to_string()).collect::<Vec<_>>()))?;
        }
    }
    need(talk.exit.is_none(), || format!("the Thread ended with {:?}", talk.exit))
}


/// The cells of one corpus in one place: a cell for each message, which runs its variants and fails with the first that went wrong.
fn cells(row: &str, corpus: &[(&str, Value)], place: Place, way: Way) {
    cells_in(row, corpus, place, way, &|| match place {
        Place::Replaying => replaying(),
        _ => (at_work(), 0),
    });
}

/// `cells` for Threads that `make` brings up.
pub(super) fn cells_in(row: &str, corpus: &[(&str, Value)], place: Place, way: Way, make: &dyn Fn() -> (Talk, u64)) {
    let mut matrix = Matrix::new(row);
    for (label, message) in corpus {
        let variants = confusions(label, message, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label} [{place:?}, {way:?}], {} variants", variants.len()), size, || judged(&variants, |variant| one_in(make, variant, place, way)));
    }
    matrix.end();
}

// ---- the corpus: every kind of message of an agent, valid

fn words(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

fn notice(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// Every kind of `session/update`, each as an agent says it with all its parts.
fn updates() -> Vec<(&'static str, Value)> {
    let updates = vec![
        ("said", json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": words("Hello **there**")})),
        ("said an image", json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png", "uri": "file:///w/a.png"}})),
        ("said audio", json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "audio", "data": "AAAA", "mimeType": "audio/wav"}})),
        ("said a link", json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "resource_link", "uri": "file:///w/a.txt", "name": "a.txt", "mimeType": "text/plain"}})),
        ("said a resource", json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "resource", "resource": {"uri": "file:///w/a.txt", "text": "body", "mimeType": "text/plain"}}})),
        ("thought", json!({"sessionUpdate": "agent_thought_chunk", "content": words("thinking")})),
        ("summary", json!({"sessionUpdate": "compaction_summary_chunk", "compactionId": "c1", "content": words("the summary")})),
        ("user", json!({"sessionUpdate": "user_message_chunk", "messageId": "u1", "content": words("asked")})),
        (
            "tool begins",
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run ls", "kind": "execute", "status": "in_progress",
                "rawInput": {"command": "ls -la", "cwd": "/w"}, "locations": [{"path": "/w/a.rs", "line": 3}],
                "_meta": {"claudeCode": {"toolName": "Bash"}}, "parentToolCallId": "t0"}),
        ),
        (
            "tool edits",
            json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Edit a.rs", "kind": "edit", "status": "pending",
                "content": [{"type": "diff", "path": "/w/a.rs", "oldText": "a\nb\n", "newText": "a\nB\nc\n"}]}),
        ),
        (
            "tool ends",
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
                "content": [{"type": "content", "content": words("line 1\nline 2")}],
                "rawOutput": {"output": "ok", "exit_code": 0, "exitCode": 0},
                "_meta": {"claudeCode": {"toolName": "Bash", "toolResponse": {"stdout": "x", "stderr": "", "exit_code": 0}}}}),
        ),
        (
            "tool shows a terminal",
            json!({"sessionUpdate": "tool_call", "toolCallId": "t3", "title": "Run", "kind": "execute", "status": "in_progress",
                "content": [{"type": "terminal", "terminalId": "term-1"}]}),
        ),
        ("tool fails", json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed", "rawOutput": {"error": "boom"}})),
        (
            "plan",
            json!({"sessionUpdate": "plan", "planId": "p1",
                "entries": [{"content": "one", "status": "in_progress", "priority": "high"}, {"content": "two", "status": "pending", "priority": "low"}]}),
        ),
        ("plan removed", json!({"sessionUpdate": "plan_removed", "planId": "p1"})),
        (
            "usage",
            json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000, "cost": {"amount": 0.02, "currency": "USD"},
                "_meta": {"model": "m", "_claude/rateLimit": {"status": "allowed_warning", "resetsAt": 1900000000, "rateLimitType": "five_hour", "utilization": 0.9}}}),
        ),
        ("task done", json!({"sessionUpdate": "task_done", "used": 5, "size": 10})),
        ("info", json!({"sessionUpdate": "session_info_update", "title": "A title", "updatedAt": "2026-11-14T10:00:00Z", "usage": {"inputTokens": 1, "outputTokens": 2, "totalTokens": 3}})),
        ("commands", json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "init", "description": "make it", "input": {"hint": "path"}}]})),
        ("mode", json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"})),
        ("options", json!({"sessionUpdate": "config_option_update", "configOptions": omps_options()["configOptions"].clone()})),
        ("compacts", json!({"sessionUpdate": "compaction_update", "status": "in_progress", "reason": "threshold"})),
        ("compacted", json!({"sessionUpdate": "compaction_update", "status": "completed", "tokensBefore": 150000, "tokensAfter": 20000, "summary": "s"})),
        ("compaction failed", json!({"sessionUpdate": "compaction_update", "status": "failed", "error": {"message": "no"}})),
        ("notice", json!({"sessionUpdate": "notice", "message": "head", "description": "details", "level": "warning"})),
        ("open url", json!({"sessionUpdate": "open_url", "url": "https://example.com/a"})),
        ("editor text", json!({"sessionUpdate": "set_editor_text", "text": "hello"})),
        ("queue", json!({"sessionUpdate": "queue_update", "steering": ["a"], "followUp": ["b", "c"]})),
        ("goal", json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active", "tokenBudget": 1000, "tokensUsed": 5}})),
        ("subagent spawned", json!({"sessionUpdate": "subagent_spawned", "subagentId": "sa1", "title": "check", "subagentType": "explore", "parentToolCallId": "t1"})),
        ("subagent state", json!({"sessionUpdate": "subagent_state_update", "subagentId": "sa1", "status": "completed", "summary": "done\nmore"})),
        ("async spawned", json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": "a1", "description": "d"})),
        ("model facts", json!({"sessionUpdate": "omp_model_facts", "models": [{"value": "p/m", "provider": "p", "id": "m", "name": "M", "intelligence": 61.0}]})),
        ("stats facts", json!({"sessionUpdate": "omp_stats_facts", "served": [["p/m", 3]], "refused": [["edit", 1]]})),
        ("replay failed", json!({"sessionUpdate": "omp_replay_failed", "why": "no file"})),
        ("tree", json!({"sessionUpdate": "omp_tree", "turns": [{"id": "e1", "text": "ask", "onPath": true}], "complete": true, "error": "x"})),
    ];
    updates.into_iter().map(|(label, update)| (label, notice(update))).collect()
}

/// Every kind of request and of other notice that an agent can send.
fn others() -> Vec<(&'static str, Value)> {
    vec![
        ("permission", permission_request(81, "t1", &ALLOW_OR_NOT)),
        (
            "permission with a call",
            request(
                82,
                "session/request_permission",
                json!({"sessionId": "s1", "toolCall": {"toolCallId": "t1", "title": "Run rm", "kind": "execute", "rawInput": {"command": "rm -rf x"},
                    "content": [{"type": "diff", "path": "/w/a", "oldText": "a", "newText": "b"}], "locations": [{"path": "/w/a"}]},
                    "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}, {"optionId": "deny", "name": "Deny", "kind": "reject_once"}]}),
            ),
        ),
        (
            "a permission with the id of the tool's card",
            json!({"jsonrpc": "2.0", "id": "cursio-ask-0", "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": {"toolCallId": "t1"},
                "options": [{"optionId": "once", "name": "Allow once", "kind": "allow_once"}, {"optionId": "no", "name": "Reject", "kind": "reject_once"}]}}),
        ),
        ("a form", request(83, "elicitation/create", json!({"mode": "form", "sessionId": "s1", "message": "Which?", "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": ["a", "b"]}}}}))),
        ("a link", request(84, "elicitation/create", json!({"mode": "url", "sessionId": "s1", "elicitationId": "e-1", "message": "Sign in", "url": "https://github.com/login/device?code=AB-12"}))),
        ("cursor asks", cursor_asks(85, two_questions())),
        ("cursor plan", request(86, "cursor/create_plan", json!({"toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change", "todos": [{"id": "1", "content": "one", "status": "pending"}]}))),
        ("cursor todos", json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": [{"id": "1", "content": "one", "status": "in_progress"}], "merge": false}})),
        ("cursor task", request(87, "cursor/task", json!({"toolCallId": "k1", "description": "look", "subagentType": "explore", "durationMs": 1200}))),
        ("cursor image", request(88, "cursor/generate_image", json!({"toolCallId": "g1", "description": "a cat", "filePath": "/w/cat.png"}))),
        ("cancel a request", json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 81}})),
        ("terminal create", request(89, "terminal/create", json!({"sessionId": "s1", "command": "true", "args": ["a"], "env": [{"name": "A", "value": "b"}], "cwd": "/tmp", "outputByteLimit": 100}))),
        ("terminal output", request(90, "terminal/output", json!({"sessionId": "s1", "terminalId": "term-1"}))),
        ("terminal wait", request(91, "terminal/wait_for_exit", json!({"sessionId": "s1", "terminalId": "term-1"}))),
        ("terminal kill", request(92, "terminal/kill", json!({"sessionId": "s1", "terminalId": "term-1"}))),
        ("terminal release", request(93, "terminal/release", json!({"sessionId": "s1", "terminalId": "term-1"}))),
        ("read a file", request(94, "fs/read_text_file", json!({"sessionId": "s1", "path": "/w/a.rs", "line": 1, "limit": 10}))),
        ("write a file", request(95, "fs/write_text_file", json!({"sessionId": "s1", "path": "/w/a.rs", "content": "x"}))),
        ("a method nobody knows", request(96, "x/unknown", json!({"a": [1, 2]}))),
    ]
}

// ---- the engine: every part of every message, a Thread in each place, each way out

#[test]
fn every_part_of_every_update_of_the_wrong_kind_leaves_the_thread_at_work_stoppable_and_not_stuck() {
    cells("updates at work, Stop", &updates(), Place::AtWork, Way::Stop);
}

#[test]
fn every_part_of_every_update_of_the_wrong_kind_leaves_the_thread_at_rest_able_to_go_on() {
    cells("updates at rest, Stop", &updates(), Place::AtRest, Way::Stop);
}

#[test]
fn every_part_of_every_update_of_the_wrong_kind_leaves_the_session_that_is_loaded_able_to_go_on() {
    cells("updates while a session loads", &updates(), Place::Replaying, Way::Stop);
}

#[test]
fn every_part_of_every_update_of_the_wrong_kind_leaves_a_thread_whose_agent_goes_over_in_words() {
    cells("updates at work, the agent goes", &updates(), Place::AtWork, Way::Gone);
}

#[test]
fn every_part_of_every_request_of_the_wrong_kind_is_answered_once_and_leaves_the_thread_stoppable() {
    cells("requests at work, Stop", &others(), Place::AtWork, Way::Stop);
}

#[test]
fn every_part_of_every_request_of_the_wrong_kind_leaves_the_thread_at_rest_able_to_go_on() {
    cells("requests at rest, Stop", &others(), Place::AtRest, Way::Stop);
}

#[test]
fn every_part_of_every_request_of_the_wrong_kind_leaves_the_session_that_is_loaded_able_to_go_on() {
    cells("requests while a session loads", &others(), Place::Replaying, Way::Stop);
}

#[test]
fn every_part_of_every_request_of_the_wrong_kind_leaves_a_thread_whose_agent_goes_over_in_words() {
    cells("requests at work, the agent goes", &others(), Place::AtWork, Way::Gone);
}

// ---- the recorded wires: a part of a line of each, changed

/// What a Thread is that has played a wire whose line was changed: it ended in words, or it can be written to, or the message that it is given
/// is held (a turn is at work). It is never a Thread that took the message and said nothing.
fn after_the_wire(talk: &mut Talk) -> Result<(), String> {
    for _ in 0..4 {
        talk.later(Duration::from_secs(60));
        talk.ev(Ev::Tick);
    }
    let mut window = Window::default();
    window.take(talk);
    if talk.exit.is_some() {
        return Ok(());
    }
    let sent = talk.sent.len();
    talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
    window.take(talk);
    let went = talk.sent[sent..].iter().any(|line| line["method"] == "session/prompt");
    let held = window.log.items.iter().any(|item| matches!(item, chat::Item::User { text, .. } if text == "next"));
    need(went || held || window.log.working.is_some() || window.log.over, || format!("a message was given and nothing was said or sent: {:?}", talk.sent[sent..].iter().map(|line| line.to_string()).collect::<Vec<_>>()))
}

/// The cell of one line of a wire: every change of a part of it, each played whole.
fn wire_cells(name: &str) {
    wire_cells_of(name, 0, 1);
}

/// Whether the reply that is the `reply`-th of its wire (from 0) is the lot of `shard` of `shards`: the replies are dealt out one by one, so that the long lines and the short ones are spread
/// over the shards and each has about the same to play.
fn is_of_shard(reply: usize, shard: usize, shards: usize) -> bool {
    reply % shards == shard
}

/// The cells of the lines of a wire that are `shard`'s of `shards`. A wire of many long replies is several tests that each end in a part of the time: the one of omp's own protocol (28
/// replies, 96 KB) was still running after a minute in a run of four thousand tests (b4833).
fn wire_cells_of(name: &str, shard: usize, shards: usize) {
    let wire = Cassette::load(name);
    let mut matrix = Matrix::new(&if shards == 1 { format!("wire {name}") } else { format!("wire {name}, part {} of {shards}", shard + 1) });
    let mut replies = 0;
    for (at, line) in wire.lines.iter().enumerate() {
        if line.d != '<' {
            continue;
        }
        let ours = is_of_shard(replies, shard, shards);
        replies += 1;
        if !ours {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line.text) else { continue };
        let label = format!("line {}", line.at);
        let variants = confusions(&label, &message, 40);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0) + line.text.len() as u64;
        matrix.cell_costing(&format!("{label}, {} variants", variants.len()), size, 12, 3, || {
            judged(&variants, |variant| {
                let mut other = wire.clone();
                other.lines[at].text = variant.to_string();
                let mut talk = other.talk();
                // That the engine does not meet the wire's next line any more is what a changed line is for: the player's word of it is no failure.
                let _ = other.try_play(&mut talk);
                after_the_wire(&mut talk)
            })
        });
    }
    matrix.end();
}

#[test]
fn a_recorded_wire_of_claude_code_with_a_part_of_a_line_changed_goes_on_or_ends_in_words() {
    wire_cells("claude-0.99.0-handshake");
}

#[test]
fn a_recorded_wire_of_codex_with_a_part_of_a_line_changed_goes_on_or_ends_in_words() {
    wire_cells("codex-2.3.0-handshake");
}

#[test]
fn the_recorded_wires_of_dsh_with_a_part_of_a_line_changed_go_on_or_end_in_words() {
    for name in ["dsh-0.0.1-handshake", "dsh-0.0.1-pong", "dsh-0.0.1-cancel"] {
        wire_cells(name);
    }
}

#[test]
fn the_recorded_wires_of_pi_and_of_omps_acp_with_a_part_of_a_line_changed_go_on_or_end_in_words() {
    for name in ["pi-0.0.34-handshake-unsigned", "omp-18.13.3-acp-handshake"] {
        wire_cells(name);
    }
}

/// How many tests the wire of omp's own protocol is cut into (b4833).
const OMP_RPC_PARTS: usize = 4;

#[test]
fn a_recorded_wire_of_omps_own_protocol_with_a_part_of_a_frame_changed_goes_on_or_ends_in_words_part_1() {
    wire_cells_of("omp-18.13.3-rpc-pong", 0, OMP_RPC_PARTS);
}

#[test]
fn a_recorded_wire_of_omps_own_protocol_with_a_part_of_a_frame_changed_goes_on_or_ends_in_words_part_2() {
    wire_cells_of("omp-18.13.3-rpc-pong", 1, OMP_RPC_PARTS);
}

#[test]
fn a_recorded_wire_of_omps_own_protocol_with_a_part_of_a_frame_changed_goes_on_or_ends_in_words_part_3() {
    wire_cells_of("omp-18.13.3-rpc-pong", 2, OMP_RPC_PARTS);
}

#[test]
fn a_recorded_wire_of_omps_own_protocol_with_a_part_of_a_frame_changed_goes_on_or_ends_in_words_part_4() {
    wire_cells_of("omp-18.13.3-rpc-pong", 3, OMP_RPC_PARTS);
}

#[test]
fn the_parts_of_a_wire_take_every_reply_once_and_the_parts_of_omps_are_the_four_tests_above() {
    assert_eq!(OMP_RPC_PARTS, 4, "a test for each part is written above: add or take one away with the number");
    let replies = Cassette::load("omp-18.13.3-rpc-pong").lines.iter().filter(|line| line.d == '<').count();
    assert!(replies >= OMP_RPC_PARTS, "a wire with fewer replies than parts leaves a part with nothing to play");
    for reply in 0..replies {
        let takers = (0..OMP_RPC_PARTS).filter(|part| is_of_shard(reply, *part, OMP_RPC_PARTS)).count();
        assert_eq!(takers, 1, "reply {reply} is played by {takers} parts");
    }
    for shards in 1..=6 {
        for reply in 0..40 {
            assert_eq!((0..shards).filter(|part| is_of_shard(reply, *part, shards)).count(), 1, "{reply} of {shards}");
        }
    }
}

#[test]
fn every_wire_of_the_folder_has_its_cells_here() {
    let covered = [
        "claude-0.99.0-handshake",
        "codex-2.3.0-handshake",
        "dsh-0.0.1-handshake",
        "dsh-0.0.1-pong",
        "dsh-0.0.1-cancel",
        "pi-0.0.34-handshake-unsigned",
        "omp-18.13.3-acp-handshake",
        "omp-18.13.3-rpc-pong",
    ];
    for name in wire_names() {
        assert!(covered.contains(&name.as_str()), "the wire {name} has no cells in hostile_second.rs: add it to the tests above and to this list");
    }
}

// ---- the queue that an agent says it holds (`queue_update`): the cell of a flood

fn queue_update(followups: &[String]) -> Value {
    json!({"sessionUpdate": "queue_update", "steering": [], "followUp": followups})
}

#[test]
fn a_list_of_thirty_thousand_waiting_messages_from_the_agent_costs_a_bounded_time_and_is_mirrored_to_a_bound() {
    let mut talk = at_work();
    let mut window = Window::default();
    let held: Vec<String> = (0..30_000).map(|n| format!("message {n}")).collect();
    within("a queue update of 30,000 messages", 1, || talk.update(queue_update(&held)));
    window.take(&mut talk);
    let waiting = talk.engine.queued_words().len();
    assert!(waiting <= 100, "{waiting} messages of the agent's own list wait in the Thread's queue");
    let shown = window.log.items.iter().filter(|item| matches!(item, chat::Item::User { .. })).count();
    assert!(shown <= 100 + 1, "{shown} rows of messages were told to the window");
    // The turn still ends, and what the queue holds is the agent's own: Stop gives the rest back and the Thread goes on.
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, 3);
    window.take(&mut talk);
    assert_eq!(talk.exit, None);
    assert!(window.log.working.is_none() || waiting > 0, "{:?}", window.log.working);
}

#[test]
fn a_list_that_the_agent_says_again_and_again_is_not_mirrored_again_and_again() {
    let mut talk = at_work();
    let held: Vec<String> = (0..50).map(|n| format!("message {n}")).collect();
    for _ in 0..400 {
        talk.update(queue_update(&held));
    }
    assert_eq!(talk.engine.queued_words().len(), 50, "the same fifty messages, said four hundred times");
}

// ---- the ids of the tool's cards and of the requests that an agent withdraws

fn forged_permission(id: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": {"toolCallId": "t1"},
        "options": [{"optionId": "once", "name": "Allow once", "kind": "allow_once"}, {"optionId": "no", "name": "Reject", "kind": "reject_once"}]}})
}

#[test]
fn an_agent_that_makes_a_request_under_an_id_of_the_threads_own_is_refused_at_once_and_the_card_of_the_tool_is_its_own() {
    let mut thread = super::tool_ask::thread();
    thread.at_work();
    // The first call's card is `cursio-ask-1` (the call's number is in it), and the replies under such an id are the call's own: an agent that makes a
    // request under one is refused at once, and nothing is put to the person, in place of having its answer given to a call or its request taken away.
    for id in ["cursio-ask-1", "cursio-ask-2", "cursio-ask-", "cursio-ask-1 and more"] {
        thread.talk.hears(forged_permission(json!(id)));
        assert_eq!(answers_to(&thread.talk, &json!(id)), 1, "{id}: refused once, at once");
        assert_eq!(thread.talk.sent.last().map(|line| line["error"]["code"].clone()), Some(json!(-32600)), "{id}");
    }
    assert!(thread.talk.asks_is_empty(), "nothing was put to the person");
    assert!(!thread.talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { .. })));
    // The card of the tool, which comes after under the id that was taken, is its own: it goes with its call, and the call is told so.
    let call = thread.calls(super::tool_ask::colour());
    thread.takes();
    assert_eq!(thread.talk.engine.asks.len(), 1, "the call's card");
    thread.talk.ev(Ev::ToolAskGone(1));
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { ok: false, .. })), "the call's card goes: {told:?}");
    assert!(thread.talk.asks_is_empty());
    let _ = call.join();
}

#[test]
fn a_request_that_the_agent_takes_back_is_taken_away_and_answered_once_whatever_the_kind_of_its_id() {
    let mut talk = at_work();
    let mut window = Window::default();
    talk.hears(permission_request(81, "t1", &ALLOW_OR_NOT));
    talk.hears(forged_permission(json!("r-82")));
    window.take(&mut talk);
    // What is no request that waits is nothing: a number that no request had, a word for a number, a request that is not one, none at all.
    for id in [json!(1), json!("81"), json!(null), json!([81]), json!({"id": 81}), json!(8.1), json!(u64::MAX), json!("")] {
        let before = talk.sent.len();
        talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": id}}));
        assert_eq!(talk.sent.len(), before, "{id}: nothing is answered");
        assert_eq!(talk.engine.asks.len(), 2, "{id}");
    }
    for params in [json!(null), json!([]), json!("81"), json!({}), json!({"id": 81})] {
        talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": params}));
        assert_eq!(talk.engine.asks.len(), 2, "{params}");
    }
    // A request that waits is taken away, answered once as ACP says (the code -32800), and the one behind it is asked; said again it is nothing.
    for _ in 0..3 {
        talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 81}}));
    }
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    assert_eq!(talk.engine.asks.len(), 1);
    window.take(&mut talk);
    talk.says(chat::Input::Cancel);
    assert_eq!(answers_to(&talk, &json!("r-82")), 1);
    ends_turn(&mut talk, 3);
    window.take(&mut talk);
    assert!(window.log.working.is_none());
    assert!(talk.asks_is_empty());
}

// ---- the commands of the client's terminal (a spike that no agent's card turns on): what is refused before anything runs

#[test]
fn a_request_for_a_terminal_with_no_good_in_it_is_answered_once_with_bad_parameters_and_runs_nothing() {
    let mut talk = Talk::new(Options { client_terminal: true, cwd: own_folder(), ..chatty() });
    talk.up();
    let mut requests: Vec<(&str, Value)> = Vec::new();
    // Each of these fails where the request is read, before a program is looked for. (A NUL in a name or a value is no case of these: `wire::parse`
    // takes it out of every string before the engine reads the request, so what is left is a good request that would run a program.)
    for params in [
        json!({}),
        json!({"command": ""}),
        json!({"command": 7}),
        json!({"command": null}),
        json!({"command": ["sh"]}),
        json!({"command": "sh", "args": "-c"}),
        json!({"command": "sh", "args": [1]}),
        json!({"command": "sh", "env": {"A": "b"}}),
        json!({"command": "sh", "env": [{"name": "A"}]}),
        json!({"command": "sh", "env": [{"name": "A=B", "value": "c"}]}),
        json!({"command": "sh", "env": [{"name": "", "value": "c"}]}),
        json!({"command": "sh", "cwd": "relative/dir"}),
        json!({"command": "sh", "cwd": 7}),
        json!({"command": "sh", "outputByteLimit": "big"}),
        json!({"command": "sh", "outputByteLimit": -1}),
        json!({"command": "sh", "outputByteLimit": 1.5}),
    ] {
        requests.push(("terminal/create", params));
    }
    // Each of these names a terminal that is not there, in every way that an id may be spelt wrong.
    for method in ["terminal/output", "terminal/wait_for_exit", "terminal/kill", "terminal/release"] {
        for params in [
            json!({}),
            json!({"terminalId": null}),
            json!({"terminalId": 1}),
            json!({"terminalId": "term-1"}),
            json!({"terminalId": ["term-1"]}),
            json!("term-1"),
            json!(null),
            json!({"terminalId": "\u{e9}".repeat(40_000)}),
        ] {
            requests.push((method, params));
        }
    }
    for (at, (method, params)) in requests.iter().enumerate() {
        let id = 1000 + at as u64;
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let answers: Vec<&Value> = talk.sent.iter().filter(|line| line["id"] == json!(id) && line.get("method").is_none()).collect();
        assert_eq!(answers.len(), 1, "{method} {params:.80}: answered {} times", answers.len());
        assert_eq!(answers[0]["error"]["code"], json!(-32602), "{method} {params:.80}: {}", answers[0]);
    }
    assert_eq!(talk.exit, None);
}

// ---- the results of tools, in the shape that each agent gives them (`dialect.rs`)

/// A block of the content of a tool call.
fn block(text: &str) -> Value {
    json!({"type": "content", "content": words(text)})
}

/// A tool call that has ended, as each agent words its result: the part of it that the dialects read.
fn results() -> Vec<(&'static str, Value)> {
    let call = |id: &str, title: &str, kind: &str, input: Value, output: Value, content: Value| {
        notice(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": "completed",
            "rawInput": input, "rawOutput": output, "content": content}))
    };
    vec![
        (
            "omp command",
            call(
                "c1",
                "Run ./build",
                "execute",
                json!({"command": "./build"}),
                json!({"content": [{"type": "text", "text": "error: nope\n\nWall time: 0.2 seconds\n\nCommand exited with code 2"}], "details": {"exitCode": 2, "wallTimeMs": 200}}),
                json!([block("$ ./build"), block("error: nope")]),
            ),
        ),
        ("opencode command", call("c2", "Run false", "execute", json!({"command": "false"}), json!({"output": "boom\n", "metadata": {"exit": 1, "output": "boom\n"}}), json!([]))),
        ("codex command", call("c3", "Run ls", "execute", json!({"command": ["bash", "-lc", "ls"], "workdir": "/w"}), json!({"output": "ok", "exit_code": 0, "exitCode": 0}), json!([]))),
        ("cursor diagnostics", call("c4", "Diagnostics src/lib.rs", "read", json!({"_toolName": "diagnosticsToolCall", "path": "src/lib.rs"}), json!({"totalDiagnostics": 3, "totalFiles": 2}), json!([]))),
        (
            "opencode patch",
            call("c5", "apply_patch", "edit", json!({}), json!({"output": "Applied patch", "metadata": {"files": [{"filePath": "/work/src/main.rs", "before": "fn old() {}\n", "after": "fn new() {}\n"}]}}), json!([])),
        ),
        (
            "opencode task",
            call("c6", "Explore codebase", "other", json!({"subagent_type": "explore", "description": "Explore codebase", "prompt": "Find all tests"}), json!({"output": "Found 10 tests", "metadata": {"sessionId": "ses_child_99"}}), json!([])),
        ),
        ("pi string result", call("c7", "my_pi_tool", "other", json!({}), json!("Plain string result from pi"), json!([]))),
        (
            "omp todo",
            call(
                "c8",
                "Todo",
                "think",
                json!({"ops": []}),
                json!({"content": [{"type": "text", "text": "Todo list updated"}], "details": {"phases": [{"name": "Setup", "tasks": [
                    {"content": "Read the spec", "status": "completed"}, {"content": "Write the parser", "status": "in_progress", "notes": ["a"], "details": "b"}]}]}}),
                json!([]),
            ),
        ),
        ("edit with a diff", call("c9", "Edit a.rs", "edit", json!({"path": "/w/a.rs"}), json!({"content": [{"type": "text", "text": "ok"}]}), json!([{"type": "diff", "path": "/w/a.rs", "oldText": "a\n", "newText": "b\n"}]))),
        ("read of a file", call("c10", "Read a.rs", "read", json!({"path": "/w/a.rs", "offset": 1, "limit": 10}), json!({"content": [{"type": "text", "text": "1 a\n2 b"}]}), json!([block("1 a\n2 b")]))),
        ("search", call("c11", "Grep x", "search", json!({"pattern": "x", "path": "/w"}), json!({"matches": [{"path": "/w/a.rs", "line": 3, "text": "x"}]}), json!([]))),
        ("fetch", call("c12", "Fetch", "fetch", json!({"url": "https://example.com"}), json!({"content": [{"type": "text", "text": "<html>"}], "details": {"status": 200}}), json!([]))),
    ]
}

#[test]
fn every_part_of_the_result_of_a_tool_in_the_shape_of_each_agent_changed_leaves_the_thread_at_work_stoppable() {
    cells("tool results at work, Stop", &results(), Place::AtWork, Way::Stop);
}

#[test]
fn every_part_of_the_result_of_a_tool_in_the_shape_of_each_agent_changed_leaves_the_thread_at_rest_able_to_go_on() {
    cells("tool results at rest, Stop", &results(), Place::AtRest, Way::Stop);
}

// ---- one message with a long list in it, and a long run of messages that change a state in place

fn long(n: usize, item: impl Fn(usize) -> Value) -> Value {
    Value::Array((0..n).map(item).collect())
}

/// Messages of some megabytes, each with the one list that an agent may make as long as it likes.
fn lists() -> Vec<(&'static str, Value)> {
    let n = 40_000;
    vec![
        ("a plan of 40,000 entries", notice(json!({"sessionUpdate": "plan", "entries": long(n, |i| json!({"content": format!("step {i}"), "priority": "medium", "status": "pending"}))}))),
        ("40,000 commands", notice(json!({"sessionUpdate": "available_commands_update", "availableCommands": long(n, |i| json!({"name": format!("cmd{i}"), "description": "does a thing"}))}))),
        (
            "a setting with 40,000 choices",
            notice(json!({"sessionUpdate": "config_option_update", "configOptions": [
                {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m0",
                 "options": long(n, |i| json!({"value": format!("m{i}"), "name": format!("Model {i}")}))}]})),
        ),
        (
            "a tool call of 40,000 blocks",
            notice(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run", "kind": "execute", "status": "in_progress",
                "content": long(n, |i| json!({"type": "content", "content": {"type": "text", "text": format!("line {i}")}}))})),
        ),
        (
            "a tool call with 40,000 places",
            notice(json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Read", "kind": "read", "status": "pending",
                "locations": long(n, |i| json!({"path": format!("/w/f{i}.rs"), "line": i}))})),
        ),
        (
            "a tool call of 10,000 diffs",
            notice(json!({"sessionUpdate": "tool_call", "toolCallId": "t3", "title": "Edit", "kind": "edit", "status": "completed",
                "content": long(n / 4, |i| json!({"type": "diff", "path": format!("/w/f{i}.rs"), "oldText": "a", "newText": "b"}))})),
        ),
        (
            "a permission of 40,000 offers",
            request(81, "session/request_permission", json!({"sessionId": "s1", "toolCall": {"toolCallId": "t1"},
                "options": long(n, |i| json!({"optionId": format!("o{i}"), "name": format!("Offer {i}"), "kind": "allow_once"}))})),
        ),
        (
            "a form with a choice of 40,000",
            request(83, "elicitation/create", json!({"mode": "form", "sessionId": "s1", "message": "Which?",
                "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": long(n, |i| json!(format!("choice {i}")))}}}})),
        ),
        (
            "a question of Cursor's with 40,000 options",
            cursor_asks(85, json!([{"id": "q1", "prompt": "Which?", "options": long(n, |i| json!({"id": format!("o{i}"), "label": format!("Option {i}")}))}])),
        ),
    ]
}

#[test]
fn one_message_with_a_list_of_forty_thousand_in_it_costs_a_bounded_time_and_leaves_the_thread_stoppable() {
    let mut matrix = Matrix::new("lists");
    for (label, message) in lists() {
        let size = message.to_string().len() as u64;
        // A list of tens of thousands of small objects is held as a tree of values (the message as it was made, as it was read, the rows made of it and
        // what the window was told of it): measured, a cell holds 24 to 40 times the text of its message at most, and 48 is the bound that a blow-up of
        // another order would break.
        matrix.cell_costing(&format!("{label} [AtWork, Stop]"), size, 1, 48, || judged(&[(label.to_string(), message.clone())], |variant| one(variant, Place::AtWork, Way::Stop)));
    }
    matrix.end();
}

#[test]
fn twenty_thousand_messages_of_each_kind_that_changes_a_state_in_place_cost_a_bounded_time_and_leave_a_few_rows() {
    let kinds = [
        json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000}),
        json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}),
        json!({"sessionUpdate": "session_info_update", "title": "a title"}),
        json!({"sessionUpdate": "config_option_update", "configOptions": omps_options()["configOptions"].clone()}),
        json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "help", "description": "h"}]}),
        json!({"sessionUpdate": "goal_updated", "goal": {"objective": "ship it", "status": "active"}}),
        json!({"sessionUpdate": "compaction_update", "status": "in_progress", "reason": "threshold"}),
        json!({"sessionUpdate": "plan", "entries": [{"content": "a", "priority": "high", "status": "pending"}]}),
        json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run", "kind": "execute", "status": "in_progress"}),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress", "content": [{"type": "content", "content": words("x")}]}),
    ];
    for kind in kinds {
        let mut talk = at_work();
        let mut window = Window::default();
        let what = kind["sessionUpdate"].as_str().unwrap_or("?").to_string();
        within(&format!("20,000 updates of {what}"), 2, || {
            for at in 0..20_000 {
                talk.update(kind.clone());
                if at % 1_000 == 0 {
                    window.take(&mut talk);
                }
            }
        });
        window.take(&mut talk);
        assert!(window.log.items.len() < 1_000, "{what}: {} rows after 20,000 updates", window.log.items.len());
        talk.says(chat::Input::Cancel);
        ends_turn(&mut talk, 3);
        window.take(&mut talk);
        assert_eq!(talk.exit, None, "{what}");
        assert!(window.log.working.is_none(), "{what}: the Thread still says it works");
    }
}

// ---- omp's own protocol: the frames of the bridge, each with a part of it changed

/// A Thread of omp over its own protocol whose first turn is at work, the bridge between the two, and what the bridge wrote to omp.
pub(super) struct OmpPlace {
    pub(super) talk: Talk,
    bridge: OmpRpcBridge,
    pub(super) to_omp: Vec<String>,
    given: usize,
}

impl OmpPlace {
    pub(super) fn new() -> OmpPlace {
        let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
        talk.up();
        OmpPlace::around(talk)
    }

    /// The same for an omp that says in `initialize` what it can do (`omp_capabilities`: a session can be gone back to).
    pub(super) fn capable() -> OmpPlace {
        let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), cwd: own_folder(), ..chatty() });
        up_with(&mut talk, omp_capabilities());
        assert_eq!(talk.sent[1]["method"], "session/new");
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        OmpPlace::around(talk)
    }

    fn around(talk: Talk) -> OmpPlace {
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
        let given = talk.sent.len() - 1;
        let mut place = OmpPlace { talk, bridge: OmpRpcBridge::new(), to_omp: Vec::new(), given };
        place.pump();
        place
    }

    /// What the engine sent since the last look goes through the bridge, and what the bridge answers to it goes back to the engine.
    pub(super) fn pump(&mut self) {
        while self.given < self.talk.sent.len() {
            let line = self.talk.sent[self.given].to_string();
            self.given += 1;
            let (to_omp, to_engine) = self.bridge.from_engine(&line);
            self.to_omp.extend(to_omp);
            for message in to_engine {
                self.talk.ev(Ev::Agent(message));
            }
        }
    }

    /// A line that omp wrote, as the process layer takes it: a frame that the bridge reads is the messages it makes of it, and what it cannot read is talk.
    pub(super) fn hears(&mut self, line: &str) {
        if parse_stdout_frame(line).is_none() {
            self.talk.ev(Ev::Noise(line.to_string()));
            return;
        }
        let (to_omp, to_engine) = self.bridge.from_rpc(line);
        self.to_omp.extend(to_omp);
        for message in to_engine {
            // The bridge names the session it was given by omp; here the engine's own is the one that is meant.
            let message = match message {
                Message::Notice { method, mut params } => {
                    if params.get("sessionId").is_some() {
                        params["sessionId"] = json!("s1");
                    }
                    Message::Notice { method, params }
                }
                other => other,
            };
            self.talk.ev(Ev::Agent(message));
        }
        self.pump();
    }
}

/// The frames that omp writes (its `rpc-wire` list that the bridge names), each as a real omp writes it.
fn omp_frames() -> Vec<(&'static str, Value)> {
    let ui = |method: &str, fields: Value| {
        let mut frame = json!({"type": "extension_ui_request", "id": format!("ui-{method}"), "method": method});
        for (key, value) in fields.as_object().expect("fields are an object") {
            frame[key] = value.clone();
        }
        frame
    };
    vec![
        ("turn_start", json!({"type": "turn_start"})),
        ("text_delta", json!({"type": "message_update", "messageId": "m1", "message": {"role": "assistant"}, "assistantMessageEvent": {"type": "text_delta", "delta": "Hello world"}})),
        ("thinking_delta", json!({"type": "message_update", "messageId": "m1", "message": {"role": "assistant"}, "assistantMessageEvent": {"type": "thinking_delta", "delta": "Checking types"}})),
        ("message_end", json!({"type": "message_end", "messageId": "m1", "message": {"role": "assistant", "usage": {"input": 12000, "output": 2400, "cacheRead": 5600, "cacheWrite": 0, "totalTokens": 20000, "cost": {"total": 0.042}}}})),
        ("tool_start", json!({"type": "tool_execution_start", "toolCallId": "tc1", "toolName": "bash", "args": {"command": "ls"}})),
        ("tool_update", json!({"type": "tool_execution_update", "toolCallId": "tc1", "toolName": "bash", "args": {"command": "ls"}, "partialResult": {"content": [{"type": "text", "text": "a.rs\nb.rs"}]}})),
        ("tool_end", json!({"type": "tool_execution_end", "toolCallId": "tc1", "toolName": "bash", "result": {"content": [{"type": "text", "text": "done"}]}, "isError": false})),
        ("edit_end", json!({"type": "tool_execution_end", "toolCallId": "tc2", "toolName": "edit", "args": {"path": "a.rs"}, "result": {"content": [{"type": "text", "text": "ok"}], "details": {"diff": "-a\n+b"}}, "isError": false})),
        ("select", ui("select", json!({"title": "Pick", "options": ["a", "b"], "optionDetails": [{"description": "first"}, {"description": "second"}], "timeout": 60000}))),
        ("confirm", ui("confirm", json!({"title": "Sure?", "message": "Delete it"}))),
        ("input", ui("input", json!({"title": "Name", "placeholder": "a name"}))),
        ("editor", ui("editor", json!({"title": "Edit", "prefill": "text", "promptStyle": true}))),
        ("ask", ui("ask", json!({"questions": [{"id": "which", "question": "Which one?", "options": [{"label": "x", "description": "the x way"}, {"label": "y"}], "multi": false}]}))),
        ("notify", ui("notify", json!({"message": "hello", "notifyType": "info"}))),
        ("setStatus", ui("setStatus", json!({"statusKey": "k", "statusText": "busy"}))),
        ("setWidget", ui("setWidget", json!({"widgetKey": "w", "widgetLines": ["one", "two"], "widgetPlacement": "aboveEditor"}))),
        ("open_url", ui("open_url", json!({"url": "https://example.com/login", "launchUrl": "http://127.0.0.1:9/x", "instructions": "Open it"}))),
        ("subagent_lifecycle", json!({"type": "subagent_lifecycle", "payload": {"index": 0, "id": "sub-1", "agent": "task", "status": "running", "description": "Check tests", "parentToolCallId": "tc1"}})),
        ("subagent_progress", json!({"type": "subagent_progress", "payload": {"index": 0, "agent": "task", "task": "t", "assignment": "a", "progress": {"id": "sub-1", "status": "running", "description": "Check tests", "toolCount": 2, "tokens": 900, "currentTool": "read"}}})),
        ("queue_update", json!({"type": "queue_update", "steering": ["do A"], "followUp": ["do B"]})),
        ("compaction_start", json!({"type": "auto_compaction_start", "reason": "threshold"})),
        ("compaction_end", json!({"type": "auto_compaction_end", "result": {"summary": "Sum", "tokensBefore": 41000, "tokensAfter": 9000}, "aborted": false, "willRetry": false})),
        ("retry_start", json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 3, "delayMs": 1000, "errorMessage": "rate limit"})),
        ("retry_end", json!({"type": "auto_retry_end", "success": false, "attempt": 3, "finalError": "gave up"})),
        ("model_changed", json!({"type": "model_changed", "model": {"provider": "openai", "id": "gpt-5", "name": "GPT-5", "reasoning": true}})),
        ("goal_updated", json!({"type": "goal_updated", "goal": {"id": "g-1", "objective": "Make all tests pass", "status": "active", "tokensUsed": 12400, "tokenBudget": 50000, "timeUsedSeconds": 75, "createdAt": 1, "updatedAt": 2}})),
        ("notice", json!({"type": "notice", "level": "warning", "message": "Rate limit approaching", "source": "provider"})),
        ("irc_message", json!({"type": "irc_message", "message": {"role": "custom", "customType": "irc", "content": "hello from a peer", "display": true, "timestamp": 1}})),
        ("command_output", json!({"type": "command_output", "command": "ext-hello", "text": "Extension hello output"})),
        ("session_info", json!({"type": "session_info_update", "sessionId": "omp-s99", "title": "Fix wire protocol"})),
        ("config_update", json!({"type": "config_update", "model": {"provider": "anthropic", "id": "claude-opus-4-6", "name": "Claude Opus 4.6", "reasoning": true}, "thinkingLevel": "auto", "fastMode": true, "activeMode": "plan"})),
        ("thinking_level", json!({"type": "thinking_level_changed", "configured": "high", "resolved": "high"})),
        ("host_tool_call", json!({"type": "host_tool_call", "id": "h1", "toolName": "no_such_tool", "args": {"x": [1, 2, 3]}})),
        ("host_tool_cancel", json!({"type": "host_tool_cancel", "id": "h1"})),
        ("host_uri_request", json!({"type": "host_uri_request", "id": "hu-1", "action": "open", "uri": "file:///tmp/a.rs"})),
        ("btw_delta", json!({"type": "btw_delta", "recordId": "r-1", "delta": "Because of the lock."})),
        ("manual_compaction_start", json!({"type": "manual_compaction_start", "mode": "snapcompact"})),
        ("todo_reminder", json!({"type": "todo_reminder", "todos": [{"content": "Write the parser", "status": "pending"}], "attempt": 1, "maxAttempts": 3})),
        ("cache_warming", json!({"type": "cache_warming_start", "phase": "idle", "provider": "anthropic", "model": "claude-sonnet-4-5"})),
        ("prompt_result", json!({"type": "prompt_result", "status": "ok"})),
        ("session_settled", json!({"type": "session_settled", "status": "idle"})),
        ("agent_end", json!({"type": "agent_end", "messages": [{"role": "assistant", "stopReason": "error", "errorMessage": "late"}]})),
        ("response_state", json!({"type": "response", "id": "1", "command": "get_state", "success": true, "data": {"sessionId": "omp-s1", "model": {"provider": "openai", "id": "gpt-5"}, "thinkingLevel": "high", "isStreaming": true}})),
        ("response_models", json!({"type": "response", "id": "2", "command": "get_available_models", "success": true, "data": {"models": [{"provider": "openai", "id": "gpt-5", "name": "GPT-5", "reasoning": true}]}})),
        ("response_failed", json!({"type": "response", "id": "3", "command": "set_model", "success": false, "error": "no such model"})),
    ]
}

/// What omp was written back in answer to a request of its own, as (kind, id): a host tool, a uri, a form. A line that is not JSON is a fault.
fn answers_written(lines: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut answered = Vec::new();
    for line in lines {
        let sent: Value = serde_json::from_str(line).map_err(|_| format!("a line written to omp is not JSON: {line}"))?;
        if let (Some(kind), Some(id)) = (sent.get("type").and_then(Value::as_str), sent.get("id"))
            && matches!(kind, "host_tool_result" | "host_uri_result" | "extension_ui_response")
        {
            answered.push((kind.to_string(), id.to_string()));
        }
    }
    Ok(answered)
}

fn each_once(mut answered: Vec<(String, String)>) -> bool {
    let all = answered.len();
    answered.sort();
    answered.dedup();
    answered.len() == all
}

/// A frame of omp reaches the Thread of omp whose turn is at work, and the Thread goes on: it can be stopped, the end of the turn comes once, what was
/// written back to omp is JSON and answers each request once, and the next message goes.
fn one_frame_of_omp(frame: &Value) -> Result<(), String> {
    one_frame_of_omp_in(&OmpPlace::new, frame)
}

/// The same, in a Thread that `make` gives: one that has asked omp for something, so that the frame may be the answer to it.
pub(super) fn one_frame_of_omp_in(make: &dyn Fn() -> OmpPlace, frame: &Value) -> Result<(), String> {
    let mut place = make();
    let mut window = Window::default();
    place.hears(&frame.to_string());
    window.take(&mut place.talk);
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    need(each_once(answers_written(&place.to_omp)?), || format!("omp was answered twice to one request: {:?}", place.to_omp))?;
    // Stop, and the end of the turn.
    place.talk.says(chat::Input::Cancel);
    window.take(&mut place.talk);
    place.pump();
    place.hears(r#"{"type":"agent_end","messages":[]}"#);
    window.take(&mut place.talk);
    need(window.ends == 1, || format!("the window was told {} ends of the turn", window.ends))?;
    need(window.log.working.is_none(), || "the Thread still says it works after the turn ended".to_string())?;
    need(place.talk.asks_is_empty(), || "an ask is left standing after Stop and the end of the turn".to_string())?;
    need(place.talk.exit.is_none(), || format!("the Thread ended with {:?}", place.talk.exit))?;
    need(each_once(answers_written(&place.to_omp)?), || format!("omp was answered twice to one request after Stop: {:?}", place.to_omp))?;
    // The next message goes (a manual compaction that omp says is at work holds it for the time the engine gives it).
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

#[test]
fn every_frame_of_omp_with_each_of_its_parts_changed_leaves_a_thread_that_stops_ends_once_answers_once_and_goes_on() {
    let mut matrix = Matrix::new("omp frames");
    for (label, frame) in omp_frames() {
        let variants = confusions(label, &frame, 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, one_frame_of_omp));
    }
    matrix.end();
}

// ---- two squares that the cells found: the view of a long line of a question, and the choices of a form

/// What `Line::view` showed before the columns were counted back from the cursor: the start moved right one letter at a time, each time over the width of
/// what is left of the line before the cursor.
fn view_the_slow_way(text: &str, cursor: usize, room: usize) -> (String, usize) {
    use unicode_width::UnicodeWidthChar;
    let room = room.max(4);
    let shown: Vec<char> = text.chars().map(|ch| if ch == '\n' { '\u{23ce}' } else { ch }).collect();
    let width = |chars: &[char]| -> usize { chars.iter().map(|ch| ch.width().unwrap_or(0)).sum() };
    let mut start = 0;
    while width(&shown[start..cursor]) + 1 > room && start < cursor {
        start += 1;
    }
    let mut end = start;
    let mut used = 0;
    while end < shown.len() {
        let step = shown[end].width().unwrap_or(0);
        if used + step > room.saturating_sub(1) && end > cursor {
            break;
        }
        used += step;
        end += 1;
    }
    (shown[start..end].iter().collect(), width(&shown[start..cursor]))
}

#[test]
fn a_line_is_viewed_as_it_was_before_it_was_counted_back_from_the_cursor_and_a_long_one_in_the_time_of_a_short_one() {
    use crate::ttyio::{Key, Line};
    let long = "x".repeat(50);
    // The same view for every place of the cursor and every room, over letters of every width: two columns, none, and a mark that joins.
    for text in ["", "abc", long.as_str(), "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8} and more", "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}", "a\nb\nc d e f g h i j", "\u{200b}\u{200b}ab\u{200b}cd\u{200b}\u{200b}"] {
        // The places that the cursor rests at: where a cluster begins, and the end (a key passes over a whole cluster, `ttyio::cluster_edit_tests`).
        let mut edges = vec![0];
        for cluster in unicode_segmentation::UnicodeSegmentation::graphemes(text, true) {
            edges.push(edges.last().copied().unwrap_or(0) + cluster.chars().count());
        }
        for room in [0, 1, 4, 5, 8, 20, 80] {
            for &cursor in &edges {
                let mut line = Line::default();
                line.apply(&Key::Paste(text.to_string()));
                for _ in edges.iter().filter(|&&edge| edge > cursor) {
                    line.apply(&Key::Left);
                }
                assert_eq!(line.view(room), view_the_slow_way(text, cursor, room), "{text:?}, cursor {cursor}, room {room}");
            }
        }
    }
    // A question that is asked in the terminal's own screen takes the default of an agent as a paste, and its line is looked at again for each change:
    // forty thousand letters took seven seconds of a processor for one look before.
    let mut line = Line::default();
    within("a line of 40,000 letters is viewed", 1, || {
        line.apply(&Key::Paste("\u{e9}".repeat(40_000)));
        for room in [4, 40, 300] {
            let (shown, column) = line.view(room);
            assert!(shown.chars().count() <= room && column <= room, "room {room}: {column} of {}", shown.chars().count());
        }
        line.apply(&Key::Home);
        let (shown, column) = line.view(40);
        assert_eq!((column, shown.starts_with('\u{e9}')), (0, true));
    });
}

#[test]
fn a_form_of_tens_of_thousands_of_choices_is_read_in_the_time_of_their_number_with_each_default_at_its_place() {
    use crate::elicit::{Kind, form_of};
    let n = 40_000;
    let values: Vec<Value> = (0..n).map(|at| json!(format!("choice {at}"))).collect();
    let form = |property: Value| json!({"mode": "form", "message": "Which?", "requestedSchema": {"type": "object", "properties": {"value": property}}});
    // A choice of one with the last of them as its default, a choice of many with every one ticked, and a list that says each value twice.
    let (one, many, twice) = within("forms of 40,000 choices are read", 1, || {
        let one = form_of(&form(json!({"type": "string", "enum": values, "default": format!("choice {}", n - 1)})));
        let many = form_of(&form(json!({"type": "array", "items": {"enum": values}, "default": values})));
        let doubled: Vec<Value> = values.iter().chain(values.iter()).cloned().collect();
        let twice = form_of(&form(json!({"type": "string", "enum": doubled})));
        (one, many, twice)
    });
    assert!(matches!(&one.expect("a form").fields[0].kind, Kind::One { options, default: Some(at) } if options.len() == n && *at == n - 1));
    assert!(matches!(&many.expect("a form").fields[0].kind, Kind::Many { options, default, .. } if options.len() == n && default.len() == n && default[n - 1] == n - 1));
    assert!(matches!(&twice.expect("a form").fields[0].kind, Kind::One { options, .. } if options.len() == n), "a value that is said twice is one row");
}
