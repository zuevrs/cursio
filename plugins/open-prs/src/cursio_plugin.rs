// cursio-plugin-sdk: 1.1 (cursio 0.1.0)
//! Single-file Rust SDK for Cursio plugins.
//!
//! A Cursio plugin is a standalone program that the session server starts beside itself and
//! talks to over `stdin` and `stdout` with newline-delimited JSON-RPC 2.0 messages. This file
//! is copied into each Rust plugin by `cursio plugin new <id>` (`src/cursio_plugin.rs`) so a
//! plugin needs only `serde` and `serde_json` in its `Cargo.toml` and builds offline from the
//! local Cargo cache.
//!
//! Every call from the host (`init`, `command`, `event`) runs synchronously on a `Plugin`
//! implementation with a `&mut Ctx` that can call back into the host (`panes.*`, `agents.*`,
//! `kv.*`, `settings.get`, `log`, `ui.*`) over the same stdio pipes before returning its reply.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::io::{self, BufRead, Write};

/// Wire protocol version spoken by this SDK and checked during `init`.
pub const PROTOCOL_VERSION: u32 = 1;

/// SDK header version stamped on line 1 of this file for `cursio plugin doctor`: its MAJOR number.
pub const SDK_VERSION: u32 = 1;

/// The MINOR number of the same stamp (`1.1` is MAJOR 1 and MINOR 1): a method that is new in this file raises it.
pub const SDK_MINOR: u32 = 1;

/// Maximum bytes in a single JSON-RPC line on `stdin` or `stdout` (`256 KiB`).
/// Lines above this bound are rejected before allocating an unbounded buffer.
pub const MAX_LINE_BYTES: usize = 256 * 1024;

/// Error code when a call is refused by security policy or ownership checks.
pub const ERR_REFUSED: &str = "refused";
/// Error code when `panes.send` is held because a person was typing in the pane recently.
pub const ERR_BUSY_TYPING: &str = "busy_typing";
/// Error code when a manifest, KV store, or spawn budget cap is reached.
pub const ERR_CAP_REACHED: &str = "cap_reached";
/// Error code when a JSON-RPC method or command name is not recognised.
pub const ERR_UNKNOWN_METHOD: &str = "unknown_method";
/// Error code when request parameters are missing or malformed.
pub const ERR_BAD_PARAMS: &str = "bad_params";
/// Error code when a call exceeds its wall-clock budget.
pub const ERR_TIMEOUT: &str = "timeout";
/// Error code when a plugin tries to control a pane it did not start.
pub const ERR_NOT_YOURS: &str = "not_yours";

fn default_protocol() -> u32 {
    PROTOCOL_VERSION
}

fn default_true() -> bool {
    true
}

/// Structured JSON-RPC error returned by host calls or by a plugin handler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Error {
    /// Short machine-readable error code (`refused`, `bad_params`, `timeout`, ...).
    pub code: String,
    /// Human-readable one-line explanation shown in logs or toasts.
    pub message: String,
}

impl Error {
    /// Creates an error with an explicit code and message.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }

    /// Creates a `refused` error when an action is not permitted.
    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(ERR_REFUSED, message)
    }

    /// Creates a `bad_params` error when input fields are missing or invalid.
    pub fn bad_params(message: impl Into<String>) -> Self {
        Self::new(ERR_BAD_PARAMS, message)
    }

    /// Creates an `unknown_method` error when a command or method is not supported.
    pub fn unknown_method(message: impl Into<String>) -> Self {
        Self::new(ERR_UNKNOWN_METHOD, message)
    }

    /// Creates a `timeout` error when an operation took too long.
    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(ERR_TIMEOUT, message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::new("plugin_error", message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Self::new("plugin_error", message)
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::new("io_error", err.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::new(ERR_BAD_PARAMS, err.to_string())
    }
}

// ---- JSON-RPC wire envelopes ------------------------------------------------------------------

/// Outgoing or incoming JSON-RPC request or notification line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcRequest {
    /// Request correlation identifier; `None` for one-way notifications such as `event`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    /// Method name (`init`, `command`, `event`, `ui.rail.set`, ...).
    pub method: String,
    /// Method parameters object.
    #[serde(default)]
    pub params: Value,
}

/// Outgoing or incoming JSON-RPC response line paired with a request `id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcResponse {
    /// Request correlation identifier echoed from the matching `RpcRequest`.
    pub id: Value,
    /// Successful result payload when `error` is `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Structured error when the call failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

// ---- Visual tones & declarations --------------------------------------------------------------

/// Semantic colour tone mapped by the window to the active theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Good,
    Warn,
    Bad,
    Info,
}

impl Tone {
    /// Lowercase wire word for this tone.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Accent => "accent",
            Self::Good => "good",
            Self::Warn => "warn",
            Self::Bad => "bad",
            Self::Info => "info",
        }
    }
}

/// Live status chip shown for a plugin in the rail and window status bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailChip {
    /// Stable slot identifier within the plugin.
    pub id: String,
    /// Short text shown inside the chip.
    #[serde(alias = "title")]
    pub label: String,
    /// Optional semantic colour tone (`neutral` when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    /// Optional plugin command id triggered when the person clicks the chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl RailChip {
    /// Creates a rail chip with the given slot id and label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), tone: None, command: None }
    }

    /// Sets the semantic colour tone of the chip.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets the plugin command id invoked when the chip is clicked.
    pub fn command(mut self, command: impl Into<String>) -> Self {
        self.command = Some(command.into());
        self
    }
}

/// Palette command contributed by a plugin (`⌘P`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Identifier passed back to `Plugin::command` when chosen.
    pub id: String,
    /// Human-readable title shown in the command palette.
    pub title: String,
    /// Additional search words matched by the palette ranker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    /// Optional short subtitle explaining what the command does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl CommandSpec {
    /// Creates a command specification with an id and palette title.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), keywords: Vec::new(), description: None }
    }

    /// Adds search keywords for the palette ranker.
    pub fn keywords<I, S>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the subtitle description shown in the palette.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// Right-hand dock panel contributed by a plugin (`Files | Changes | <Panel>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelSpec {
    /// Stable panel slot identifier within the plugin.
    pub id: String,
    /// Segment label shown in the right-hand dock header.
    pub title: String,
}

impl PanelSpec {
    /// Creates a panel specification with an id and header title.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into() }
    }
}

/// Live state of a plugin panel pushed via `ui.panel.set`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelState {
    /// Panel slot identifier matching `PanelSpec::id`.
    pub id: String,
    /// Optional updated title for the dock segment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Declarative `tsp` surface JSON built with [`Doc`] and [`Node`].
    #[serde(default)]
    pub content: Value,
}

// ---- Handshake, commands, and events ----------------------------------------------------------

/// Parameters passed by the host to `Plugin::init` right after the process starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Init {
    /// Wire protocol version spoken by the host (`1`).
    pub protocol: u32,
    /// Plugin identifier (`[a-z0-9][a-z0-9_-]{0,31}`).
    pub id: String,
    /// Absolute path to the plugin's directory (`~/.config/cursio/plugins/<id>`).
    pub dir: String,
    /// Absolute path to the plugin's persistent data directory (`<data_dir>/plugins/<id>`).
    pub data_dir: String,
    /// Effective settings merged from `plugin.toml` defaults and `[plugin.<id>]` in `config.toml`.
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
    /// Machine name when running on a remote session server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

