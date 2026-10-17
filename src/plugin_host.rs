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

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

// ---- Manifest parsing & validation ------------------------------------------

/// Validates a plugin identifier against `[a-z0-9][a-z0-9-_]{0,47}`.
pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 48 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Validates that `entrypoint` is a non-empty relative path inside the plugin folder with no `..` or root components.
pub fn is_valid_entrypoint_path(entrypoint: &str) -> bool {
    let trimmed = entrypoint.trim();
    if trimmed.is_empty() {
        return false;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return false;
    }
    let mut has_normal = false;
    for comp in path.components() {
        match comp {
            Component::Normal(_) => has_normal = true,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    has_normal
}

/// Finds the 1-based line number of `needle` in `raw` (defaults to 1 if not found).
fn line_of(raw: &str, needle: &str) -> usize {
    if !needle.is_empty()
        && let Some(pos) = raw.find(needle)
    {
        return raw[..pos].bytes().filter(|&b| b == b'\n').count() + 1;
    }
    1
}

/// Converts a byte offset into a 1-based line number in `raw`.
fn line_at_offset(raw: &str, offset: usize) -> usize {
    let clamped = offset.min(raw.len());
    raw[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}

/// Parses and validates a `plugin.toml` string for a plugin living in folder `folder_name`.
///
/// Unknown top-level tables (`[build]`, `[source]`) are preserved in `manifest.extra` and ignored.
/// Any syntax or validation problem returns `Err("line N: ...")` suitable for `PluginStatus::Invalid`.
pub fn parse_manifest(raw: &str, folder_name: &str) -> Result<PluginManifest, String> {
    let toml_val: toml::Value = toml::from_str(raw).map_err(|err| {
        let line = err.span().map(|s| line_at_offset(raw, s.start)).unwrap_or(1);
        format!("line {line}: {}", err.message())
    })?;
    let json_val = serde_json::to_value(&toml_val).map_err(|e| format!("line 1: {e}"))?;
    let manifest: PluginManifest = serde_json::from_value(json_val).map_err(|err| {
        // Attempt to pinpoint the offending key in the TOML source.
        let msg = err.to_string();
        let line = msg
            .split('`')
            .nth(1)
            .map(|token| line_of(raw, token))
            .unwrap_or(1);
        format!("line {line}: {msg}")
    })?;

    validate_manifest(&manifest, raw, folder_name)?;
    Ok(manifest)
}

/// Validates semantic rules and caps on a parsed `PluginManifest`.
pub fn validate_manifest(manifest: &PluginManifest, raw: &str, folder_name: &str) -> Result<(), String> {
    let id = &manifest.plugin.id;
    if !is_valid_plugin_id(id) {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: plugin.id `{id}` must match [a-z0-9][a-z0-9-_]{{0,47}}"
        ));
    }
    if !folder_name.is_empty() && id != folder_name {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: plugin.id `{id}` does not match folder name `{folder_name}`"
        ));
    }
    if manifest.plugin.name.trim().is_empty() {
        let line = line_of(raw, "name");
        return Err(format!("line {line}: plugin.name cannot be empty"));
    }
    if manifest.plugin.version.trim().is_empty() {
        let line = line_of(raw, "version");
        return Err(format!("line {line}: plugin.version cannot be empty"));
    }
    if manifest.plugin.protocol != PROTOCOL_VERSION {
        let line = line_of(raw, "protocol");
        return Err(format!(
            "line {line}: unsupported plugin protocol {} (this Cursio supports protocol {PROTOCOL_VERSION})",
            manifest.plugin.protocol
        ));
    }
    if !is_valid_entrypoint_path(&manifest.plugin.entrypoint) {
        let line = line_of(raw, &manifest.plugin.entrypoint);
        return Err(format!(
            "line {line}: plugin.entrypoint `{}` must be a relative path inside the plugin folder with no `..`",
            manifest.plugin.entrypoint
        ));
    }

    for ev in &manifest.capabilities.events {
        if !KNOWN_EVENTS.contains(&ev.as_str()) {
            let line = line_of(raw, ev);
            return Err(format!(
                "line {line}: unknown capability event `{ev}` (expected one of: {})",
                KNOWN_EVENTS.join(", ")
            ));
        }
    }

    if manifest.commands.len() > MAX_COMMANDS {
        let line = line_of(raw, "[[commands]]");
        return Err(format!(
            "line {line}: plugin declares {} commands (at most {MAX_COMMANDS} allowed)",
            manifest.commands.len()
        ));
    }
    let mut seen_commands = HashSet::new();
    for cmd in &manifest.commands {
        if cmd.id.trim().is_empty() || cmd.title.trim().is_empty() {
            let line = line_of(raw, "[[commands]]");
            return Err(format!("line {line}: command `id` and `title` cannot be empty"));
        }
        if !seen_commands.insert(cmd.id.as_str()) {
            let line = line_of(raw, &cmd.id);
            return Err(format!("line {line}: duplicate command id `{}`", cmd.id));
        }
    }

    if manifest.panels.len() > MAX_PANELS {
        let line = line_of(raw, "[[panels]]");
        return Err(format!(
            "line {line}: plugin declares {} panels (at most {MAX_PANELS} allowed)",
            manifest.panels.len()
        ));
    }
    let mut seen_panels = HashSet::new();
    for panel in &manifest.panels {
        if panel.id.trim().is_empty() || panel.title.trim().is_empty() {
            let line = line_of(raw, "[[panels]]");
            return Err(format!("line {line}: panel `id` and `title` cannot be empty"));
        }
        if !seen_panels.insert(panel.id.as_str()) {
            let line = line_of(raw, &panel.id);
            return Err(format!("line {line}: duplicate panel id `{}`", panel.id));
        }
    }

    if manifest.settings.len() > MAX_SETTINGS {
        let line = line_of(raw, "[[settings]]");
        return Err(format!(
            "line {line}: plugin declares {} settings (at most {MAX_SETTINGS} allowed)",
            manifest.settings.len()
        ));
    }
    let mut seen_settings = HashSet::new();
    for setting in &manifest.settings {
        if setting.key.trim().is_empty() || setting.label.trim().is_empty() {
            let line = line_of(raw, "[[settings]]");
            return Err(format!("line {line}: setting `key` and `label` cannot be empty"));
        }
        if !seen_settings.insert(setting.key.as_str()) {
            let line = line_of(raw, &setting.key);
            return Err(format!("line {line}: duplicate setting key `{}`", setting.key));
        }
        match setting.kind {
            SettingKind::Bool => {
                if !setting.default.is_boolean() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a boolean", setting.key));
                }
            }
            SettingKind::String => {
                if !setting.default.is_string() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a string", setting.key));
                }
            }
            SettingKind::Int => {
                if !setting.default.is_i64() && !setting.default.is_u64() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be an integer", setting.key));
                }
            }
            SettingKind::Choice => {
                if setting.choices.is_empty() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: choice setting `{}` must declare non-empty `choices`",
                        setting.key
                    ));
                }
                let Some(def) = setting.default.as_str() else {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: choice setting `{}` default must be a string", setting.key));
                };
                if !setting.choices.iter().any(|c| c == def) {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: choice setting `{}` default `{def}` is not in `choices`",
                        setting.key
                    ));
                }
            }
        }
    }

    Ok(())
}

