//! What the recorded agents said, held against the schema (`fix135_strict_stand_ins`, s6).
//!
//! Strict mode (`src/acp/strict/mod.rs`) judges what Cursio SENDS. This file turns the same checker on what an agent SAYS: the wires that
//! `fix128_recorded_wires` recorded from real agents (`src/acp/tests/wires/`) and the traces of the vendors' golden corpus
//! (`src/vendors/traces/`, replayed in `trace_tests.rs`). Every line that an agent sent is judged against the STABLE copy of the schema
//! (SDK 2.12.0): an answer against the answer of the method that Cursio had asked, a notice against its notice, an error against `Error`.
//!
//! It is DATA for the `acp_quirks` slice of each card and no verdict: the engine reads these lines as they are, and an agent that words a
//! thing its own way is not Cursio's to refuse. A line that the schema does not take stands in `KNOWN` with the words of the checker; a
//! NEW one (a wire recorded again, a trace added, an agent that changed) turns a test red until a person has read the line and either
//! mended the engine or added the row with its reason. What the table says today:
//!
//! * Of the seven wires of real agents (Claude Code, Codex, dsh, omp, pi) every line fits the schema; the only thing outside it is the
//!   notice `_auth/status_update` of Claude Code and Codex, an extension of the two adapters (`_` names are theirs to make).
//! * The traces of the golden corpus are older, hand-made or taken from our own stand-ins (the README of the folder says which), and five
//!   of their lines are not in the schema: Codex's `tool_call` of kind `patch` and its `usage_update` without `used`, and omp's own
//!   `subagent_progress` and `task_done` updates and a `usage_update` whose `cost` is not `{amount, currency}`. The engine reads each of
//!   them (`dialect.rs`, `wire.rs`: `usage_of`), which is what `acp_quirks` is for.
//! * The nineteen cells of the third group of that README (the real wires of 2026-12-06, replayed with a person at the window) are judged too, by the lines
//!   that the agent sent: the person's moves, the silences and the marks of thoughts left out are the replay's own and are not counted. Every such line fits
//!   the schema but the notices of Grok's and Devin's own namespaces, which stand in `EXTENSIONS_SAID`.
//! * Agents with no wire at all: Cursor Agent, OpenCode, Gemini CLI and Grok (Cursor Agent and OpenCode have a trace each).

use super::cassette::{Cassette, wire_names};
use super::*;
use crate::acp::strict::table::{self, Kind, Verdict};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One line of an agent, judged.
#[derive(Debug, Clone)]
struct Judged {
    /// The wire or the trace it is in, by name without `.jsonl`.
    source: String,
    /// The place in the file, from 1.
    line: usize,
    /// What the agent did: `request`, `notice`, `answer` or `refusal`.
    what: &'static str,
    method: String,
    verdict: Verdict,
}

/// What a trace's ids mean: the three requests that the README of the traces says to feed (`initialize`, `session/new`, `session/prompt`).
const TRACE_ASKS: [(u64, &str); 3] = [(1, "initialize"), (2, "session/new"), (3, "session/prompt")];

fn judge(source: &str, line: usize, asked: &HashMap<String, String>, message: &Value) -> Judged {
    let method = message.get("method").and_then(Value::as_str);
    let id = message.get("id").filter(|id| !id.is_null());
    let (what, method, verdict) = match (method, id) {
        (Some(method), Some(_)) => ("request", method.to_string(), table::check(Kind::Request, method, &message["params"])),
        (Some(method), None) => ("notice", method.to_string(), table::check(Kind::Notification, method, &message["params"])),
        (None, Some(id)) => match (asked.get(&id.to_string()), message.get("error")) {
            (None, _) => ("answer", "?".to_string(), Verdict::Invalid(format!("an answer to the id {id}, which nothing asked"))),
            (Some(method), Some(error)) => {
                let code = error["code"].as_i64().unwrap_or(0);
                let words = error["message"].as_str().unwrap_or_default();
                ("refusal", method.clone(), table::check_error(code, words, error.get("data")))
            }
            (Some(method), None) => ("answer", method.clone(), table::check(Kind::Response, method, &message["result"])),
        },
        (None, None) => ("line", String::new(), Verdict::Invalid("a line with neither a method nor an id".to_string())),
    };
    Judged { source: source.to_string(), line, what, method, verdict }
}