impl Init {
    /// Looks up a raw setting value by key.
    pub fn setting(&self, key: &str) -> Option<&Value> {
        self.settings.get(key)
    }

    /// Looks up a string setting by key.
    pub fn setting_str(&self, key: &str) -> Option<&str> {
        self.settings.get(key).and_then(Value::as_str)
    }

    /// Looks up a boolean setting by key.
    pub fn setting_bool(&self, key: &str) -> Option<bool> {
        self.settings.get(key).and_then(Value::as_bool)
    }

    /// Looks up a numeric setting by key.
    pub fn setting_f64(&self, key: &str) -> Option<f64> {
        self.settings.get(key).and_then(Value::as_f64)
    }
}

/// Reply returned from `Plugin::init` declaring initial registrations and event subscriptions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitReply {
    /// Wire protocol version spoken by the plugin (`1`).
    #[serde(default = "default_protocol")]
    pub protocol: u32,
    /// Dynamic commands registered in addition to `plugin.toml`.
    #[serde(default)]
    pub commands: Vec<CommandSpec>,
    /// Initial rail chips shown as soon as `init` completes.
    #[serde(default, alias = "rail")]
    pub rail_chips: Vec<RailChip>,
    /// Dynamic panels registered in addition to `plugin.toml`.
    #[serde(default)]
    pub panels: Vec<PanelSpec>,
    /// Event names (`pane_started`, `agent_state`, ...) the plugin wants to receive.
    #[serde(default)]
    pub events: Vec<String>,
}

impl Default for InitReply {
    fn default() -> Self {
        Self::new()
    }
}

impl InitReply {
    /// Creates an empty `init` reply for protocol version 1.
    pub fn new() -> Self {
        Self {
            protocol: PROTOCOL_VERSION,
            commands: Vec::new(),
            rail_chips: Vec::new(),
            panels: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Subscribes to additional host event names (`pane_started`, `pane_exited`, `agent_state`,
    /// `subagent_wake`, `command_started`, `command_finished`, `cwd_changed`).
    pub fn with_events<I, S>(mut self, events: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.events.extend(events.into_iter().map(Into::into));
        self
    }

    /// Registers an initial rail chip during the `init` handshake.
    pub fn with_rail_chip(mut self, chip: RailChip) -> Self {
        self.rail_chips.push(chip);
        self
    }

    /// Registers an additional palette command during the `init` handshake.
    pub fn with_command(mut self, command: CommandSpec) -> Self {
        self.commands.push(command);
        self
    }

    /// Registers an additional right-dock panel during the `init` handshake.
    pub fn with_panel(mut self, panel: PanelSpec) -> Self {
        self.panels.push(panel);
        self
    }
}

/// Parameters of a `command` request from the host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCall {
    /// Identifier of the command invoked by the user.
    pub id: String,
    /// Focused pane id when the command was invoked, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
}

/// Reply payload of a `command` request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandReply {
    /// True when the command succeeded.
    #[serde(default = "default_true")]
    pub ok: bool,
    /// Optional human-readable status message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Notification sent by the session server when a subscribed workspace event happens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// A new terminal or agent pane started.
    PaneStarted {
        pane: u32,
        ts: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        #[serde(default)]
        process: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<u32>,
    },
    /// A pane's foreground process exited with `code`.
    PaneExited {
        pane: u32,
        ts: u64,
        code: i32,
    },
    /// A coding agent reported a state transition (`working`, `waiting`, `done`, `error`).
    AgentState {
        pane: u32,
        ts: u64,
        state: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activity: Option<String>,
    },
    /// A child agent woke its parent pane because it needs input or finished.
    SubagentWake {
        #[serde(alias = "parent")]
        pane: u32,
        child: u32,
        ts: u64,
        #[serde(default, alias = "wake")]
        wake_kind: String,
        #[serde(default)]
        summary: String,
    },
    /// Shell integration (`OSC 133`) marked the start of a foreground command.
    CommandStarted {
        pane: u32,
        ts: u64,
    },
    /// Shell integration (`OSC 133`) marked the end of a foreground command.
    CommandFinished {
        pane: u32,
        ts: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
    },
    /// A pane reported a new working directory (`OSC 7` or procinfo).
    CwdChanged {
        pane: u32,
        ts: u64,
        cwd: String,
    },
}

// ---- Host-call parameter and reply types ------------------------------------------------------

/// Reply to `host.info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfo {
    /// Package version of the running Cursio server (`CARGO_PKG_VERSION`).
    pub cursio_version: String,
    /// Build stamp (`CURSIO_BUILD`) of the running Cursio server.
    pub cursio_build: String,
    /// Wire protocol version (`1`).
    pub protocol: u32,
    /// Whether the server was started with `--safe` (`CURSIO_SAFE=1`).
    pub safe_mode: bool,
    /// Remote machine name, or `None` for the local session server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// Summary of one open pane returned by `panes.list`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pane {
    /// Pane identifier (`1`, `2`, ...).
    pub id: u32,
    /// Process id of the pane's shell or agent.
    #[serde(default)]
    pub pid: u32,
    /// Terminal width in character cells when included by the host.
    #[serde(default)]
    pub cols: u16,
    /// Terminal height in character cells when included by the host.
    #[serde(default)]
    pub rows: u16,
    /// Scrollback line capacity when included by the host.
    #[serde(default)]
    pub scrollback: usize,
    /// Optional human/agent label assigned to the pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Foreground process name.
    #[serde(default)]
    pub process: String,
    /// Working directory of the pane when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Terminal window title reported by the program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Exit status code once the pane's process has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
    /// Short agent state word (`working`, `waiting`, `done`, `error`) when an agent is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Full structured agent status when included by the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Value>,
    /// Listening TCP ports when included by the host.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<u16>,
    /// Parent pane that spawned this pane, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// Child panes spawned by this pane.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<u32>,
}

/// Wire wrapper for `panes.list`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PanesListReply {
    pub panes: Vec<Pane>,
}

/// Wire wrapper for `panes.focused`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneFocusedReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
}

/// Wire wrapper for `panes.read`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneReadReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
    pub text: String,
}

/// Wire wrapper for `panes.spawn` and `agents.start`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneSpawnReply {
    pub pane: u32,
}

/// Options for `Ctx::panes_spawn` (`panes.spawn`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnOpts {
    /// Optional pane label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional working directory for the new pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Optional shell command typed into the pane on start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Optional parent pane id for subtree grouping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// Optional idempotency token so duplicate calls reuse the same pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idem: Option<String>,
}

/// Options for `Ctx::agents_start` (`agents.start`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStartOpts {
    /// Optional pane label for the worker agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Optional working directory for the worker agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Optional agent command (`claude`, `codex`, `sh -c ...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Optional initial prompt sent to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Optional parent pane id (obeys the server's subagent depth and children caps).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    /// Optional idempotency token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idem: Option<String>,
}

impl AgentStartOpts {
    pub fn new(command: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            command: Some(command.into()),
            prompt: Some(prompt.into()),
            ..Self::default()
        }
    }
}