/// Checks that the manifest's `entrypoint` resolves to a regular file inside `plugin_dir`.
pub fn resolve_entrypoint(manifest: &PluginManifest, raw: &str, plugin_dir: &Path) -> Result<PathBuf, String> {
    if !is_valid_entrypoint_path(&manifest.plugin.entrypoint) {
        let line = line_of(raw, &manifest.plugin.entrypoint);
        return Err(format!(
            "line {line}: entrypoint `{}` is not a valid relative path",
            manifest.plugin.entrypoint
        ));
    }
    let path = plugin_dir.join(&manifest.plugin.entrypoint);
    let meta = std::fs::metadata(&path).map_err(|e| {
        let line = line_of(raw, &manifest.plugin.entrypoint);
        format!("line {line}: entrypoint `{}` is missing ({e})", manifest.plugin.entrypoint)
    })?;
    if !meta.is_file() {
        let line = line_of(raw, &manifest.plugin.entrypoint);
        return Err(format!(
            "line {line}: entrypoint `{}` is not a regular file",
            manifest.plugin.entrypoint
        ));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MANIFEST: &str = r#"
[plugin]
id = "linear-tasks"
name = "Linear Tasks"
version = "0.1.0"
description = "Show the current branch's Linear issue on the rail."
entrypoint = "bin/plugin"
protocol = 1

[capabilities]
panes = "none"
events = ["agent_state", "pane_exited"]
ui = true

[[commands]]
id = "sync"
title = "Linear: Sync Issues"
description = "Fetch assigned issues for the active project"

[[panels]]
id = "issues"
title = "Linear Issues"

[[settings]]
key = "team"
label = "Team key"
kind = "string"
default = "ENG"
choices = []
description = "Short Linear team key"

[build]
language = "rust"

[source]
repo = "https://example.com/linear-tasks.git"
"#;

    #[test]
    fn manifest_parses_sample_and_preserves_unknown_top_level_tables() {
        let parsed = parse_manifest(SAMPLE_MANIFEST, "linear-tasks").expect("valid manifest");
        assert_eq!(parsed.plugin.id, "linear-tasks");
        assert_eq!(parsed.plugin.name, "Linear Tasks");
        assert_eq!(parsed.plugin.version, "0.1.0");
        assert_eq!(parsed.plugin.entrypoint, "bin/plugin");
        assert_eq!(parsed.plugin.protocol, 1);
        assert_eq!(parsed.capabilities.panes, PanesCap::None);
        assert_eq!(parsed.capabilities.events, vec!["agent_state", "pane_exited"]);
        assert!(parsed.capabilities.ui);
        assert_eq!(parsed.commands.len(), 1);
        assert_eq!(parsed.panels.len(), 1);
        assert_eq!(parsed.settings.len(), 1);
        assert!(parsed.extra.contains_key("build"));
        assert!(parsed.extra.contains_key("source"));
    }

    #[test]
    fn manifest_rejects_id_mismatch_traversal_unknown_events_and_cap_overflows_with_line_numbers() {
        let mismatch = parse_manifest(SAMPLE_MANIFEST, "wrong-folder").unwrap_err();
        assert!(mismatch.starts_with("line 3:"), "got: {mismatch}");
        assert!(mismatch.contains("does not match folder name"));

        let bad_id = SAMPLE_MANIFEST.replace("id = \"linear-tasks\"", "id = \"_Bad!\"");
        let err = parse_manifest(&bad_id, "_Bad!").unwrap_err();
        assert!(err.starts_with("line 3:"), "got: {err}");

        let traversal = SAMPLE_MANIFEST.replace("entrypoint = \"bin/plugin\"", "entrypoint = \"../escape\"");
        let err = parse_manifest(&traversal, "linear-tasks").unwrap_err();
        assert!(err.starts_with("line 7:"), "got: {err}");
        assert!(err.contains("no `..`"));

        let bad_ev = SAMPLE_MANIFEST.replace("\"pane_exited\"", "\"secret_event\"");
        let err = parse_manifest(&bad_ev, "linear-tasks").unwrap_err();
        assert!(err.starts_with("line 12:"), "got: {err}");
        assert!(err.contains("unknown capability event `secret_event`"));

        let mut many_panels = SAMPLE_MANIFEST.to_string();
        many_panels.push_str("\n[[panels]]\nid = \"p2\"\ntitle = \"P2\"\n[[panels]]\nid = \"p3\"\ntitle = \"P3\"\n");
        let err = parse_manifest(&many_panels, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 2 allowed"), "got: {err}");

        let mut many_cmds = SAMPLE_MANIFEST.to_string();
        for i in 0..17 {
            many_cmds.push_str(&format!("\n[[commands]]\nid = \"c{i}\"\ntitle = \"C {i}\"\n"));
        }
        let err = parse_manifest(&many_cmds, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 16 allowed"), "got: {err}");

        let syntax_err = parse_manifest("[plugin\nid = 1", "foo").unwrap_err();
        assert!(syntax_err.starts_with("line 1:"), "got: {syntax_err}");
    }
}
