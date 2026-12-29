//! What the other ten agents of the registry tell of their sessions, read through the real engine from the starts that were recorded of them (`vendors::session_actions`).
//!
//! Claude Code, Codex and omp have tests of their own (`said.rs`, `vendors/session_actions/tests`). The rest of the registry is Pi, Cursor, OpenCode, Gemini, Grok, dsh, Droid, Hermes,
//! Antigravity and Devin. Each file here asks one thing of all ten: what a start says (`starts`), what the view of a session comes to and what it leaves unknown (`record`), going back to a
//! session and branching from it (`sessions`), what the engine sends for the way that the view names (`turns`), what goes along with a message and
//! what is called voice (`files_voice`), and what the view does when a Thread is taken to another agent, a program is begun again or the Computer changes (`switches`).
//! Recordings and the stand-ins of Cursio's two bridges only: no agent is started and nothing that costs is sent.

// What the Thread's strip offers is the window's (`chat_ui`), which the headless build does not have.
#[cfg(feature = "gui")]
pub mod branch_lifecycle;
#[cfg(test)]
mod child_routes;
#[cfg(test)]
mod files_voice;
#[cfg(test)]
mod record;
#[cfg(test)]
mod sessions;
#[cfg(test)]
mod starts;
#[cfg(test)]
mod switches;
#[cfg(test)]
mod turns;

use super::*;
use crate::acp::dsh_sdk::DshSdkBridge;
use crate::acp::pi_rpc::PiRpcBridge;
use crate::acp::wire::Message;
use crate::chat::ChatLog;
use crate::vendors::session_actions::{Ability, Action, Block, Evidence, Live, Said, SessionActions, Target};
use crate::vendors::thread_caps::tests::start_of;
use crate::vendors::VendorId;

/// The three agents that the shared view was first made for: they have tests of their own.
pub(super) const PRIMARY: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Omp];

/// The cards of the registry that those tests do not cover, in the order of the Settings Agents page.
pub(super) fn others() -> Vec<VendorId> {
    crate::vendors::all().iter().copied().filter(|card| !PRIMARY.contains(card)).collect()
}

/// How the program that a line starts is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Road {
    /// The agent's own program speaks the protocol on its standard streams (`cursor-agent acp`, `gemini --acp`).
    OwnProgram,
    /// A program of another maker speaks it in front of the agent (`npx pi-acp`).
    Adapter,
    /// Cursio speaks the agent's own protocol and answers the Thread in the Agent Client Protocol (`pi --mode rpc`, dsh over its SDK).
    Bridge,
}

/// The road that a line is on, read as the app reads it.
pub(super) fn road_of(command: &[String]) -> Road {
    let sdk = VendorId::Dsh.spec().acp_quirks.sdk_route().is_some_and(|route| route.is_on(command));
    if sdk || crate::vendors::pi::is_rpc_line(command) {
        return Road::Bridge;
    }
    match command.first().map(|program| program.rsplit('/').next().unwrap_or(program)) {
        Some("npx" | "bunx" | "pnpx") => Road::Adapter,
        _ => Road::OwnProgram,
    }
}

/// The line that starts the agent of `card` when nothing says another: its card's own.
pub(super) fn line_of(card: VendorId) -> Vec<String> {
    card.spec().default_acp_command.expect("every card of the ten has a line that starts it").split_whitespace().map(str::to_string).collect()
}

/// The line of Pi's own protocol, which a Thread of Pi takes where nothing says the adapter (`vendors::pi::DEFAULT_ROUTE`).
pub(super) fn pi_rpc_line() -> Vec<String> {
    ["pi", "--mode", "rpc"].map(str::to_string).to_vec()
}

/// The line of dsh on its SDK route, which is off until a person turns it on.
pub(super) fn dsh_sdk_line() -> Vec<String> {
    ["dsh", "--profile", "sdk"].map(str::to_string).to_vec()
}

/// A start that was recorded of an agent, and what the view of the session that it begins says at rest.
pub(super) struct Recorded {
    pub(super) card: VendorId,
    /// The program and its version, as the answer names them.
    pub(super) label: &'static str,
    /// The file of the recording that holds the answer to `initialize`.
    pub(super) file: &'static str,
    /// The cells of `COLUMNS` for a session that is up and idle: `record::legend`.
    pub(super) at_rest: &'static str,
}