/// Options for `Ctx::agents_wait` (`agents.wait`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWaitOpts {
    /// Pane ids to watch.
    #[serde(default)]
    pub panes: Vec<u32>,
    /// Target states (`waiting`, `done`, `error`, `exited`); empty means any terminal/waiting state.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    /// When `true`, returns as soon as any listed pane matches; when `false`, waits for all.
    #[serde(default)]
    pub any: bool,
    /// Maximum wait time in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

/// Per-pane status entry inside [`AgentWaitReply`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWaitEntry {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Reply to `agents.wait`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWaitReply {
    #[serde(default)]
    pub panes: Vec<AgentWaitEntry>,
    #[serde(default)]
    pub timed_out: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Reply to `agents.answer`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAnswerReply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
}

/// Summary of an active agent pane returned by `agents.roster`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEntry {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default)]
    pub process: String,
    #[serde(default)]
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<u32>,
}

/// Structured manager roster when returned by `AgentsRosterResult`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RosterData {
    #[serde(default)]
    pub workers: Vec<Value>,
    #[serde(default)]
    pub ask_queue: Vec<Value>,
}

/// Reply to `agents.roster`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRoster {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<AgentEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roster: Option<RosterData>,
}

/// Diagnostic signals for a pane returned by `agents.explain`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PaneExplain {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_pane: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub child_panes: Vec<u32>,
    #[serde(default)]
    pub process: String,
    #[serde(default)]
    pub pid: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub child_pids: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_hook_event: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_hook_age_secs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_prompt_match: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ask: Option<String>,
    #[serde(default)]
    pub silence_secs: f64,
}

/// Wire wrapper for `agents.explain`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentsExplainReply {
    pub explained: Vec<PaneExplain>,
}

/// Wire wrapper for `kv.get`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KvGetReply {
    pub value: Option<Value>,
}

/// Wire wrapper for `settings.get`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsGetReply {
    pub settings: BTreeMap<String, Value>,
}

/// Generic `{ "ok": true }` reply returned by mutating host calls.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkReply {
    #[serde(default = "default_true")]
    pub ok: bool,
}

// ---- Declarative `tsp` surface builders (`Doc` and `Node`) ------------------------------------
// Note: `plugins_4_surfaces` may add additional surface node builders (`button`, `table`, etc.)
// to `Node` below.

/// Declarative `tsp` document builder for plugin panels (`ui.panel.set`) and code fences.
///
/// Produces a JSON object that `src/tsp.rs` parses both as an `Opened` surface snapshot
/// (`id`, `mode`, `listen`, `ops`) and as a root node tree (`id`, `k`, `p`, `c`).
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    id: String,
    mode: String,
    root: Node,
}

impl Doc {
    /// Wraps a root [`Node`] into a `tsp` document for the `"panel"` surface.
    pub fn new(root: Node) -> Self {
        Self { id: "panel".to_string(), mode: "inline".to_string(), root }
    }

    /// Sets the surface identifier (defaults to `"panel"`).
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// Sets the surface mode (`"inline"`, `"screen"`, or `"flow"`).
    pub fn mode(mut self, mode: impl Into<String>) -> Self {
        self.mode = mode.into();
        self
    }

    /// Returns a reference to the root [`Node`].
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Builds the `serde_json::Value` tree consumed by `src/tsp.rs` and `ui.panel.set`.
    pub fn to_value(&self) -> Value {
        let mut next_id = 1usize;
        let main_id = if self.id == "main" { "root" } else { "main" };
        let main_node = if self.root.kind == "col" && self.root.id.is_none() {
            self.root.clone().id(main_id)
        } else {
            Node::col([self.root.clone()]).id(main_id)
        };
        let main_val = main_node.to_numbered_value(Some(main_id), &mut next_id);
        let root_val = self.root.to_value();
        let k = root_val.get("k").cloned().unwrap_or_else(|| json!("col"));
        let p = root_val.get("p").cloned().unwrap_or_else(|| json!({}));
        let c = root_val.get("c").cloned().unwrap_or_else(|| json!([]));
        json!({
            "id": self.id,
            "mode": self.mode,
            "listen": true,
            "k": k,
            "p": p,
            "c": c,
            "ops": [
                ["add", main_id, self.id, null, main_val]
            ]
        })
    }
}

impl From<Node> for Doc {
    fn from(root: Node) -> Self {
        Self::new(root)
    }
}

impl From<Doc> for Value {
    fn from(doc: Doc) -> Self {
        doc.to_value()
    }
}

impl From<&Doc> for Value {
    fn from(doc: &Doc) -> Self {
        doc.to_value()
    }
}

impl Serialize for Doc {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

/// One node in a declarative `tsp` surface tree (`col`, `row`, `card`, `list`, `item`, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    id: Option<String>,
    kind: String,
    props: Map<String, Value>,
    children: Vec<Node>,
}

impl Node {
    /// Creates a node of the given `tsp` kind (`"col"`, `"text"`, `"list"`, ...).
    pub fn custom(kind: impl Into<String>) -> Self {
        Self { id: None, kind: kind.into(), props: Map::new(), children: Vec::new() }
    }

    /// Assigns a stable node id (used for list selection, inputs, and click actions).
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets an arbitrary property on the node (`p`).
    pub fn prop(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.props.insert(key.into(), value.into());
        self
    }