/// The lines that the agent sent in a recorded wire, each against what Cursio had asked by then.
fn judged_wire(wire: &Cassette) -> Vec<Judged> {
    let mut asked: HashMap<String, String> = HashMap::new();
    let mut told = Vec::new();
    for line in wire.lines.iter().filter(|line| matches!(line.d, '>' | '<')) {
        let message: Value = serde_json::from_str(&line.text).unwrap_or_else(|error| panic!("{}, line {}: not JSON: {error}", wire.name, line.at));
        if line.d == '>' {
            if let (Some(method), Some(id)) = (message["method"].as_str(), message.get("id")) {
                asked.insert(id.to_string(), method.to_string());
            }
        } else {
            told.push(judge(&wire.name, line.at, &asked, &message));
        }
    }
    told
}

/// The ACP wires of real agents: every recorded wire but omp's own protocol (`omp --mode rpc`, which is no ACP).
fn acp_wires() -> Vec<Cassette> {
    wire_names().iter().map(|name| Cassette::load(name)).filter(|wire| !wire.is_rpc()).collect()
}

fn traces_folder() -> PathBuf {
    crate::testkit::tree::root().join("core/src/vendors/traces")
}

/// The ACP traces of the golden corpus: a `NAME.jsonl` with a `NAME.expected` beside it (the `session.jsonl` files are agents' own stores, not
/// ACP), as (the name, its folder's name, the path).
fn trace_files() -> Vec<(String, String, PathBuf)> {
    let mut found = Vec::new();
    for vendor in std::fs::read_dir(traces_folder()).unwrap().filter_map(|entry| entry.ok()).filter(|entry| entry.path().is_dir()) {
        for file in std::fs::read_dir(vendor.path()).unwrap().filter_map(|entry| entry.ok()).map(|entry| entry.path()) {
            let (stem, extension) = (file.file_stem().and_then(|s| s.to_str()).unwrap_or_default(), file.extension().and_then(|s| s.to_str()));
            if extension == Some("jsonl") && file.with_extension("expected").is_file() {
                found.push((stem.to_string(), vendor.file_name().to_string_lossy().into_owned(), file.clone()));
            }
        }
    }
    found.sort();
    found
}

/// A line of a cell that is the replay's own and no agent's: a move of the person, a silence, or the mark of thoughts that were left out.
fn is_the_replays_own(message: &Value) -> bool {
    ["person", "pause", "cut"].iter().any(|key| message.get(*key).is_some())
}

fn judged_trace(name: &str, path: &Path) -> Vec<Judged> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{name}: not read: {error}"));
    let lines: Vec<(usize, Value)> = text
        .lines()
        .enumerate()
        .filter(|(_, raw)| !raw.trim().is_empty())
        .map(|(number, raw)| (number + 1, serde_json::from_str(raw).unwrap_or_else(|error| panic!("{name}, line {}: not JSON: {error}", number + 1))))
        .collect();
    let mut asked: HashMap<String, String> = TRACE_ASKS.iter().map(|(id, method)| (id.to_string(), method.to_string())).collect();
    // A cell numbers the window's requests as the replay makes them: every `say` of the person after the first is one more `session/prompt`, the next id on.
    let says = lines.iter().filter(|(_, message)| message["person"] == "say").count() as u64;
    for id in 4..3 + says {
        asked.insert(id.to_string(), "session/prompt".to_string());
    }
    lines.iter().filter(|(_, message)| !is_the_replays_own(message)).map(|(number, message)| judge(name, *number, &asked, message)).collect()
}

/// Every line of every source, in order: the wires first, then the traces.
fn everything() -> Vec<Judged> {
    let mut all: Vec<Judged> = acp_wires().iter().flat_map(judged_wire).collect();
    all.extend(trace_files().iter().flat_map(|(name, _, path)| judged_trace(name, path)));
    all
}

