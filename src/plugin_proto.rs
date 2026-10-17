//! Wire types, manifest schema, and status summaries for Cursio's out-of-process plugin system.
//!
//! Shared between the session-server plugin supervisor (`plugin_host`), the daemon wire protocol (`wire`),
//! and the `cursio plugin` CLI (`plugin_cmd`).

use crate::manager::ManagerRoster;
use crate::wire::PaneInfo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Current version of the newline-delimited JSON-RPC 2.0 plugin protocol (`cursio.hello`).
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum number of commands a single plugin may declare in `plugin.toml`.
pub const MAX_COMMANDS: usize = 16;
/// Maximum number of panels a single plugin may declare in `plugin.toml`.
pub const MAX_PANELS: usize = 2;
/// Maximum number of settings a single plugin may declare in `plugin.toml`.
pub const MAX_SETTINGS: usize = 16;
/// Maximum number of rail chips a single plugin may display at once.
pub const MAX_RAIL_CHIPS: usize = 4;

/// Known server event names that a plugin may subscribe to in `[capabilities] events`.
pub const KNOWN_EVENTS: &[&str] = &[
    "pane_started",
    "pane_exited",
    "agent_state",
    "subagent_wake",
    "command_started",
    "command_finished",
    "cwd_changed",
];

// ---- JSON-RPC 2.0 framing ---------------------------------------------------

pub const ERR_PARSE: i32 = -32700;
pub const ERR_INVALID_REQUEST: i32 = -32600;
pub const ERR_METHOD_NOT_FOUND: i32 = -32601;
pub const ERR_INVALID_PARAMS: i32 = -32602;
pub const ERR_INTERNAL: i32 = -32603;

/// Plugin lacks the capability in `plugin.toml` required for the requested method.
pub const ERR_PERMISSION_DENIED: i32 = -32001;
/// Target pane is currently busy or a human typed into it within the last 2 seconds.
pub const ERR_BUSY_TYPING: i32 = -32002;
/// Orchestration depth/children cap or plugin spawn rate cap reached.
pub const ERR_CAP_REACHED: i32 = -32003;
/// Per-plugin rate limit (e.g. toast cooldown or call budget) reached.
pub const ERR_RATE_LIMITED: i32 = -32004;
/// Per-plugin KV storage quota exceeded.
pub const ERR_QUOTA_EXCEEDED: i32 = -32005;
/// Target pane or resource was not found.
pub const ERR_NOT_FOUND: i32 = -32006;

/// Outgoing or incoming JSON-RPC 2.0 request or notification (`id` is `None` for notifications).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

impl RpcRequest {
    pub fn call(id: impl Into<Value>, method: impl Into<String>, params: impl Serialize) -> Self {
        RpcRequest {
            jsonrpc: "2.0".to_string(),
            id: Some(id.into()),
            method: method.into(),
            params: serde_json::to_value(params).unwrap_or(Value::Object(Default::default())),
        }
    }

    pub fn notify(method: impl Into<String>, params: impl Serialize) -> Self {
        RpcRequest {
            jsonrpc: "2.0".to_string(),
            id: None,
            method: method.into(),
            params: serde_json::to_value(params).unwrap_or(Value::Object(Default::default())),
        }
    }
}