/// The starts, one for each way that an agent's answer differs: a program that is newer or older than another says other things, and the view follows what each said.
pub(super) const RECORDED: [Recorded; 16] = [
    //                                                                                                  resume fork  fork@ steer sfile pics  once  alw   deny  quest stop  native conv
    Recorded { card: VendorId::Pi, label: "pi-acp 0.0.34", file: "core/src/vendors/traces/pi/pi_first.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s N.r N.r N.r ? Y.r ? N.o" },
    Recorded { card: VendorId::Pi, label: "pi-acp 0.73.1", file: "core/src/vendors/traces/pi/pi_todo.jsonl", at_rest: "N.s N.s N.s N.r N.r Y.s N.r N.r N.r ? Y.r ? N.o" },
    Recorded { card: VendorId::Cursor, label: "cursor unified", file: "core/src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Cursor, label: "cursor-agent 0.50.0", file: "core/src/vendors/traces/cursor/cursor_read.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    // Mended to the new fact: the questions of OpenCode and Devin are a yes at each of their starts, because a form that each really asked is replayed (`recorded_questions.rs`).
    Recorded { card: VendorId::OpenCode, label: "OpenCode 2.4.5", file: "core/src/vendors/traces/opencode/opencode_helpers.jsonl", at_rest: "Y.s Y.s N.r Y.s Y.s Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::OpenCode, label: "OpenCode 1.19.5", file: "core/src/acp/tests/captures/opencode-1.19.5-long-command.jsonl", at_rest: "Y.s Y.s N.r N.s N.s Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::OpenCode, label: "opencode 1.2.15", file: "core/src/vendors/traces/opencode/opencode_bash.jsonl", at_rest: "Y.s N.s N.s N.s N.s Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Gemini, label: "gemini-cli 0.68.0", file: "core/src/acp/tests/captures/gemini-0.68.0-edit-permission.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Gemini, label: "gemini-cli 0.73.0", file: "core/src/acp/tests/captures/gemini-2026-12-11-edit.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Grok, label: "grok", file: "core/src/vendors/traces/grok/grok_helper.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Dsh, label: "deepseek-harness-acp 0.0.1", file: "core/src/acp/tests/wires/dsh-0.0.1-handshake.jsonl", at_rest: "Y.s N.s N.s N.r N.r N.s W.r N.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Droid, label: "@factory/cli 1.25.0", file: "core/src/vendors/traces/droid/droid_helper.jsonl", at_rest: "Y.s Y.s N.r Y.s Y.s Y.s W.r W.r W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Hermes, label: "hermes-agent 0.23.2", file: "core/src/vendors/traces/hermes/hermes_attachments.jsonl", at_rest: "Y.s Y.s N.r N.r N.r Y.s W.r ? W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Hermes, label: "hermes-agent 1.0.0", file: "core/src/acp/tests/captures/hermes-1.0.0-edit.jsonl", at_rest: "Y.s Y.s N.r N.r N.r Y.s W.r ? W.r Y.r Y.r ? N.o" },
    Recorded { card: VendorId::Antigravity, label: "Antigravity ACP Server 1.5.14", file: "core/src/vendors/traces/antigravity/antigravity_helper.jsonl", at_rest: "Y.s N.s N.s N.r N.r Y.s W.r N.r W.r ? Y.r ? N.o" },
    Recorded { card: VendorId::Devin, label: "affogato 3000.14.30821", file: "core/src/vendors/traces/devin/devin_helper.jsonl", at_rest: "Y.s N.s N.s Y.s Y.s Y.s W.r W.r W.r Y.r Y.r ? N.o" },
];

/// Cursio's two bridges, which answer `initialize` in the agent's place, and what the view says of a session that begins on each.
pub(super) const BRIDGED: [(VendorId, &str, &str); 2] = [
    (VendorId::Pi, "pi --mode rpc", "Y.r Y.r Y.r Y.r Y.r Y.r N.r N.r N.r ? Y.r ? N.o"),
    (VendorId::Dsh, "dsh --profile sdk", "Y.r N.r N.r Y.r Y.r Y.r W.r N.r W.r Y.r Y.r ? N.o"),
];

/// The answer to `initialize` that the bridge of Cursio for `card` gives in the agent's place.
pub(super) fn bridge_answer(card: VendorId) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1}}).to_string();
    let (_, to_engine) = match card {
        VendorId::Pi => PiRpcBridge::new().from_engine(&request),
        VendorId::Dsh => DshSdkBridge::new().hear_engine(&request),
        other => panic!("{other:?} has no bridge of Cursio's"),
    };
    to_engine
        .into_iter()
        .find_map(|message| match message {
            Message::Response { result: Ok(answer), .. } => Some(answer),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the bridge of {card:?} answered `initialize`"))
}

/// The answer to `initialize` of a recorded start.
pub(super) fn recorded_answer(file: &str) -> Value {
    let (answer, _) = start_of(file);
    assert!(!answer.is_null(), "{file} holds an answer to `initialize`");
    answer
}

/// A Thread that the engine has begun, as a window is told of it.
pub(super) struct Started {
    /// Everything that the window was told, in order.
    pub(super) told: Vec<chat::Event>,
    /// The log that a window makes of it.
    pub(super) log: ChatLog,
    /// What the agent said of itself in this run: the last `Said` that the window was told.
    pub(super) said: Said,
}

impl Started {
    /// The view of the session that is in front, with the Thread as `live` says it is.
    pub(super) fn view(&self, live: Live) -> SessionActions {
        self.log.session_actions(Target::default(), live)
    }

    /// The same, for a session that is up and has nothing at work and nothing asked.
    pub(super) fn at_rest(&self) -> SessionActions {
        self.view(Live::idle())
    }
}

/// Every `Said` that a window was told, in order.
pub(super) fn declared(told: &[chat::Event]) -> Vec<Said> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Declared { said } => Some(said.clone()),
            _ => None,
        })
        .collect()
}