/// How many lines of each source were judged: a source that is empty, moved or skipped would pass every other test, so each count is pinned.
/// Whoever records a wire again or adds a trace changes the row with it.
///
/// Mended to the new fact (the nineteen cells of the README's third group, the real wires of 2026-12-06): each cell has a row, and its count is the lines
/// that the AGENT sent: the person's moves, the silences and the marks of thoughts left out (`person`, `pause`, `cut`) are the replay's and are not counted.
/// Mended again to the new fact: four cells were cut anew (`antigravity_helper`, `droid_helper`, `grok_helper`, `grok_question`: the masking of a name that a stream says in pieces, README group 3), so
/// their counts here and the rows of `EXTENSIONS_SAID` below follow the files.
const JUDGED: &[(&str, usize)] = &[
    ("claude-0.99.0-handshake", 5),
    ("codex-2.3.0-handshake", 4),
    ("dsh-0.0.1-cancel", 7),
    ("dsh-0.0.1-handshake", 3),
    ("dsh-0.0.1-pong", 5),
    ("omp-18.13.3-acp-handshake", 3),
    ("pi-0.0.34-handshake-unsigned", 3),
    ("antigravity_helper", 94),
    ("antigravity_read", 7),
    ("antigravity_tools", 10),
    ("claude_rows", 29),
    ("codex_patch", 7),
    ("cursor_read", 8),
    ("devin_helper", 75),
    ("devin_read", 10),
    ("droid_helper", 343),
    ("droid_read", 7),
    ("droid_tools", 9),
    ("dsh_first", 30),
    ("gemini_helper", 46),
    ("gemini_question", 28),
    ("gemini_question_stop", 8),
    ("gemini_read", 6),
    ("gemini_tools", 7),
    ("grok_helper", 296),
    // Mended to the new fact: a trace was added, the first fire of a Grok `/loop` (27 lines, `grok_loop.jsonl`).
    ("grok_loop", 27),
    // The real wire of the same loop, the first fire and the turn after it (`grok_loop_fire.jsonl`, the agent's lines only; the person's moves are the replay's).
    ("grok_loop_fire", 422),
    ("grok_question", 439),
    ("grok_read", 106),
    ("grok_title", 31),
    ("grok_tools", 13),
    ("hermes_attachments", 93),
    // Mended to the new fact: a trace was added, the three days that a Hermes Agent turn failed on (17 lines, `hermes_failed_turns.jsonl`).
    ("hermes_failed_turns", 17),
    ("hermes_helper", 271),
    ("hermes_loop", 75),
    ("hermes_question", 356),
    ("hermes_question_stop", 142),
    ("hermes_read", 22),
    ("hermes_tools", 10),
    ("omp_subagent", 9),
    ("opencode_bash", 10),
    ("opencode_helper_stop", 20),
    ("opencode_helpers", 50),
    ("pi_first", 15),
    ("pi_todo", 7),
];