/// Outgoing or incoming JSON-RPC 2.0 response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl RpcResponse {
    pub fn ok(id: Value, result: impl Serialize) -> Self {
        RpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(serde_json::to_value(result).unwrap_or(Value::Null)),
            error: None,
        }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        RpcResponse {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// JSON-RPC 2.0 error object.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// A single decoded JSON-RPC 2.0 line over the stdio pipe.
#[derive(Clone, Debug, PartialEq)]
pub enum RpcFrame {
    Request(RpcRequest),
    Response(RpcResponse),
}

impl RpcFrame {
    /// Parses one newline-delimited JSON-RPC 2.0 message.
    pub fn parse_line(line: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(line.trim()).map_err(|e| format!("invalid json: {e}"))?;
        let Some(obj) = value.as_object() else {
            return Err("json-rpc message must be a JSON object".into());
        };
        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err("missing or invalid `jsonrpc: \"2.0\"`".into());
        }
        if obj.contains_key("method") {
            let req: RpcRequest = serde_json::from_value(value).map_err(|e| format!("invalid request: {e}"))?;
            Ok(RpcFrame::Request(req))
        } else if obj.contains_key("result") || obj.contains_key("error") {
            let resp: RpcResponse = serde_json::from_value(value).map_err(|e| format!("invalid response: {e}"))?;
            Ok(RpcFrame::Response(resp))
        } else {
            Err("json-rpc object has neither `method` nor `result`/`error`".into())
        }
    }

    pub fn to_line(&self) -> String {
        match self {
            RpcFrame::Request(req) => serde_json::to_string(req).unwrap_or_default(),
            RpcFrame::Response(resp) => serde_json::to_string(resp).unwrap_or_default(),
        }
    }
}

// ---- Visual tones & UI items ------------------------------------------------

/// Visual tone for plugin rail chips, panel lines, and toasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Good,
    Warn,
    Bad,
}

impl Tone {
    pub fn word(self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Accent => "accent",
            Tone::Good => "good",
            Tone::Warn => "warn",
            Tone::Bad => "bad",
        }
    }
}

/// A compact status chip contributed by a plugin to the rail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailChip {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// One line rendered inside a plugin panel (`cursio.panel_render`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelLine {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

// ---- Manifest & Capabilities ------------------------------------------------

/// Level of access a plugin has to terminal panes (`[capabilities] panes`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanesCap {
    #[default]
    None,
    Read,
    Write,
}

impl PanesCap {
    pub fn can_read(self) -> bool {
        matches!(self, PanesCap::Read | PanesCap::Write)
    }

    pub fn can_write(self) -> bool {
        matches!(self, PanesCap::Write)
    }

    pub fn word(self) -> &'static str {
        match self {
            PanesCap::None => "none",
            PanesCap::Read => "read",
            PanesCap::Write => "write",
        }
    }
}

/// Declared capabilities in `plugin.toml` (`[capabilities]`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    #[serde(default)]
    pub panes: PanesCap,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub ui: bool,
}

impl Capabilities {
    /// Returns a compact list of capability tokens for handshake and display (`panes:read`, `ui`, `events:...`).
    pub fn tokens(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.panes != PanesCap::None {
            out.push(format!("panes:{}", self.panes.word()));
        }
        if self.ui {
            out.push("ui".to_string());
        }
        for ev in &self.events {
            out.push(format!("event:{ev}"));
        }
        out
    }

    /// Human-readable summary of capabilities for `cursio plugin list`.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.panes != PanesCap::None {
            parts.push(format!("panes={}", self.panes.word()));
        }
        if self.ui {
            parts.push("ui".to_string());
        }
        if !self.events.is_empty() {
            parts.push(format!("events={}", self.events.join(",")));
        }
        if parts.is_empty() {
            "none".to_string()
        } else {
            parts.join(" ")
        }
    }
}

/// A command declared by a plugin (`[[commands]]` in `plugin.toml` or returned in `cursio.hello`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCommandSpec {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A side panel declared by a plugin (`[[panels]]` in `plugin.toml` or returned in `cursio.hello`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPanelSpec {
    pub id: String,
    pub title: String,
}

/// Schema kind of a plugin setting (`[[settings]] kind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    #[default]
    String,
    Bool,
    Int,
    Choice,
}

