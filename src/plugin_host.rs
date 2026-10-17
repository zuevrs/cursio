//! Session-server supervisor for out-of-process plugins (`~/.config/cursio/plugins/<id>/plugin.toml`).
//!
//! # Plugin Wire Protocol (v1)
//!
//! Every enabled, approved plugin runs as an isolated child process of the session server (`server.rs`)
//! in its own process group (`process_group(0)`), speaking newline-delimited JSON-RPC 2.0 over `stdin`
//! and `stdout`. `stderr` is plain UTF-8 text appended to `<data_dir>/plugins/<id>/log.txt` (rolling
//! 256 KiB cap).
//!
//! ## 1. Startup Handshake (Host -> Plugin, 2 s deadline)
//!
//! Immediately after spawning the plugin process, the host sends:
//! - Request: `cursio.hello`
//!   `{ "protocol": 1, "cursio_version": "...", "cursio_build": "...", "plugin_id": "...", "data_dir": "...", "config_dir": "...", "capabilities": [...], "settings": { ... } }`
//! - Response:
//!   `{ "protocol": 1, "ready": true, "commands": [...], "rail_chips": [...], "panels": [...] }`
//!
//! If the plugin answers with a different `protocol`, `ready: false`, an error, or fails to answer within
//! 2 seconds, it is marked `PluginStatus::Failed("handshake: ...")` and its process group is terminated.
//!
//! ## 2. Host -> Plugin Requests
//!
//! - `cursio.command { id: String, pane: Option<u32>, args: Value } -> { ok: bool, message: Option<String> }` (5 s deadline)
//! - `cursio.panel_render { id: String, width: u32 } -> { title: String, lines: Vec<PanelLine> }` (2 s deadline)
//! - `cursio.settings_changed { settings: BTreeMap<String, Value> } -> { ok: bool }` (2 s deadline)
//! - `cursio.shutdown {} -> { ok: bool }` (500 ms deadline before `SIGKILL` to the process group)
//!
//! ## 3. Host -> Plugin Notifications (One-way, no `id`)
//!
//! Sent only for event names declared in `[capabilities] events`, rate-limited to 20 events/s per plugin
//! with per-pane coalescing of `agent_state` and `cwd_changed`:
//! - `cursio.event` with `{ "kind": "<event>", ... }`:
//!   - `pane_started { pane, name, cwd, process, parent }`
//!   - `pane_exited { pane, code }`
//!   - `agent_state { pane, state, agent, message, task, activity }`
//!   - `subagent_wake { parent, child, wake_kind, summary }`
//!   - `command_started { pane }`
//!   - `command_finished { pane, exit, duration_ms }`
//!   - `cwd_changed { pane, cwd }`
//!
//! ## 4. Plugin -> Host Reverse RPC Requests
//!
//! Checked against the plugin's declared `[capabilities]` in `plugin.toml`; missing capabilities return
//! JSON-RPC error `-32001` (`permission_denied: capability <cap> not declared in plugin.toml`).
//!
//! - Always allowed:
//!   - `host.info {} -> { cursio_version, cursio_build, protocol: 1, safe_mode: bool }`
//!   - `kv.get { key } -> { value: Option<Value> }`
//!   - `kv.set { key, value } -> { ok: bool }` (max 64 keys, 16 KiB/value, 256 KiB total; `<data_dir>/plugins/<id>/kv.json`)
//!   - `kv.delete { key } -> { ok: bool }`
//!   - `kv.list {} -> { keys: Vec<String> }`
//!   - `settings.get {} -> { settings: BTreeMap<String, Value> }`
//!   - `log { level, message } -> { ok: bool }`
//! - Requires `panes = "read"` or `"write"`:
//!   - `panes.list {} -> { panes: Vec<PaneInfo> }`
//!   - `panes.read { pane, lines: Option<usize> } -> { text: String }` (plain screen, capped at 64 KiB)
//!   - `agents.roster {} -> ManagerRoster`
//! - Requires `panes = "write"`:
//!   - `panes.send { pane, text, enter } -> { ok: bool }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.keys { pane, keys } -> { ok: bool }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.spawn { name, cwd, command, parent, idem } -> { pane: u32 }` (subject to orchestration caps and 2 panes / 10 s; error `cap_reached`)
//!   - `panes.close { pane, subtree } -> { ok: bool }`
//!   - `agents.prompt { pane, text } -> { ok: bool }` (subject to the human-typing guard; error `busy_typing`)
//!   - `agents.answer { pane, option, label } -> { ok: bool, chosen: Option<String> }`
//! - Requires `ui = true`:
//!   - `ui.rail_chip { id, label, tone, command } -> { ok: bool }` (up to 4 chips per plugin; empty `label` removes)
//!   - `ui.toast { level, title, sub } -> { ok: bool }` (rate-limited to 1 toast per 5 s per plugin)
//!   - `ui.panel_invalidate { id } -> { ok: bool }`

#[allow(unused_imports)]
pub use crate::plugin_proto::*;