/// The lines whose method no schema names and which belong to an agent's own namespace: (source, line, method).
const EXTENSIONS_SAID: &[(&str, usize, &str)] = &[
    ("claude-0.99.0-handshake", 9, "_auth/status_update"),
    ("codex-2.3.0-handshake", 4, "_auth/status_update"),
    // Mended to the new fact (the cells of 2026-12-06, README group 3): Devin's own notices, its tool servers, the turn's figures and the end of the helper.
    ("devin_helper", 1, "_cognition.ai/mcp/serversChanged"),
    ("devin_helper", 3, "_cognition.ai/mcp/serversChanged"),
    ("devin_helper", 78, "_cognition.ai/turn_stats"),
    ("devin_helper", 79, "_cognition.ai/agent_stopped"),
    // And Grok's in its three cells: the same setup, queue and interaction notices as `grok_read` below, in the order they came, and the scheduler's own
    // (`_x.ai/scheduled_task_created` and `_x.ai/scheduled_task_fired` of `grok_loop_fire`) and the question tool's (`_x.ai/ask_user_question` of `grok_question`).
    ("grok_helper", 2, "_x.ai/session/setup"),
    ("grok_helper", 3, "_x.ai/session/setup"),
    ("grok_helper", 4, "_x.ai/session/setup"),
    ("grok_helper", 5, "_x.ai/session/setup"),
    ("grok_helper", 6, "_x.ai/session/setup"),
    ("grok_helper", 7, "_x.ai/mcp/servers_updated"),
    ("grok_helper", 8, "_x.ai/session/setup"),
    ("grok_helper", 9, "_x.ai/session/setup"),
    ("grok_helper", 10, "_x.ai/session/setup"),
    ("grok_helper", 12, "_x.ai/session/setup"),
    ("grok_helper", 13, "_x.ai/session/setup"),
    ("grok_helper", 14, "_x.ai/session/setup"),
    ("grok_helper", 15, "_x.ai/session/setup"),
    ("grok_helper", 16, "_x.ai/mcp_initialized"),
    ("grok_helper", 20, "_x.ai/sessions/changed"),
    ("grok_helper", 21, "_x.ai/queue/changed"),
    ("grok_helper", 22, "_x.ai/queue/changed"),
    ("grok_helper", 66, "_x.ai/session_notification"),
    ("grok_helper", 123, "_x.ai/session_notification"),
    ("grok_helper", 125, "_x.ai/session_notification"),
    ("grok_helper", 127, "_x.ai/session_notification"),
    ("grok_helper", 131, "_x.ai/session_notification"),
    ("grok_helper", 132, "_x.ai/session_notification"),
    ("grok_helper", 133, "_x.ai/mcp_initialized"),
    ("grok_helper", 134, "_x.ai/queue/changed"),
    ("grok_helper", 135, "_x.ai/queue/changed"),
    ("grok_helper", 138, "_x.ai/session_notification"),
    ("grok_helper", 173, "_x.ai/session_notification"),
    ("grok_helper", 175, "_x.ai/session_notification"),
    ("grok_helper", 177, "_x.ai/session_notification"),
    ("grok_helper", 179, "_x.ai/session_notification"),
    ("grok_helper", 182, "_x.ai/session_notification"),
    ("grok_helper", 233, "_x.ai/session_notification"),
    ("grok_helper", 234, "_x.ai/queue/changed"),
    ("grok_helper", 235, "_x.ai/session_notification"),
    ("grok_helper", 236, "_x.ai/session_notification"),
    ("grok_helper", 301, "_x.ai/session_notification"),
    ("grok_helper", 302, "_x.ai/queue/changed"),
    ("grok_helper", 303, "_x.ai/session_notification"),
    ("grok_helper", 304, "_x.ai/session/prompt_complete"),
    ("grok_helper", 305, "_x.ai/sessions/changed"),
    ("grok_helper", 308, "_x.ai/session_notification"),
    // Mended to the new fact: a trace was added, the first fire of a Grok `/loop` (`grok_loop`), with Grok's own notices of it: the schedule made (5) and fired (7), the helper that runs the fire as `session_notification`
    // (8 its start, 13 its progress, 20 the end of its turn, 21 its end), and the servers and the queue (9 to 11).
    ("grok_loop", 5, "_x.ai/scheduled_task_created"),
    ("grok_loop", 7, "_x.ai/scheduled_task_fired"),
    ("grok_loop", 8, "_x.ai/session_notification"),
    ("grok_loop", 9, "_x.ai/mcp_initialized"),
    ("grok_loop", 10, "_x.ai/queue/changed"),
    ("grok_loop", 11, "_x.ai/queue/changed"),
    ("grok_loop", 13, "_x.ai/session_notification"),
    ("grok_loop", 20, "_x.ai/session_notification"),
    ("grok_loop", 21, "_x.ai/session_notification"),
    ("grok_loop_fire", 2, "_x.ai/session/setup"),
    ("grok_loop_fire", 3, "_x.ai/session/setup"),
    ("grok_loop_fire", 4, "_x.ai/session/setup"),
    ("grok_loop_fire", 5, "_x.ai/session/setup"),
    ("grok_loop_fire", 6, "_x.ai/session/setup"),
    ("grok_loop_fire", 7, "_x.ai/mcp/servers_updated"),
    ("grok_loop_fire", 8, "_x.ai/session/setup"),
    ("grok_loop_fire", 9, "_x.ai/session/setup"),
    ("grok_loop_fire", 10, "_x.ai/session/setup"),
    ("grok_loop_fire", 12, "_x.ai/session/setup"),
    ("grok_loop_fire", 13, "_x.ai/session/setup"),
    ("grok_loop_fire", 14, "_x.ai/session/setup"),
    ("grok_loop_fire", 15, "_x.ai/session/setup"),
    ("grok_loop_fire", 16, "_x.ai/mcp_initialized"),
    ("grok_loop_fire", 20, "_x.ai/sessions/changed"),
    ("grok_loop_fire", 21, "_x.ai/queue/changed"),
    ("grok_loop_fire", 22, "_x.ai/queue/changed"),
    ("grok_loop_fire", 66, "_x.ai/session_notification"),
    ("grok_loop_fire", 110, "_x.ai/session_notification"),
    ("grok_loop_fire", 112, "_x.ai/session_notification"),
    ("grok_loop_fire", 114, "_x.ai/session_notification"),
    ("grok_loop_fire", 119, "_x.ai/session_notification"),
    ("grok_loop_fire", 121, "_x.ai/scheduled_task_created"),
    ("grok_loop_fire", 122, "_x.ai/scheduled_task_fired"),
    ("grok_loop_fire", 124, "_x.ai/session_notification"),
    ("grok_loop_fire", 125, "_x.ai/mcp_initialized"),
    ("grok_loop_fire", 126, "_x.ai/queue/changed"),
    ("grok_loop_fire", 127, "_x.ai/queue/changed"),
    ("grok_loop_fire", 130, "_x.ai/session_notification"),
    ("grok_loop_fire", 215, "_x.ai/session_notification"),
    ("grok_loop_fire", 300, "_x.ai/queue/changed"),
    ("grok_loop_fire", 301, "_x.ai/session_notification"),
    ("grok_loop_fire", 310, "_x.ai/session_notification"),
    ("grok_loop_fire", 311, "_x.ai/queue/changed"),
    ("grok_loop_fire", 312, "_x.ai/session_notification"),
    ("grok_loop_fire", 313, "_x.ai/session/prompt_complete"),
    ("grok_loop_fire", 314, "_x.ai/sessions/changed"),
    ("grok_loop_fire", 316, "_x.ai/session_notification"),
    ("grok_loop_fire", 317, "_x.ai/queue/changed"),
    ("grok_loop_fire", 318, "_x.ai/queue/changed"),
    ("grok_loop_fire", 320, "_x.ai/session_notification"),
    ("grok_loop_fire", 433, "_x.ai/session_notification"),
    ("grok_loop_fire", 434, "_x.ai/session_notification"),
    ("grok_loop_fire", 436, "_x.ai/session_notification"),
    ("grok_question", 2, "_x.ai/session/setup"),
    ("grok_question", 3, "_x.ai/session/setup"),
    ("grok_question", 4, "_x.ai/session/setup"),
    ("grok_question", 5, "_x.ai/session/setup"),
    ("grok_question", 6, "_x.ai/session/setup"),
    ("grok_question", 7, "_x.ai/mcp/servers_updated"),
    ("grok_question", 8, "_x.ai/session/setup"),
    ("grok_question", 9, "_x.ai/session/setup"),
    ("grok_question", 10, "_x.ai/session/setup"),
    ("grok_question", 12, "_x.ai/session/setup"),
    ("grok_question", 13, "_x.ai/session/setup"),
    ("grok_question", 14, "_x.ai/session/setup"),
    ("grok_question", 15, "_x.ai/session/setup"),
    ("grok_question", 16, "_x.ai/mcp_initialized"),
    ("grok_question", 20, "_x.ai/sessions/changed"),
    ("grok_question", 21, "_x.ai/queue/changed"),
    ("grok_question", 22, "_x.ai/queue/changed"),
    ("grok_question", 66, "_x.ai/session_notification"),
    ("grok_question", 131, "_x.ai/session_notification"),
    ("grok_question", 133, "_x.ai/session_notification"),
    ("grok_question", 135, "_x.ai/session_notification"),
    ("grok_question", 137, "_x.ai/session_notification"),
    ("grok_question", 138, "_x.ai/session_notification"),
    ("grok_question", 139, "_x.ai/ask_user_question"),
    ("grok_question", 141, "_x.ai/session_notification"),
    ("grok_question", 178, "_x.ai/session_notification"),
    ("grok_question", 180, "_x.ai/session_notification"),
    ("grok_question", 182, "_x.ai/session_notification"),
    ("grok_question", 184, "_x.ai/session_notification"),
    ("grok_question", 228, "_x.ai/session_notification"),
    ("grok_question", 230, "_x.ai/session_notification"),
    ("grok_question", 232, "_x.ai/session_notification"),
    ("grok_question", 236, "_x.ai/session_notification"),
    ("grok_question", 446, "_x.ai/session_notification"),
    ("grok_question", 447, "_x.ai/queue/changed"),
    ("grok_question", 448, "_x.ai/session_notification"),
    ("grok_question", 449, "_x.ai/session/prompt_complete"),
    ("grok_question", 450, "_x.ai/sessions/changed"),
    // Grok's own notices, in the order they came in the recorded read (`grok_read`): its setup phases, its servers and queue, the interaction notices, the usage and the end of the turn (b5361).
    ("grok_read", 2, "_x.ai/session/setup"),
    ("grok_read", 3, "_x.ai/session/setup"),
    ("grok_read", 4, "_x.ai/session/setup"),
    ("grok_read", 5, "_x.ai/session/setup"),
    ("grok_read", 6, "_x.ai/session/setup"),
    ("grok_read", 7, "_x.ai/mcp/servers_updated"),
    ("grok_read", 8, "_x.ai/session/setup"),
    ("grok_read", 9, "_x.ai/session/setup"),
    ("grok_read", 10, "_x.ai/session/setup"),
    ("grok_read", 12, "_x.ai/session/setup"),
    ("grok_read", 13, "_x.ai/session/setup"),
    ("grok_read", 14, "_x.ai/session/setup"),
    ("grok_read", 15, "_x.ai/session/setup"),
    ("grok_read", 16, "_x.ai/mcp_initialized"),
    ("grok_read", 19, "_x.ai/sessions/changed"),
    ("grok_read", 20, "_x.ai/queue/changed"),
    ("grok_read", 21, "_x.ai/queue/changed"),
    ("grok_read", 22, "_x.ai/session_notification"),
    ("grok_read", 52, "_x.ai/session_notification"),
    ("grok_read", 54, "_x.ai/session_notification"),
    ("grok_read", 56, "_x.ai/session_notification"),
    ("grok_read", 58, "_x.ai/session_notification"),
    ("grok_read", 101, "_x.ai/session_notification"),
    ("grok_read", 102, "_x.ai/queue/changed"),
    ("grok_read", 103, "_x.ai/session_notification"),
    ("grok_read", 104, "_x.ai/session/prompt_complete"),
    ("grok_read", 105, "_x.ai/sessions/changed"),
    ("grok_title", 2, "_x.ai/session/setup"),
    ("grok_title", 3, "_x.ai/session/setup"),
    ("grok_title", 4, "_x.ai/session/setup"),
    ("grok_title", 5, "_x.ai/session/setup"),
    ("grok_title", 6, "_x.ai/session/setup"),
    ("grok_title", 7, "_x.ai/mcp/servers_updated"),
    ("grok_title", 8, "_x.ai/session/setup"),
    ("grok_title", 9, "_x.ai/session/setup"),
    ("grok_title", 10, "_x.ai/session/setup"),
    ("grok_title", 12, "_x.ai/session/setup"),
    ("grok_title", 13, "_x.ai/session/setup"),
    ("grok_title", 14, "_x.ai/session/setup"),
    ("grok_title", 15, "_x.ai/session/setup"),
    ("grok_title", 16, "_x.ai/mcp_initialized"),
    ("grok_title", 20, "_x.ai/sessions/changed"),
    ("grok_title", 21, "_x.ai/queue/changed"),
    ("grok_title", 22, "_x.ai/queue/changed"),
    ("grok_title", 26, "_x.ai/session_notification"),
    ("grok_title", 27, "_x.ai/queue/changed"),
    ("grok_title", 28, "_x.ai/session_notification"),
    ("grok_title", 29, "_x.ai/session/prompt_complete"),
    ("grok_title", 30, "_x.ai/sessions/changed"),
    ("grok_title", 32, "_x.ai/session_notification"),
];