/// One setting declared in `[[settings]]` of `plugin.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginSettingSpec {
    pub key: String,
    pub label: String,
    pub kind: SettingKind,
    pub default: Value,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Setting schema paired with its resolved value from `[plugin.<id>]` in `config.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginSettingSummary {
    pub key: String,
    pub label: String,
    pub kind: SettingKind,
    pub default: Value,
    pub value: Value,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// `[plugin]` header table in `plugin.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginHeader {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub entrypoint: String,
    #[serde(default = "default_protocol")]
    pub protocol: u32,
}

fn default_protocol() -> u32 {
    PROTOCOL_VERSION
}

/// Parsed and validated `plugin.toml` manifest.
///
/// Unknown top-level tables (`[build]`, `[source]`, etc.) are captured in `extra` so that future
/// slices (`plugins_2_sdk_and_build`, `plugins_7_catalog_and_update`) can add tables without
/// breaking manifest loading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub plugin: PluginHeader,
    #[serde(default)]
    pub capabilities: Capabilities,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
    #[serde(default)]
    pub settings: Vec<PluginSettingSpec>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

// ---- Host <-> Plugin RPC payloads -------------------------------------------

/// `cursio.hello` parameters sent from host to plugin on startup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HelloParams {
    pub protocol: u32,
    pub cursio_version: String,
    pub cursio_build: String,
    pub plugin_id: String,
    pub data_dir: String,
    pub config_dir: String,
    pub capabilities: Vec<String>,
    pub settings: BTreeMap<String, Value>,
}

/// `cursio.hello` result returned by the plugin within 2 seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloResult {
    pub protocol: u32,
    pub ready: bool,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub rail_chips: Vec<RailChip>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
}

/// `cursio.command` parameters sent from host to plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommandParams {
    pub id: String,
    #[serde(default)]
    pub pane: Option<u32>,
    #[serde(default)]
    pub args: Value,
}

/// `cursio.command` response from plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResult {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// `cursio.panel_render` parameters sent from host to plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelRenderParams {
    pub id: String,
    pub width: u32,
}

/// `cursio.panel_render` response from plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelRenderResult {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub lines: Vec<PanelLine>,
}

/// `cursio.settings_changed` parameters sent from host to plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingsChangedParams {
    pub settings: BTreeMap<String, Value>,
}

/// Simple `{ ok: bool }` acknowledgement.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OkReply {
    pub ok: bool,
}

/// `cursio.event` notification payload sent from host to plugin for subscribed events.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PluginEvent {
    PaneStarted {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        process: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<u32>,
    },
    PaneExited {
        pane: u32,
        code: i32,
    },
    AgentState {
        pane: u32,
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
    SubagentWake {
        parent: u32,
        child: u32,
        #[serde(default, alias = "wake")]
        wake_kind: String,
        summary: String,
    },
    CommandStarted {
        pane: u32,
    },
    CommandFinished {
        pane: u32,
        exit: i32,
        duration_ms: u64,
    },
    CwdChanged {
        pane: u32,
        cwd: String,
    },
}

impl PluginEvent {
    /// Canonical event name as declared in `[capabilities] events`.
    pub fn kind_name(&self) -> &'static str {
        match self {
            PluginEvent::PaneStarted { .. } => "pane_started",
            PluginEvent::PaneExited { .. } => "pane_exited",
            PluginEvent::AgentState { .. } => "agent_state",
            PluginEvent::SubagentWake { .. } => "subagent_wake",
            PluginEvent::CommandStarted { .. } => "command_started",
            PluginEvent::CommandFinished { .. } => "command_finished",
            PluginEvent::CwdChanged { .. } => "cwd_changed",
        }
    }

    /// Target pane identifier for rate-limiting and coalescing.
    pub fn pane_id(&self) -> u32 {
        match self {
            PluginEvent::PaneStarted { pane, .. }
            | PluginEvent::PaneExited { pane, .. }
            | PluginEvent::AgentState { pane, .. }
            | PluginEvent::CommandStarted { pane }
            | PluginEvent::CommandFinished { pane, .. }
            | PluginEvent::CwdChanged { pane, .. } => *pane,
            PluginEvent::SubagentWake { parent, .. } => *parent,
        }
    }
}