    /// Sets the semantic colour tone on the node (`neutral`, `accent`, `good`, `warn`, `bad`, `info`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.props.insert("tone".into(), Value::String(tone.as_str().into()));
        self
    }

    /// Marks the node as clickable with an action name reported back to the plugin.
    pub fn on_click(mut self, action: impl Into<String>) -> Self {
        self.props.insert("actions".into(), json!({ "click": action.into() }));
        self
    }

    /// Appends a single child node.
    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    /// Appends a sequence of child nodes.
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        self.children.extend(children);
        self
    }

    /// Vertical stack (`col`) arranging `children` top-to-bottom.
    pub fn col<I>(children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        Self::custom("col").children(children)
    }

    /// Horizontal stack (`row`) arranging `children` left-to-right.
    pub fn row<I>(children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        Self::custom("row").children(children)
    }

    /// Raised card (`card`) with a bold heading and child nodes.
    pub fn card<I>(head: impl Into<String>, children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        let head = head.into();
        let mut node = Self::custom("card").children(children);
        if !head.is_empty() {
            node.props.insert("head".into(), Value::String(head));
        }
        node
    }

    /// Section (`section`) with a quiet heading and child nodes.
    pub fn section<I>(head: impl Into<String>, children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        let head = head.into();
        let mut node = Self::custom("section").children(children);
        if !head.is_empty() {
            node.props.insert("head".into(), Value::String(head));
        }
        node
    }

    /// Plain or styled text run (`text`).
    pub fn text(text: impl Into<String>) -> Self {
        Self::custom("text").prop("text", text.into())
    }

    /// Markdown prose block (`md`) rendered with Cursio's chat typography.
    pub fn markdown(text: impl Into<String>) -> Self {
        Self::custom("md").prop("text", text.into())
    }

    /// Short alias for [`Node::markdown`].
    pub fn md(text: impl Into<String>) -> Self {
        Self::markdown(text)
    }

    /// Syntax-highlighted code block (`code`) with an optional language name.
    pub fn code(lang: impl Into<String>, text: impl Into<String>) -> Self {
        let lang = lang.into();
        let mut node = Self::custom("code").prop("text", text.into());
        if !lang.is_empty() {
            node.props.insert("lang".into(), Value::String(lang));
        }
        node
    }

    /// Unified diff block (`diff`) with green/red line tints.
    pub fn diff(text: impl Into<String>) -> Self {
        Self::custom("diff").prop("text", text.into())
    }

    /// Two-column key-value pairs (`kv`).
    pub fn kv<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let items: Vec<Value> = pairs
            .into_iter()
            .map(|(k, v)| json!({ "k": k.into(), "v": v.into() }))
            .collect();
        Self::custom("kv").prop("items", Value::Array(items))
    }

    /// Compact pill badge (`badge`) with a label and semantic colour tone.
    pub fn badge(text: impl Into<String>, tone: Tone) -> Self {
        Self::custom("badge").prop("text", text.into()).tone(tone)
    }

    /// Selectable list (`list`) containing `item` rows.
    pub fn list<I>(items: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        Self::custom("list").children(items)
    }

    /// Sets the selected item id on a `list` node.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.props.insert("selected".into(), Value::String(id.into()));
        self
    }

    /// One row (`item`) inside a `list`.
    pub fn item(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::custom("item").id(id).prop("label", label.into())
    }

    /// Sets the secondary detail text on a list `item`.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.props.insert("detail".into(), Value::String(detail.into()));
        self
    }

    /// Sets the right-aligned accent value text on a list `item`.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.props.insert("value".into(), Value::String(value.into()));
        self
    }

    /// Marks a list `item` as ticked (`icon = "check"`).
    pub fn checked(mut self, checked: bool) -> Self {
        if checked {
            self.props.insert("icon".into(), Value::String("check".into()));
        } else {
            self.props.remove("icon");
        }
        self
    }

    /// Segmented tab bar (`tabs`) with `(id, label)` choices and an active tab id.
    pub fn tabs<I, K, L>(active: impl Into<String>, items: I) -> Self
    where
        I: IntoIterator<Item = (K, L)>,
        K: Into<String>,
        L: Into<String>,
    {
        let tabs: Vec<Value> = items
            .into_iter()
            .map(|(id, label)| json!({ "id": id.into(), "label": label.into() }))
            .collect();
        Self::custom("tabs").prop("active", active.into()).prop("items", Value::Array(tabs))
    }

    /// Interactive text field (`input`) with current text and a placeholder hint.
    pub fn input(id: impl Into<String>, text: impl Into<String>, placeholder: impl Into<String>) -> Self {
        Self::custom("input")
            .id(id)
            .prop("text", text.into())
            .prop("placeholder", placeholder.into())
    }

    /// Quiet single-line status strip (`status`).
    pub fn status<I>(children: I) -> Self
    where
        I: IntoIterator<Item = Node>,
    {
        Self::custom("status").children(children)
    }

    /// Breathing activity indicator (`spinner`) with a label.
    pub fn spinner(label: impl Into<String>) -> Self {
        Self::custom("spinner").prop("label", label.into())
    }

    /// Progress bar (`progress`) with `value` in `0.0..=1.0` and a label.
    pub fn progress(value: f64, label: impl Into<String>) -> Self {
        Self::custom("progress")
            .prop("value", json!(value.clamp(0.0, 1.0)))
            .prop("label", label.into())
    }

    /// Horizontal divider line (`rule`) with an optional label.
    pub fn rule(label: Option<&str>) -> Self {
        let mut node = Self::custom("rule");
        if let Some(label) = label.filter(|s| !s.is_empty()) {
            node.props.insert("label".into(), Value::String(label.to_string()));
        }
        node
    }

    /// Fixed or flexible empty space (`spacer`).
    pub fn spacer(grow: bool) -> Self {
        let mut node = Self::custom("spacer");
        if grow {
            node.props.insert("grow".into(), Value::Bool(true));
        }
        node
    }

    /// Converts this node and its descendants into the `{ "id", "k", "p", "c" }` JSON object
    /// accepted by `tsp::Surface::add`.
    pub fn to_value(&self) -> Value {
        let mut next_id = 1usize;
        self.to_numbered_value(None, &mut next_id)
    }

    fn to_numbered_value(&self, forced_id: Option<&str>, next_id: &mut usize) -> Value {
        let id = match (forced_id, self.id.as_deref()) {
            (Some(forced), _) => forced.to_string(),
            (None, Some(existing)) => existing.to_string(),
            (None, None) => {
                let assigned = format!("n{}", *next_id);
                *next_id += 1;
                assigned
            }
        };
        let children: Vec<Value> = self
            .children
            .iter()
            .map(|child| child.to_numbered_value(None, next_id))
            .collect();
        let mut obj = Map::new();
        obj.insert("id".into(), Value::String(id));
        obj.insert("k".into(), Value::String(self.kind.clone()));
        if !self.props.is_empty() {
            obj.insert("p".into(), Value::Object(self.props.clone()));
        }
        if !children.is_empty() {
            obj.insert("c".into(), Value::Array(children));
        }
        Value::Object(obj)
    }
}

impl From<Node> for Value {
    fn from(node: Node) -> Self {
        node.to_value()
    }
}

impl Serialize for Node {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

// ---- Builders for `button`, `table`, `select` and `switch` ------------------------------------
// A pane's program may draw these kinds as well; a plugin's panel needs them to be a screen of its own.

impl Node {
    /// Button (`button`): the label, and the action name that the plugin is told when it is pressed.
    /// `.tone(Tone::Accent)` makes it the one fill of the place; any other tone only colours the words.
    pub fn button(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self::custom("button").prop("label", label.into()).on_click(action)
    }

    /// Makes a `button`, a `select` or a `switch` faint, and silent when it is pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.insert("disabled".into(), Value::Bool(disabled));
        self
    }

    /// Table (`table`) with the labels of its columns. Rows of texts are added with [`Node::text_row`] (at most 200 rows are drawn); a
    /// row whose cells are nodes (a badge, a button) is a child, made with [`Node::row`].
    pub fn table<I, L>(cols: I) -> Self
    where
        I: IntoIterator<Item = L>,
        L: Into<String>,
    {
        let cols: Vec<Value> = cols.into_iter().map(|label| json!({ "label": label.into() })).collect();
        Self::custom("table").prop("cols", Value::Array(cols))
    }

    /// Sets how column `index` of a `table` sets its cells: `"start"`, `"center"` or `"end"`.
    pub fn align(mut self, index: usize, how: &str) -> Self {
        if let Some(col) = self.props.get_mut("cols").and_then(Value::as_array_mut).and_then(|cols| cols.get_mut(index)) {
            col["align"] = Value::String(how.to_string());
        }
        self
    }

    /// Adds a row of texts to a `table`.
    pub fn text_row<I, T>(mut self, cells: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        let row = Value::Array(cells.into_iter().map(|cell| Value::String(cell.into())).collect());
        match self.props.entry("rows").or_insert_with(|| Value::Array(Vec::new())) {
            Value::Array(rows) => rows.push(row),
            other => *other = Value::Array(vec![row]),
        }
        self
    }