/// The lines that the schema does not take, read once: (source, line, method, the words of the checker). The first column says what the
/// engine does with it.
///
/// The words count the kinds of `session/update` that the copy has, and list them. The copy of SDK 2.12.0 has nineteen, five more than the one of 2.6.0 had
/// (`plan_update`, `plan_removed`, `subagent_update`, `session_message` and `session_message_chunk`), so each row that says "14 variants" or lists the kinds
/// was mended to those numbers and that list when the copy was taken; the lines themselves, and what the engine does with them, did not change.
const KNOWN: &[(&str, usize, &str, &str)] = &[
    // Codex's trace words a patch as a kind of its own: the schema has `edit`; `dialect.rs` reads the tool by its name and its input.
    ("codex_patch", 3, "session/update", "params.update: none of the 19 variants fits: the tool_call one: kind wants one of \"read\", \"edit\", \"delete\", \"move\", \"search\", \"execute\", \"think\", \"fetch\", \"switch_mode\" or \"other\", got \"patch\""),
    // Codex's trace tells its tokens as OpenAI does (`usage.input_tokens`), the schema has `used` and `size`; `wire.rs` reads both.
    ("codex_patch", 5, "session/update", "params.update: none of the 19 variants fits: the usage_update one wants \"used\""),
    // omp's own updates, taken from its stand-in: the engine reads `subagent_progress`, `task_done` and a `cost` of its own shape.
    ("omp_subagent", 4, "session/update", "params.update.sessionUpdate: wants one of \"user_message_chunk\", \"agent_message_chunk\", \"agent_thought_chunk\", \"tool_call\", \"tool_call_update\", \"plan\", \"plan_update\", \"plan_removed\", \"available_commands_updat…\", \"current_mode_update\", \"config_option_update\", \"session_info_update\", \"usage_update\", \"notice\", \"compaction_update\", \"compaction_summary_chunk\", \"subagent_update\", \"session_message\" or \"session_message_chunk\", got \"subagent_progress\""),
    ("omp_subagent", 7, "session/update", "params.update.cost: none of the 2 variants fits: the Cost one wants \"amount\""),
    ("omp_subagent", 8, "session/update", "params.update.sessionUpdate: wants one of \"user_message_chunk\", \"agent_message_chunk\", \"agent_thought_chunk\", \"tool_call\", \"tool_call_update\", \"plan\", \"plan_update\", \"plan_removed\", \"available_commands_updat…\", \"current_mode_update\", \"config_option_update\", \"session_info_update\", \"usage_update\", \"notice\", \"compaction_update\", \"compaction_summary_chunk\", \"subagent_update\", \"session_message\" or \"session_message_chunk\", got \"task_done\""),
];