/// Response to `host.info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostInfoResult {
    pub cursio_version: String,
    pub cursio_build: String,
    pub protocol: u32,
    pub safe_mode: bool,
}

/// Response to `panes.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanesListResult {
    pub panes: Vec<PaneInfo>,
}

/// Response to `panes.read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneReadResult {
    pub text: String,
}

/// Response to `panes.spawn`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneSpawnResult {
    pub pane: u32,
}

/// Response to `agents.answer`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAnswerResult {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
}

/// Typed representation of a reverse RPC call from a plugin to the host.
#[derive(Clone, Debug, PartialEq)]
pub enum HostCall {
    HostInfo,
    KvGet { key: String },
    KvSet { key: String, value: Value },
    KvDelete { key: String },
    KvList,
    SettingsGet,
    Log { level: String, message: String },
    PanesList,
    PanesRead { pane: u32, lines: Option<usize> },
    PanesSend { pane: u32, text: String, enter: bool },
    PanesKeys { pane: u32, keys: Vec<String> },
    PanesSpawn {
        name: Option<String>,
        cwd: Option<String>,
        command: Option<String>,
        parent: Option<u32>,
        idem: Option<String>,
    },
    PanesClose { pane: u32, subtree: bool },
    AgentsRoster,
    AgentsPrompt { pane: u32, text: String },
    AgentsAnswer {
        pane: u32,
        option: String,
        label: Option<String>,
    },
    UiRailChip {
        id: String,
        label: String,
        tone: Option<Tone>,
        command: Option<String>,
    },
    UiToast {
        level: Tone,
        title: String,
        sub: Option<String>,
    },
    UiPanelInvalidate { id: String },
}