    /// Choice (`select`): `value` is the id of the one that stands, and `choices` are `(id, label)`. Up to four are the segmented control,
    /// more are a menu. The plugin is told the pick as the pointer id `<id of the select>/<id of the choice>`.
    pub fn select<I, K, L>(id: impl Into<String>, value: impl Into<String>, choices: I) -> Self
    where
        I: IntoIterator<Item = (K, L)>,
        K: Into<String>,
        L: Into<String>,
    {
        let choices: Vec<Value> = choices.into_iter().map(|(id, label)| json!({ "id": id.into(), "label": label.into() })).collect();
        Self::custom("select").id(id).prop("value", value.into()).prop("choices", Value::Array(choices))
    }

    /// Switch (`switch`) with a label. The plugin holds what is on: it is told `action` when the switch is flipped, and answers with the
    /// document that has it as it is now.
    pub fn switch(id: impl Into<String>, label: impl Into<String>, on: bool, action: impl Into<String>) -> Self {
        Self::custom("switch").id(id).prop("label", label.into()).prop("value", Value::Bool(on)).on_click(action)
    }
}

// ---- Plugin trait and host call context (`Ctx`) -----------------------------------------------

// ---- Agent tools (`[[tools]]`) and CLI subcommands (`[[cli]]`) (`plugins_5_agent_tools`) -----

fn is_false(b: &bool) -> bool {
    !*b
}

fn default_text_kind() -> String {
    "text".to_string()
}

/// One text block inside a [`ToolResult`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolContent {
    #[serde(rename = "type", default = "default_text_kind")]
    pub kind: String,
    pub text: String,
}

impl ToolContent {
    /// Creates a plain-text tool result block.
    pub fn text(text: impl Into<String>) -> Self {
        Self { kind: "text".to_string(), text: text.into() }
    }
}

/// Result returned by [`Plugin::tool`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolResult {
    /// Content blocks returned to the MCP caller.
    #[serde(default)]
    pub content: Vec<ToolContent>,
    /// True when the tool completed with a domain error.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_error: bool,
}

impl ToolResult {
    /// Creates a successful tool result with a single text block.
    pub fn text(text: impl Into<String>) -> Self {
        Self { content: vec![ToolContent::text(text)], is_error: false }
    }

    /// Creates a successful tool result by serializing `value` as pretty JSON text.
    pub fn json(value: impl Serialize) -> Result<Self, Error> {
        let text = serde_json::to_string_pretty(&value)?;
        Ok(Self::text(text))
    }

    /// Creates an error tool result (`is_error = true`) with a single text message.
    pub fn error(text: impl Into<String>) -> Self {
        Self { content: vec![ToolContent::text(text)], is_error: true }
    }
}

/// Parameters of a `tool` request from the host (`[[tools]]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    #[serde(default)]
    pub arguments: Value,
    #[serde(default)]
    pub caller: String,
}

/// Result returned by [`Plugin::cli`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliResult {
    #[serde(default)]
    pub stdout: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stderr: Option<String>,
    #[serde(default)]
    pub code: i32,
}

impl CliResult {
    /// Creates a successful CLI result (`code = 0`) with `stdout`.
    pub fn ok(stdout: impl Into<String>) -> Self {
        Self { stdout: stdout.into(), stderr: None, code: 0 }
    }

    /// Creates a failed CLI result with an exit `code` and `stderr` message.
    pub fn err(code: i32, stderr: impl Into<String>) -> Self {
        Self { stdout: String::new(), stderr: Some(stderr.into()), code }
    }
}

/// Parameters of a `cli` request from the host (`[[cli]]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliCall {
    pub name: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub caller: String,
}

/// Trait implemented by a Cursio plugin.
///
/// Pass an instance to [`run`] in `fn main()` (or to [`serve`] in unit tests).
pub trait Plugin {
    /// Called once when the host starts the plugin. Returns dynamic commands, initial rail chips,
    /// panels, and event subscriptions.
    fn init(&mut self, ctx: &mut Ctx, init: Init) -> Result<InitReply, Error>;

    /// Called when the person runs one of the plugin's palette or rail commands.
    fn command(&mut self, _ctx: &mut Ctx, id: &str, _pane: Option<u32>) -> Result<(), Error> {
        Err(Error::unknown_method(format!("unknown command `{id}`")))
    }

    /// Called when a subscribed workspace event (`pane_started`, `agent_state`, ...) fires.
    fn event(&mut self, _ctx: &mut Ctx, _event: Event) {}

    /// Called when the person chose `Open with` for one of the plugin's `[[openers]]` on a file (see [`OpenCall`]); the answer is the
    /// document that Cursio shows of the file in its peek. Declared with the buttons and openers block below.
    fn open(&mut self, _ctx: &mut Ctx, call: OpenCall) -> Result<Doc, Error> {
        Err(Error::unknown_method(format!("no way to open files with `{}`", call.id)))
    }

    /// Called just before the host stops the plugin cleanly.
    fn shutdown(&mut self, _ctx: &mut Ctx) {}

    /// Called when an agent invokes one of the plugin's MCP tools (`[[tools]]`).
    fn tool(&mut self, _ctx: &mut Ctx, name: &str, _args: Value) -> Result<ToolResult, Error> {
        Err(Error::unknown_method(format!("unknown tool `{name}`")))
    }

    /// Called when the person or an agent runs `cursio plugin run <id> <name> [args...]` (`[[cli]]`).
    fn cli(&mut self, _ctx: &mut Ctx, name: &str, _args: Vec<String>) -> Result<CliResult, Error> {
        Err(Error::unknown_method(format!("unknown cli command `{name}`")))
    }
}

/// Synchronous host-call client passed to [`Plugin`] callbacks.
///
/// Writes JSON-RPC requests to `stdout` and reads replies from `stdin`. Any incoming notifications
/// or requests that arrive while waiting for a host reply are queued and processed in order after
/// the current callback returns.
pub struct Ctx<'a> {
    reader: &'a mut dyn BufRead,
    writer: &'a mut dyn Write,
    next_id: u64,
    pending: VecDeque<RpcRequest>,
}

impl<'a> Ctx<'a> {
    fn new(reader: &'a mut dyn BufRead, writer: &'a mut dyn Write) -> Self {
        Self { reader, writer, next_id: 0, pending: VecDeque::new() }
    }