fn deviations() -> Vec<Judged> {
    everything().into_iter().filter(|judged| !matches!(judged.verdict, Verdict::Valid | Verdict::Extension)).collect()
}

#[test]
fn every_line_of_every_recorded_source_is_judged() {
    let all = everything();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for judged in &all {
        match counts.iter_mut().find(|(source, _)| *source == judged.source) {
            Some((_, count)) => *count += 1,
            None => counts.push((judged.source.clone(), 1)),
        }
    }
    let wanted: Vec<(String, usize)> = JUDGED.iter().map(|(source, count)| (source.to_string(), *count)).collect();
    assert_eq!(counts, wanted, "the sources that were read and how many lines of each an agent sent (a wire recorded again or a trace added moves a row)");
    assert!(all.iter().any(|judged| judged.what == "refusal"), "pi's refusal of a session without a sign-in is a line the table reads");
    for what in ["answer", "notice"] {
        assert!(all.iter().any(|judged| judged.what == what), "an agent's {what} is a line the table reads");
    }
}

#[test]
fn what_the_agents_said_fits_the_schema_but_for_the_lines_that_are_read() {
    let wanted: Vec<(String, usize, String, String)> =
        KNOWN.iter().map(|(source, line, method, words)| (source.to_string(), *line, method.to_string(), words.to_string())).collect();
    let found: Vec<(String, usize, String, String)> =
        deviations().into_iter().map(|judged| (judged.source, judged.line, judged.method, judged.verdict.to_string())).collect();
    assert_eq!(found, wanted, "a line of an agent that the schema does not take: read it, mend the engine or add the row with its reason");
}