impl HostCall {
    /// Checks whether the plugin's declared `Capabilities` allow this call.
    /// Returns `Err(capability_name)` when permission is denied.
    pub fn check_capability(&self, caps: &Capabilities) -> Result<(), &'static str> {
        match self {
            HostCall::HostInfo
            | HostCall::KvGet { .. }
            | HostCall::KvSet { .. }
            | HostCall::KvDelete { .. }
            | HostCall::KvList
            | HostCall::SettingsGet
            | HostCall::Log { .. } => Ok(()),
            HostCall::PanesList | HostCall::PanesRead { .. } | HostCall::AgentsRoster => {
                if caps.panes.can_read() {
                    Ok(())
                } else {
                    Err("panes = \"read\"")
                }
            }
            HostCall::PanesSend { .. }
            | HostCall::PanesKeys { .. }
            | HostCall::PanesSpawn { .. }
            | HostCall::PanesClose { .. }
            | HostCall::AgentsPrompt { .. }
            | HostCall::AgentsAnswer { .. } => {
                if caps.panes.can_write() {
                    Ok(())
                } else {
                    Err("panes = \"write\"")
                }
            }
            HostCall::UiRailChip { .. } | HostCall::UiToast { .. } | HostCall::UiPanelInvalidate { .. } => {
                if caps.ui {
                    Ok(())
                } else {
                    Err("ui = true")
                }
            }
        }
    }

    /// Parses a reverse JSON-RPC request from a plugin into a typed `HostCall`.
    pub fn from_rpc(method: &str, params: &Value) -> Result<Self, (i32, String)> {
        let bad = |msg: &str| (ERR_INVALID_PARAMS, msg.to_string());
        let str_field = |key: &str| -> Result<String, (i32, String)> {
            params
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| bad(&format!("missing string parameter `{key}`")))
        };
        let opt_str = |key: &str| -> Option<String> {
            params.get(key).and_then(Value::as_str).map(str::to_string)
        };
        let u32_field = |key: &str| -> Result<u32, (i32, String)> {
            params
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| bad(&format!("missing integer parameter `{key}`")))
        };
        match method {
            "host.info" => Ok(HostCall::HostInfo),
            "kv.get" => Ok(HostCall::KvGet { key: str_field("key")? }),
            "kv.set" => {
                let key = str_field("key")?;
                let value = params.get("value").cloned().ok_or_else(|| bad("missing parameter `value`"))?;
                Ok(HostCall::KvSet { key, value })
            }
            "kv.delete" => Ok(HostCall::KvDelete { key: str_field("key")? }),
            "kv.list" => Ok(HostCall::KvList),
            "settings.get" => Ok(HostCall::SettingsGet),
            "log" => Ok(HostCall::Log {
                level: opt_str("level").unwrap_or_else(|| "info".to_string()),
                message: str_field("message")?,
            }),
            "panes.list" => Ok(HostCall::PanesList),
            "panes.read" => {
                let pane = u32_field("pane")?;
                let lines = params.get("lines").and_then(Value::as_u64).map(|n| n as usize);
                Ok(HostCall::PanesRead { pane, lines })
            }
            "panes.send" => {
                let pane = u32_field("pane")?;
                let text = str_field("text")?;
                let enter = params.get("enter").and_then(Value::as_bool).unwrap_or(true);
                Ok(HostCall::PanesSend { pane, text, enter })
            }
            "panes.keys" => {
                let pane = u32_field("pane")?;
                let keys = params
                    .get("keys")
                    .and_then(Value::as_array)
                    .ok_or_else(|| bad("missing array parameter `keys`"))?
                    .iter()
                    .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad("`keys` items must be strings")))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(HostCall::PanesKeys { pane, keys })
            }
            "panes.spawn" => {
                let parent = params
                    .get("parent")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok());
                Ok(HostCall::PanesSpawn {
                    name: opt_str("name"),
                    cwd: opt_str("cwd"),
                    command: opt_str("command"),
                    parent,
                    idem: opt_str("idem"),
                })
            }
            "panes.close" => {
                let pane = u32_field("pane")?;
                let subtree = params.get("subtree").and_then(Value::as_bool).unwrap_or(false);
                Ok(HostCall::PanesClose { pane, subtree })
            }
            "agents.roster" => Ok(HostCall::AgentsRoster),
            "agents.prompt" => {
                let pane = u32_field("pane")?;
                let text = str_field("text")?;
                Ok(HostCall::AgentsPrompt { pane, text })
            }
            "agents.answer" => {
                let pane = u32_field("pane")?;
                let option = str_field("option")?;
                let label = opt_str("label");
                Ok(HostCall::AgentsAnswer { pane, option, label })
            }
            "ui.rail_chip" => {
                let id = str_field("id")?;
                let label = params
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let tone = match params.get("tone").filter(|v| !v.is_null()) {
                    Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad("invalid `tone`"))?),
                    None => None,
                };
                let command = opt_str("command");
                Ok(HostCall::UiRailChip { id, label, tone, command })
            }
            "ui.toast" => {
                let level = match params.get("level").filter(|v| !v.is_null()) {
                    Some(v) => serde_json::from_value(v.clone()).map_err(|_| bad("invalid `level`"))?,
                    None => Tone::Neutral,
                };
                let title = str_field("title")?;
                let sub = opt_str("sub");
                Ok(HostCall::UiToast { level, title, sub })
            }
            "ui.panel_invalidate" => Ok(HostCall::UiPanelInvalidate { id: str_field("id")? }),
            other => Err((ERR_METHOD_NOT_FOUND, format!("unknown host method `{other}`"))),
        }
    }
}

// ---- Status & Summary shared with wire.rs and CLI ---------------------------

/// Lifecycle status of a discovered plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "reason", rename_all = "snake_case")]
pub enum PluginStatus {
    #[default]
    Off,
    Running,
    Building,
    Failed(String),
    NeedsApproval,
    Invalid(String),
    SafeMode,
}