/// A Thread begun with `command`, whose agent answers `initialize` with `answer` and then opens a session; `first` is the message that the Thread begins with, which puts a turn at
/// work. What the engine asked is asked of the real engine: only the agent's words are given. What it told is still there to be heard.
pub(super) fn open(command: &[String], answer: &Value, first: Option<&str>) -> Talk {
    let mut talk = Talk::new(Options { command: command.to_vec(), prompt: first.map(str::to_string), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize", "the engine begins with `initialize`: {command:?}");
    let id = talk.sent[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer}));
    // The session is opened where the engine asks for one: a start that needs a sign-in first has none, and the window still knows what the agent said.
    let session = talk.sent.iter().find(|sent| sent["method"] == "session/new").map(|sent| sent["id"].clone());
    if let Some(id) = session {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
    }
    talk
}

/// A Thread begun with `command` and nothing at work, as a window is told of it.
pub(super) fn begin(command: &[String], answer: &Value) -> Started {
    let told = open(command, answer, None).heard();
    let mut log = ChatLog::default();
    for event in &told {
        log.apply(event.clone());
    }
    let said = declared(&told).pop().unwrap_or_else(|| panic!("the window was told what the agent said: {command:?}"));
    Started { told, log, said }
}

/// The line that reaches the agent of `card` over Cursio's own bridge.
pub(super) fn bridge_line(card: VendorId) -> Vec<String> {
    match card {
        VendorId::Pi => pi_rpc_line(),
        VendorId::Dsh => dsh_sdk_line(),
        other => panic!("{other:?} has no bridge of Cursio's"),
    }
}

/// Every start that the view is read of: what it is called, the card, the line that began it and the answer to `initialize` that the agent (or the bridge in its place) gave. The recordings
/// are each begun on the line of their card, and the two bridges on the lines that reach them.
pub(super) fn every_answer() -> Vec<(String, VendorId, Vec<String>, Value)> {
    let mut all: Vec<(String, VendorId, Vec<String>, Value)> =
        RECORDED.iter().map(|start| (start.label.to_string(), start.card, line_of(start.card), recorded_answer(start.file))).collect();
    all.extend(BRIDGED.iter().map(|(card, label, _)| (label.to_string(), *card, bridge_line(*card), bridge_answer(*card))));
    all
}