#[test]
fn the_lines_in_an_agents_own_words_are_the_ones_that_are_named() {
    let said: Vec<(String, usize, String)> = everything()
        .into_iter()
        .filter(|judged| judged.verdict == Verdict::Extension)
        .map(|judged| (judged.source, judged.line, judged.method))
        .collect();
    let wanted: Vec<(String, usize, String)> = EXTENSIONS_SAID.iter().map(|(source, line, method)| (source.to_string(), *line, method.to_string())).collect();
    assert_eq!(said, wanted);
    for (_, _, method) in &wanted {
        assert!(method.starts_with('_'), "{method}: only an agent's own namespace is let through as an extension");
    }
}

#[test]
fn no_line_of_a_real_agent_needs_the_unstable_schema() {
    for judged in everything() {
        assert_ne!(judged.verdict, Verdict::Unstable, "{} line {}: {} needs the unstable copy", judged.source, judged.line, judged.method);
    }
}

#[test]
fn the_wires_of_the_real_agents_hold_no_line_that_the_stable_schema_refuses() {
    let wires = acp_wires();
    assert!(wires.len() >= 7, "the seven ACP wires of fix128 are read: {}", wires.len());
    for wire in &wires {
        for judged in judged_wire(wire) {
            assert!(
                matches!(judged.verdict, Verdict::Valid | Verdict::Extension),
                "{} line {} ({} {}): {}",
                judged.source,
                judged.line,
                judged.what,
                judged.method,
                judged.verdict
            );
        }
    }
}