impl PluginStatus {
    pub fn word(&self) -> &'static str {
        match self {
            PluginStatus::Off => "off",
            PluginStatus::Running => "running",
            PluginStatus::Building => "building",
            PluginStatus::Failed(_) => "failed",
            PluginStatus::NeedsApproval => "needs-approval",
            PluginStatus::Invalid(_) => "invalid",
            PluginStatus::SafeMode => "safe-mode",
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            PluginStatus::Failed(reason) | PluginStatus::Invalid(reason) => Some(reason.as_str()),
            _ => None,
        }
    }
}

/// Last build result recorded for a plugin (used by `plugins_2_sdk_and_build`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildStatus {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
}

/// Summary of one discovered plugin, sent in `Reply::Plugins` and printed by `cursio plugin list`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PluginSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub status: PluginStatus,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub commands: Vec<PluginCommandSpec>,
    #[serde(default)]
    pub rail_chips: Vec<RailChip>,
    #[serde(default)]
    pub panels: Vec<PluginPanelSpec>,
    #[serde(default)]
    pub settings: Vec<PluginSettingSummary>,
    #[serde(default)]
    pub capabilities: Capabilities,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_build: Option<BuildStatus>,
    pub dir: String,
    #[serde(default)]
    pub entrypoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default)]
    pub restarts: u32,
}

/// Type alias re-exporting `ManagerRoster` for `agents.roster` responses.
pub type RosterReply = ManagerRoster;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rpc_frame_parses_requests_notifications_and_responses() {
        let call = RpcRequest::call(1, "cursio.hello", json!({"protocol": 1}));
        let line = RpcFrame::Request(call.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&line).unwrap(), RpcFrame::Request(call));

        let note = RpcRequest::notify(
            "cursio.event",
            PluginEvent::PaneExited { pane: 3, code: 0 },
        );
        let note_line = RpcFrame::Request(note.clone()).to_line();
        let parsed = RpcFrame::parse_line(&note_line).unwrap();
        assert_eq!(parsed, RpcFrame::Request(note));

        let resp = RpcResponse::ok(json!(1), json!({"protocol": 1, "ready": true}));
        let resp_line = RpcFrame::Response(resp.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&resp_line).unwrap(), RpcFrame::Response(resp));

        let err = RpcResponse::err(json!(2), ERR_PERMISSION_DENIED, "permission_denied");
        let err_line = RpcFrame::Response(err.clone()).to_line();
        assert_eq!(RpcFrame::parse_line(&err_line).unwrap(), RpcFrame::Response(err));
    }

    #[test]
    fn host_call_parses_and_enforces_capabilities() {
        let mut caps = Capabilities::default();
        let info = HostCall::from_rpc("host.info", &json!({})).unwrap();
        assert!(info.check_capability(&caps).is_ok());

        let kv = HostCall::from_rpc("kv.set", &json!({"key": "k", "value": 42})).unwrap();
        assert!(kv.check_capability(&caps).is_ok());

        let list = HostCall::from_rpc("panes.list", &json!({})).unwrap();
        assert_eq!(list.check_capability(&caps), Err("panes = \"read\""));

        caps.panes = PanesCap::Read;
        assert!(list.check_capability(&caps).is_ok());

        let send = HostCall::from_rpc("panes.send", &json!({"pane": 1, "text": "ls", "enter": true})).unwrap();
        assert_eq!(send.check_capability(&caps), Err("panes = \"write\""));

        caps.panes = PanesCap::Write;
        assert!(send.check_capability(&caps).is_ok());

        let chip = HostCall::from_rpc(
            "ui.rail_chip",
            &json!({"id": "c1", "label": "ENG-42", "tone": "accent", "command": "sync"}),
        )
        .unwrap();
        assert_eq!(chip.check_capability(&caps), Err("ui = true"));
        caps.ui = true;
        assert!(chip.check_capability(&caps).is_ok());
    }
}