/// Every start, begun and with nothing at work.
pub(super) fn every_start() -> Vec<(String, VendorId, Started)> {
    every_answer().into_iter().map(|(label, card, line, answer)| (label, card, begin(&line, &answer))).collect()
}

/// What an answer to `initialize` says of its sessions, read from its words alone, so that the engine's reading is held to another one.
pub(super) struct Words {
    pub(super) load: bool,
    pub(super) resume: bool,
    pub(super) fork: bool,
    pub(super) image: bool,
    pub(super) audio: bool,
    pub(super) embedded: bool,
    pub(super) steering: bool,
}

pub(super) fn words_of(answer: &Value) -> Words {
    let can = &answer["agentCapabilities"];
    let sessions = &can["sessionCapabilities"];
    let yes = |value: &Value| value.as_bool() == Some(true);
    Words {
        load: yes(&can["loadSession"]),
        resume: !sessions["resume"].is_null(),
        fork: sessions["fork"].is_object(),
        image: yes(&can["promptCapabilities"]["image"]),
        audio: yes(&can["promptCapabilities"]["audio"]),
        embedded: yes(&can["promptCapabilities"]["embeddedContext"]),
        steering: yes(&answer["_meta"]["steering"]["supported"]),
    }
}

/// The last single fact of a kind that the window was told.
pub(super) fn last_fact(told: &[chat::Event], pick: impl Fn(&chat::Event) -> Option<bool>) -> Option<bool> {
    told.iter().rev().find_map(pick)
}

/// The cells that a row of the tables above says, in order: the view of a session as a person meets it.
pub(super) const COLUMNS: [Action; 13] = [
    Action::Resume,
    Action::Fork,
    Action::ForkAtMessage,
    Action::Steer,
    Action::SteerFiles,
    Action::Pictures,
    Action::AllowOnce,
    Action::AllowAlways,
    Action::Deny,
    Action::Questions,
    Action::Cancel,
    Action::NativeCall,
    Action::Conversation,
];

/// One cell of the view in the short words of the tables: `Y` is confirmed, `N` is known not to be there, `?` is unknown and `W` is there and waits for a permission to be asked. After the dot is what shows
/// it: `s` the agent's word in this run, `r` the card's record or Cursio's audit of a bridge, `o` Cursio itself, `x` what the agent did or refused in this run. A block that is not `W` is its name.
pub(super) fn token(ability: Ability) -> String {
    let shown = |evidence: Evidence| match evidence {
        Evidence::Said => 's',
        Evidence::Seen => 'x',
        Evidence::Recorded => 'r',
        Evidence::Ours => 'o',
    };
    match ability {
        Ability::Confirmed(evidence) => format!("Y.{}", shown(evidence)),
        Ability::Unsupported(evidence) => format!("N.{}", shown(evidence)),
        Ability::Unknown => "?".to_string(),
        Ability::Blocked(Block::NoPermissionAsked, evidence) => format!("W.{}", shown(evidence)),
        Ability::Blocked(block, evidence) => format!("{block:?}.{}", shown(evidence)),
    }
}

/// The view as a row of `COLUMNS`.
pub(super) fn row_of(view: &SessionActions) -> String {
    COLUMNS.iter().map(|action| token(view.get(*action))).collect::<Vec<_>>().join(" ")
}

/// Holds the view to a row of a table, and says every cell that differs.
pub(super) fn assert_row(what: &str, view: &SessionActions, expected: &str) {
    let want: Vec<&str> = expected.split_whitespace().collect();
    assert_eq!(want.len(), COLUMNS.len(), "{what}: the table has a cell for each of {:?}", COLUMNS);
    let wrong: Vec<String> = COLUMNS
        .iter()
        .zip(&want)
        .filter_map(|(action, want)| {
            let got = token(view.get(*action));
            (got != *want).then(|| format!("  {action:?}: the view says {got}, the table says {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{what}:\n{}", wrong.join("\n"));
}