    /// Sends an arbitrary JSON-RPC call to the host and waits for its matching response.
    pub fn call_raw(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        self.next_id += 1;
        let id = Value::from(self.next_id);
        let req = RpcRequest { id: Some(id.clone()), method: method.to_string(), params };
        write_frame(self.writer, &req)?;
        loop {
            let Some(line) = read_bounded_line(self.reader)? else {
                return Err(Error::new("eof", format!("host closed pipe while waiting for `{method}`")));
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let raw: Value = serde_json::from_str(trimmed)?;
            if raw.get("method").is_some() {
                let incoming: RpcRequest = serde_json::from_value(raw)?;
                self.pending.push_back(incoming);
                continue;
            }
            let resp: RpcResponse = serde_json::from_value(raw)?;
            if resp.id == id {
                if let Some(err) = resp.error {
                    return Err(err);
                }
                return Ok(resp.result.unwrap_or(Value::Null));
            }
        }
    }

    fn call<T: for<'de> Deserialize<'de>>(&mut self, method: &str, params: Value) -> Result<T, Error> {
        let value = self.call_raw(method, params)?;
        serde_json::from_value(value).map_err(Error::from)
    }

    /// Queries the session server's version, build stamp, safe-mode flag, and machine name (`host.info`).
    pub fn host_info(&mut self) -> Result<HostInfo, Error> {
        self.call("host.info", json!({}))
    }

    /// Lists all open panes on the session server (`panes.list`).
    pub fn panes_list(&mut self) -> Result<Vec<Pane>, Error> {
        let reply: PanesListReply = self.call("panes.list", json!({}))?;
        Ok(reply.panes)
    }

    /// Returns the currently focused pane id, if any (`panes.focused`).
    pub fn panes_focused(&mut self) -> Result<Option<u32>, Error> {
        let reply: PaneFocusedReply = self.call("panes.focused", json!({}))?;
        Ok(reply.pane)
    }

    /// Reads the last `lines` of visible screen and scrollback text from `pane` (`panes.read`).
    pub fn panes_read(&mut self, pane: u32, lines: Option<usize>) -> Result<String, Error> {
        let mut params = Map::new();
        params.insert("pane".into(), json!(pane));
        if let Some(lines) = lines {
            params.insert("lines".into(), json!(lines));
        }
        let reply: PaneReadReply = self.call("panes.read", Value::Object(params))?;
        Ok(reply.text)
    }

    /// Types `text` into a pane that this plugin started (`panes.send`).
    pub fn panes_send(&mut self, pane: u32, text: &str, enter: bool) -> Result<(), Error> {
        let _: OkReply = self.call("panes.send", json!({ "pane": pane, "text": text, "enter": enter }))?;
        Ok(())
    }

    /// Sends special keystrokes (`Enter`, `Escape`, `C-c`, ...) to a pane this plugin started (`panes.keys`).
    pub fn panes_keys(&mut self, pane: u32, keys: &[String]) -> Result<(), Error> {
        let _: OkReply = self.call("panes.keys", json!({ "pane": pane, "keys": keys }))?;
        Ok(())
    }

    /// Spawns a new terminal pane owned by this plugin (`panes.spawn`).
    pub fn panes_spawn(&mut self, opts: SpawnOpts) -> Result<u32, Error> {
        let reply: PaneSpawnReply = self.call("panes.spawn", serde_json::to_value(opts)?)?;
        Ok(reply.pane)
    }

    /// Closes a pane owned by this plugin, optionally closing its child subtree (`panes.close`).
    pub fn panes_close(&mut self, pane: u32, subtree: bool) -> Result<(), Error> {
        let _: Value = self.call("panes.close", json!({ "pane": pane, "subtree": subtree }))?;
        Ok(())
    }

    /// Starts a coding agent in a new pane owned by this plugin (`agents.start`).
    pub fn agents_start(&mut self, opts: AgentStartOpts) -> Result<u32, Error> {
        let reply: PaneSpawnReply = self.call("agents.start", serde_json::to_value(opts)?)?;
        Ok(reply.pane)
    }

    /// Sends a prompt to an agent pane owned by this plugin (`agents.prompt`).
    pub fn agents_prompt(&mut self, pane: u32, text: &str) -> Result<(), Error> {
        let _: OkReply = self.call("agents.prompt", json!({ "pane": pane, "text": text }))?;
        Ok(())
    }

    /// Waits for one or more agent panes to reach the requested states (`agents.wait`).
    pub fn agents_wait(&mut self, opts: AgentWaitOpts) -> Result<AgentWaitReply, Error> {
        self.call("agents.wait", serde_json::to_value(opts)?)
    }

    /// Answers a pending prompt or question in an agent pane (`agents.answer`).
    pub fn agents_answer(
        &mut self,
        pane: u32,
        option: Option<usize>,
        label: Option<&str>,
    ) -> Result<AgentAnswerReply, Error> {
        let mut params = Map::new();
        params.insert("pane".into(), json!(pane));
        if let Some(option) = option {
            params.insert("option".into(), json!(option));
        }
        if let Some(label) = label {
            params.insert("label".into(), json!(label));
        }
        self.call("agents.answer", Value::Object(params))
    }

    /// Says No to what a helper's agent pane asks to be allowed (`agents.answer` with `deny`). The refusal is the agent's own: Cursio knows how each agent
    /// words it and presses it from what the pane shows, so there is nothing to give but the pane, and no answer that lets the helper go on can be sent this
    /// way. Where Cursio does not know how the agent says No, or the screen shows no such offer or two, the reply says so in words and nothing is pressed.
    pub fn agents_deny(&mut self, pane: u32) -> Result<AgentAnswerReply, Error> {
        self.call("agents.answer", json!({ "pane": pane, "deny": true }))
    }

    /// Returns the active coding agents across panes (`agents.roster`).
    pub fn agents_roster(&mut self) -> Result<AgentRoster, Error> {
        self.call("agents.roster", json!({}))
    }

    /// Explains the diagnostic signals contributing to a pane's agent state (`agents.explain`).
    pub fn agents_explain(&mut self, pane: Option<u32>) -> Result<Vec<PaneExplain>, Error> {
        let mut params = Map::new();
        if let Some(pane) = pane {
            params.insert("pane".into(), json!(pane));
        }
        let reply: AgentsExplainReply = self.call("agents.explain", Value::Object(params))?;
        Ok(reply.explained)
    }

    /// Reads a JSON value from the plugin's persistent `kv.json` store (`kv.get`).
    pub fn kv_get(&mut self, key: &str) -> Result<Option<Value>, Error> {
        let reply: KvGetReply = self.call("kv.get", json!({ "key": key }))?;
        Ok(reply.value)
    }

    /// Reads a string value from the plugin's persistent `kv.json` store.
    pub fn kv_get_str(&mut self, key: &str) -> Result<Option<String>, Error> {
        Ok(self.kv_get(key)?.and_then(|v| v.as_str().map(str::to_string)))
    }

    /// Reads an integer value from the plugin's persistent `kv.json` store.
    pub fn kv_get_i64(&mut self, key: &str) -> Result<Option<i64>, Error> {
        Ok(self.kv_get(key)?.and_then(|v| v.as_i64()))
    }

    /// Writes a JSON value to the plugin's persistent `kv.json` store (`kv.set`, 1 MiB cap).
    pub fn kv_set(&mut self, key: &str, value: impl Serialize) -> Result<(), Error> {
        let value = serde_json::to_value(value)?;
        let _: OkReply = self.call("kv.set", json!({ "key": key, "value": value }))?;
        Ok(())
    }

    /// Deletes a key from the plugin's persistent `kv.json` store (`kv.delete`).
    pub fn kv_delete(&mut self, key: &str) -> Result<(), Error> {
        let _: OkReply = self.call("kv.delete", json!({ "key": key }))?;
        Ok(())
    }

    /// Returns the plugin's effective settings from `config.toml` and `plugin.toml` (`settings.get`).
    pub fn settings_get(&mut self) -> Result<BTreeMap<String, Value>, Error> {
        let reply: SettingsGetReply = self.call("settings.get", json!({}))?;
        Ok(reply.settings)
    }

    /// Short alias for [`Ctx::settings_get`].
    pub fn settings(&mut self) -> Result<BTreeMap<String, Value>, Error> {
        self.settings_get()
    }

    /// Appends a structured line to `<data_dir>/plugins/<id>/log.txt` (`log`).
    pub fn log(&mut self, level: &str, message: &str) -> Result<(), Error> {
        let _: OkReply = self.call("log", json!({ "level": level, "message": message }))?;
        Ok(())
    }

    /// Logs an informational message to the plugin's log file.
    pub fn info(&mut self, message: &str) -> Result<(), Error> {
        self.log("info", message)
    }

    /// Logs a warning message to the plugin's log file.
    pub fn warn(&mut self, message: &str) -> Result<(), Error> {
        self.log("warn", message)
    }

    /// Logs an error message to the plugin's log file.
    pub fn error(&mut self, message: &str) -> Result<(), Error> {
        self.log("error", message)
    }

    /// Shows a transient toast notification in connected windows (`ui.toast`).
    pub fn ui_toast(&mut self, level: Tone, title: &str, sub: Option<&str>) -> Result<(), Error> {
        let mut params = Map::new();
        params.insert("level".into(), json!(level));
        params.insert("title".into(), json!(title));
        if let Some(sub) = sub {
            params.insert("sub".into(), json!(sub));
        }
        let _: OkReply = self.call("ui.toast", Value::Object(params))?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_toast`].
    pub fn toast(&mut self, level: Tone, title: &str, sub: Option<&str>) -> Result<(), Error> {
        self.ui_toast(level, title, sub)
    }

    /// Sets or updates one of the plugin's rail status chips (`ui.rail.set`).
    pub fn ui_rail_set(&mut self, chip: RailChip) -> Result<(), Error> {
        let _: OkReply = self.call("ui.rail.set", serde_json::to_value(chip)?)?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_rail_set`].
    pub fn rail_set(&mut self, chip: RailChip) -> Result<(), Error> {
        self.ui_rail_set(chip)
    }

    /// Clears a rail status chip by slot id (`ui.rail.clear`).
    pub fn ui_rail_clear(&mut self, id: &str) -> Result<(), Error> {
        let _: OkReply = self.call("ui.rail.clear", json!({ "id": id }))?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_rail_clear`].
    pub fn rail_clear(&mut self, id: &str) -> Result<(), Error> {
        self.ui_rail_clear(id)
    }

    /// Updates the declarative `tsp` surface of one of the plugin's right-dock panels (`ui.panel.set`).
    pub fn ui_panel_set(
        &mut self,
        id: &str,
        title: Option<&str>,
        content: impl Into<Value>,
    ) -> Result<(), Error> {
        let mut params = Map::new();
        params.insert("id".into(), json!(id));
        if let Some(title) = title {
            params.insert("title".into(), json!(title));
        }
        params.insert("content".into(), content.into());
        let _: OkReply = self.call("ui.panel.set", Value::Object(params))?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_panel_set`].
    pub fn panel_set(
        &mut self,
        id: &str,
        title: Option<&str>,
        content: impl Into<Value>,
    ) -> Result<(), Error> {
        self.ui_panel_set(id, title, content)
    }

    /// Opens a file path or `https://` URL in the window (`ui.open`).
    pub fn ui_open(&mut self, path_or_url: &str) -> Result<(), Error> {
        let _: OkReply = self.call("ui.open", json!({ "path_or_url": path_or_url }))?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_open`].
    pub fn open(&mut self, path_or_url: &str) -> Result<(), Error> {
        self.ui_open(path_or_url)
    }
}

// ---- Buttons and openers (`plugins_6_buttons_and_openers`) ------------------------------------
//
// Three tables of `plugin.toml` put the plugin in Cursio's own controls; the plugin declares them there (not in `init`) and answers
// what a click does with what it can already do:
//
//   [[pane_actions]]      id = "refresh"  title = "Refresh"  icon = "reload"  when = "agent"   # any | chat | terminal | agent
//   [[composer_actions]]  id = "review"   title = "Review PR"  icon = "git"                     # a name Cursio knows, else a bolt
//   [[openers]]           id = "tables"   title = "Tables"  glob = ["*.sqlite", "*.db"]
//
// A click on a pane or composer button runs the plugin's command of the same `id` (`Plugin::command`, with the pane), which answers by
// `ui_toast`, `ui_rail_set`, `ui_panel_set` or `ui_compose_insert` below. `Open with` calls `Plugin::open`, which gets the file's PATH and
// reads the file itself (Cursio never sends its bytes) and answers with a document (`Doc`) that Cursio draws in the peek.

/// Parameters of an `open` request from the host: which `[[openers]]` entry, the file's path, and the pane in front, when there is one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenCall {
    /// Identifier of the opener the person chose.
    pub id: String,
    /// The file to open. The plugin reads it itself: it is a program with the person's own rights, and the file may be of any size.
    pub path: String,
    /// The pane in front when the person chose `Open with`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<u32>,
}

impl<'a> Ctx<'a> {
    /// Puts words on the composer line of the chat in `pane` (`ui.compose.insert`): after what the person wrote there, on a new line, and
    /// NEVER sent: the person reads them and sends them, or does not. A pane with no chat takes none. At most 16 KiB.
    pub fn ui_compose_insert(&mut self, pane: u32, text: &str) -> Result<(), Error> {
        let _: OkReply = self.call("ui.compose.insert", json!({ "pane": pane, "text": text }))?;
        Ok(())
    }

    /// Short alias for [`Ctx::ui_compose_insert`].
    pub fn compose_insert(&mut self, pane: u32, text: &str) -> Result<(), Error> {
        self.ui_compose_insert(pane, text)
    }
}

// ---- Framing and main loop (`run` and `serve`) ------------------------------------------------

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "plugin panicked".to_string()
    }
}

fn write_frame<W: Write + ?Sized, T: Serialize>(writer: &mut W, frame: &T) -> Result<(), Error> {
    let line = serde_json::to_string(frame)?;
    if line.len() > MAX_LINE_BYTES {
        return Err(Error::new(
            ERR_CAP_REACHED,
            format!("outgoing JSON-RPC line ({} B) exceeds {MAX_LINE_BYTES} B", line.len()),
        ));
    }
    writer.write_all(line.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

fn read_bounded_line<R: BufRead + ?Sized>(reader: &mut R) -> Result<Option<String>, Error> {
    let mut buf = Vec::new();
    let limit = MAX_LINE_BYTES + 1;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            break;
        }
        let max_take = limit.saturating_sub(buf.len());
        if max_take == 0 {
            break;
        }
        let slice = &available[..available.len().min(max_take)];
        if let Some(pos) = slice.iter().position(|&b| b == b'\n') {
            buf.extend_from_slice(&slice[..=pos]);
            reader.consume(pos + 1);
            break;
        }
        let n = slice.len();
        buf.extend_from_slice(slice);
        reader.consume(n);
    }
    if buf.is_empty() {
        return Ok(None);
    }
    if buf.len() > MAX_LINE_BYTES && !buf.ends_with(b"\n") {
        return Err(Error::new(
            ERR_CAP_REACHED,
            format!("incoming JSON-RPC line exceeds {MAX_LINE_BYTES} B limit"),
        ));
    }
    let text = String::from_utf8(buf)
        .map_err(|e| Error::new(ERR_BAD_PARAMS, format!("invalid UTF-8 in JSON-RPC line: {e}")))?;
    Ok(Some(text))
}

/// Runs a [`Plugin`] over process `stdin` and `stdout` until the host closes the pipe or sends
/// `shutdown`. Turns an unhandled panic or protocol error into a stderr log line and exits with
/// `101` on panic or `1` on protocol error.
pub fn run(plugin: impl Plugin) {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    if let Err(err) = serve(plugin, &mut reader, &mut writer) {
        let _ = writeln!(io::stderr(), "cursio-plugin: {err}");
        let code = if err.code == "panic" { 101 } else { 1 };
        std::process::exit(code);
    }
}

/// Drives a [`Plugin`] over any buffered reader and writer so unit tests can exercise the full
/// protocol without spawning a child process.
pub fn serve<R: BufRead, W: Write>(
    mut plugin: impl Plugin,
    reader: &mut R,
    writer: &mut W,
) -> Result<(), Error> {
    let mut ctx = Ctx::new(reader, writer);
    loop {
        let req = match ctx.pending.pop_front() {
            Some(queued) => queued,
            None => {
                let Some(line) = read_bounded_line(ctx.reader)? else {
                    break;
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                serde_json::from_str::<RpcRequest>(trimmed)?
            }
        };

        match req.method.as_str() {
            "init" => {
                let id = req.id.unwrap_or(Value::from(1));
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match serde_json::from_value::<Init>(req.params) {
                        Ok(init) => plugin.init(&mut ctx, init),
                        Err(err) => Err(Error::from(err)),
                    }
                }));
                let resp = match outcome {
                    Ok(Ok(mut reply)) => {
                        reply.protocol = PROTOCOL_VERSION;
                        match serde_json::to_value(reply) {
                            Ok(val) => RpcResponse { id, result: Some(val), error: None },
                            Err(e) => RpcResponse { id, result: None, error: Some(Error::from(e)) },
                        }
                    }
                    Ok(Err(err)) => RpcResponse { id, result: None, error: Some(err) },
                    Err(payload) => {
                        let msg = panic_message(payload);
                        let err = Error::new("panic", format!("panic in init: {msg}"));
                        let _ = write_frame(ctx.writer, &RpcResponse { id, result: None, error: Some(err.clone()) });
                        return Err(err);
                    }
                };
                write_frame(ctx.writer, &resp)?;
            }
            "command" => {
                let id = req.id.unwrap_or(Value::from(1));
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match serde_json::from_value::<CommandCall>(req.params) {
                        Ok(call) => plugin.command(&mut ctx, &call.id, call.pane),
                        Err(err) => Err(Error::from(err)),
                    }
                }));
                let resp = match outcome {
                    Ok(Ok(())) => RpcResponse {
                        id,
                        result: Some(json!({ "ok": true })),
                        error: None,
                    },
                    Ok(Err(err)) => RpcResponse { id, result: None, error: Some(err) },
                    Err(payload) => {
                        let msg = panic_message(payload);
                        let err = Error::new("panic", format!("panic in command: {msg}"));
                        let _ = write_frame(ctx.writer, &RpcResponse { id, result: None, error: Some(err.clone()) });
                        return Err(err);
                    }
                };
                write_frame(ctx.writer, &resp)?;
            }
            "open" => {
                let id = req.id.unwrap_or(Value::from(1));
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match serde_json::from_value::<OpenCall>(req.params) {
                        Ok(call) => plugin.open(&mut ctx, call),
                        Err(err) => Err(Error::from(err)),
                    }
                }));
                let resp = match outcome {
                    Ok(Ok(doc)) => RpcResponse { id, result: Some(json!({ "doc": doc.to_value() })), error: None },
                    Ok(Err(err)) => RpcResponse { id, result: None, error: Some(err) },
                    Err(payload) => {
                        let msg = panic_message(payload);
                        let err = Error::new("panic", format!("panic in open: {msg}"));
                        let _ = write_frame(ctx.writer, &RpcResponse { id, result: None, error: Some(err.clone()) });
                        return Err(err);
                    }
                };
                write_frame(ctx.writer, &resp)?;
            }
            "event" => {
                if let Ok(event) = serde_json::from_value::<Event>(req.params)
                    && let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        plugin.event(&mut ctx, event);
                    }))
                {
                    let msg = panic_message(payload);
                    return Err(Error::new("panic", format!("panic in event: {msg}")));
                }
                if let Some(id) = req.id {
                    let resp = RpcResponse { id, result: Some(json!({ "ok": true })), error: None };
                    write_frame(ctx.writer, &resp)?;
                }
            }
            "shutdown" => {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    plugin.shutdown(&mut ctx);
                }));
                if let Some(id) = req.id {
                    let resp = RpcResponse { id, result: Some(json!({ "ok": true })), error: None };
                    write_frame(ctx.writer, &resp)?;
                }
                break;
            }
            "tool" => {
                let id = req.id.unwrap_or(Value::from(1));
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match serde_json::from_value::<ToolCall>(req.params) {
                        Ok(call) => plugin.tool(&mut ctx, &call.name, call.arguments).and_then(|res| serde_json::to_value(res).map_err(Error::from)),
                        Err(err) => Err(Error::from(err)),
                    }
                }));
                let resp = match outcome {
                    Ok(Ok(val)) => RpcResponse { id, result: Some(val), error: None },
                    Ok(Err(err)) => RpcResponse { id, result: None, error: Some(err) },
                    Err(payload) => {
                        let msg = panic_message(payload);
                        let err = Error::new("panic", format!("panic in tool: {msg}"));
                        let _ = write_frame(ctx.writer, &RpcResponse { id, result: None, error: Some(err.clone()) });
                        return Err(err);
                    }
                };
                write_frame(ctx.writer, &resp)?;
            }
            "cli" => {
                let id = req.id.unwrap_or(Value::from(1));
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    match serde_json::from_value::<CliCall>(req.params) {
                        Ok(call) => plugin.cli(&mut ctx, &call.name, call.args).and_then(|res| serde_json::to_value(res).map_err(Error::from)),
                        Err(err) => Err(Error::from(err)),
                    }
                }));
                let resp = match outcome {
                    Ok(Ok(val)) => RpcResponse { id, result: Some(val), error: None },
                    Ok(Err(err)) => RpcResponse { id, result: None, error: Some(err) },
                    Err(payload) => {
                        let msg = panic_message(payload);
                        let err = Error::new("panic", format!("panic in cli: {msg}"));
                        let _ = write_frame(ctx.writer, &RpcResponse { id, result: None, error: Some(err.clone()) });
                        return Err(err);
                    }
                };
                write_frame(ctx.writer, &resp)?;
            }
            other => {
                if let Some(id) = req.id {
                    let resp = RpcResponse {
                        id,
                        result: None,
                        error: Some(Error::unknown_method(format!("unknown method `{other}`"))),
                    };
                    write_frame(ctx.writer, &resp)?;
                }
            }
        }
    }
    Ok(())
}
