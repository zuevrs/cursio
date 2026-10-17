//! Session-server supervisor for out-of-process plugins (`~/.config/cursio/plugins/<id>/plugin.toml`).
//!
//! # Plugin Wire Protocol (v1)
//!
//! Every enabled, approved plugin runs as an isolated child process of the session server (`server.rs`)
//! in its own process group (`process_group(0)`), speaking newline-delimited JSON objects over `stdin`
//! and `stdout` (UTF-8, at most 256 KiB per line). `stderr` is plain UTF-8 text appended to a rolling
//! `<data_dir>/plugins/<id>/log.txt` (256 KiB cap).
//!
//! ## 1. Framing & Version Rule
//!
//! - One JSON object per line (`\n`), UTF-8, maximum 256 KiB per line (`MAX_LINE_BYTES`).
//! - Requests have `{ "id": <number|string>, "method": "<name>", "params": { ... } }`.
//! - Notifications omit `"id"`: `{ "method": "<name>", "params": { ... } }`.
//! - Responses have `{ "id": <id>, "result": <value> }` or `{ "id": <id>, "error": { "code": "<word>", "message": "..." } }`.
//! - Error codes are small words: `refused`, `busy_typing`, `cap_reached`, `unknown_method`, `bad_params`, `timeout`, `not_yours`.
//! - **Version rule**: the host speaks `protocol = 1` (`PROTOCOL_VERSION`). A plugin whose manifest or `init`
//!   reply declares a higher `protocol` than the host knows is refused with a clear status (`Invalid` or `Failed`).
//!
//! ## 2. Host -> Plugin Requests & Notifications
//!
//! - `init` (`{ protocol: 1, id, dir, data_dir, settings, machine }`, 2000 ms budget):
//!   the plugin answers with `{ protocol: 1, commands, rail_chips, panels, events }` (what it adds and which
//!   event names it wants).
//! - `command` (`{ id, pane? }`, 2000 ms budget): runs a command declared by the plugin.
//! - `shutdown` (`{}`): asks the plugin to exit cleanly before its process group is killed.
//! - `event` (notification, `{ kind, pane?, ts, ... }`): sent for subscribed event kinds (`pane_started`,
//!   `pane_exited`, `agent_state`, `subagent_wake`, `command_started`, `command_finished`, `cwd_changed`),
//!   rate-limited to 20 events/s per plugin with 250 ms coalescing for bursts of `agent_state` on one pane.
//!
//! ## 3. Plugin -> Host Requests & Notifications
//!
//! - Requests (answered with `result` or `error { code, message }`):
//!   - `host.info` -> `{ cursio_version, cursio_build, protocol: 1, safe_mode, machine }`
//!   - `panes.list` -> `{ panes: Vec<PaneInfo> }` (same shape as `cursio ps --json`, including `parent` and `children`)
//!   - `panes.focused` -> `{ pane: Option<u32> }`
//!   - `panes.read { pane, lines? }` -> `{ text: String }`
//!   - `panes.send { pane, text, enter? }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.keys { pane, keys }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `panes.spawn { name?, cwd?, command?, parent?, idem? }` -> `{ pane: u32 }` (subject to `[orchestration]` caps and 2 panes / 10 s; error `cap_reached`)
//!   - `panes.close { pane, subtree? }` -> `{ ok: true }` (only for a pane this plugin started or one below it; error `not_yours` otherwise)
//!   - `agents.start { name?, cwd?, command, prompt?, parent?, idem? }` -> `{ pane: u32 }` (subject to `[orchestration]` caps and 2 panes / 10 s; error `cap_reached`)
//!   - `agents.prompt { pane, text }` -> `{ ok: true }` (subject to the human-typing guard; error `busy_typing`)
//!   - `agents.wait { panes, states?, any?, timeout_ms? }` -> `{ pane, state, exit_code, timed_out }`
//!   - `agents.answer { pane, option?, label? }` -> `{ ok: true, chosen }`
//!   - `agents.roster` -> `ManagerRoster`
//!   - `agents.explain { pane }` -> `PaneExplain`
//!   - `kv.get { key }` -> `{ value: Option<Value> }`
//!   - `kv.set { key, value }` -> `{ ok: true }` (persisted in `<data_dir>/plugins/<id>/kv.json`, capped at 1 MiB)
//!   - `kv.delete { key }` -> `{ ok: true }`
//!   - `settings.get` -> `{ settings: BTreeMap<String, Value> }` (values from `[plugin.<id>]` for keys declared in `plugin.toml`)
//! - Notifications:
//!   - `log { level, message }`
//!   - `ui.toast { level, title, sub? }`
//!   - `ui.rail.set { id, label, tone?, command? }` and `ui.rail.clear { id }`
//!   - `ui.panel.set { id, title?, content }` (accepted and kept per plugin; drawn by `plugins_4_surfaces`)
//!   - `ui.open { path_or_url }`
//!
//! ## 4. Budgets & Supervision (`Budgets`)
//!
//! - `init` or `command` reply: 2000 ms (`call_timeout`).
//! - Pipe write blocked: 2000 ms (`pipe_timeout`).
//! - Line length: 256 KiB (`max_line_bytes`).
//! - Memory RSS: 64 MiB (`max_rss_bytes`), sampled every 5 s (`memory_poll`).
//! - Event rate: 20 events/s per plugin, with 250 ms coalescing window for `agent_state` per pane.
//! - Circuit breaker: 1st failure restarts after 1 s, 2nd after 2 s, 3rd failure within 60 s marks the
//!   plugin `PluginStatus::Failed(reason)`, kills its process group (`SIGTERM`, then `SIGKILL` after 200 ms),
//!   and does not restart until `reload` or a new `enable`.
//! - A plugin never keeps the session server alive when all windows and panes are gone.

#[allow(unused_imports)]
pub use crate::plugin_proto::*;

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

const KNOWN_TOP_KEYS: &[&str] = &[
    "id",
    "name",
    "version",
    "description",
    "protocol",
    "run",
    "build",
    "commands",
    "rail",
    "panels",
    "fences",
    "settings",
    "plugin",
];

// ---- Manifest parsing & validation ------------------------------------------

/// Validates a plugin identifier against `[a-z0-9][a-z0-9-]{0,39}`.
pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Validates that a relative executable path in `run[0]` contains no `..` traversal when it is a relative path.
pub fn is_safe_run_program(program: &str) -> bool {
    let trimmed = program.trim();
    if trimmed.is_empty() {
        return false;
    }
    let path = Path::new(trimmed);
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return false;
        }
    }
    true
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
/// Unknown top-level tables (`[[tools]]`, `[[cli]]`, `[[pane_actions]]`, `[[composer_actions]]`, `[[openers]]`, etc.)
/// are recorded in `manifest.unknown` and ignored so an older Cursio never refuses a newer manifest.
/// Any syntax or validation problem returns `Err("line N: ...")` suitable for `PluginStatus::Invalid`.
pub fn parse_manifest(raw: &str, folder_name: &str) -> Result<PluginManifest, String> {
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "line 1: manifest is {} bytes (at most {MAX_MANIFEST_BYTES} bytes allowed)",
            raw.len()
        ));
    }
    let mut table: toml::map::Map<String, toml::Value> = toml::from_str(raw).map_err(|err| {
        let line = err.span().map(|s| line_at_offset(raw, s.start)).unwrap_or(1);
        format!("line {line}: {}", err.message())
    })?;

    // If a manifest wraps header fields in `[plugin]`, hoist them to the top level if not already set.
    if let Some(toml::Value::Table(plugin_sec)) = table.remove("plugin") {
        for (k, v) in plugin_sec {
            if k == "entrypoint" && !table.contains_key("run") {
                if let Some(s) = v.as_str() {
                    table.insert("run".to_string(), toml::Value::Array(vec![toml::Value::String(s.to_string())]));
                }
            } else {
                table.entry(k).or_insert(v);
            }
        }
    }

    let mut unknown = Vec::new();
    let keys: Vec<String> = table.keys().cloned().collect();
    for key in keys {
        if !KNOWN_TOP_KEYS.contains(&key.as_str()) {
            table.remove(&key);
            unknown.push(key);
        }
    }

    let json_val = serde_json::to_value(&table).map_err(|e| format!("line 1: {e}"))?;
    let mut manifest: PluginManifest = serde_json::from_value(json_val).map_err(|err| {
        let msg = err.to_string();
        let line = msg
            .split('`')
            .nth(1)
            .map(|token| line_of(raw, token))
            .unwrap_or(1);
        format!("line {line}: {msg}")
    })?;
    manifest.unknown = unknown;

    validate_manifest(&manifest, raw, folder_name)?;
    Ok(manifest)
}

/// Validates semantic rules and caps on a parsed `PluginManifest`.
pub fn validate_manifest(manifest: &PluginManifest, raw: &str, folder_name: &str) -> Result<(), String> {
    let id = &manifest.id;
    if !is_valid_plugin_id(id) {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: id `{id}` must match [a-z0-9][a-z0-9-]{{0,39}}"
        ));
    }
    if !folder_name.is_empty() && id != folder_name {
        let line = line_of(raw, id);
        return Err(format!(
            "line {line}: id `{id}` does not match folder name `{folder_name}`"
        ));
    }
    if manifest.name.trim().is_empty() {
        let line = line_of(raw, "name");
        return Err(format!("line {line}: name cannot be empty"));
    }
    if manifest.version.trim().is_empty() {
        let line = line_of(raw, "version");
        return Err(format!("line {line}: version cannot be empty"));
    }
    if manifest.protocol > PROTOCOL_VERSION || manifest.protocol == 0 {
        let line = line_of(raw, "protocol");
        return Err(format!(
            "line {line}: unsupported protocol {} (this Cursio supports protocol {PROTOCOL_VERSION})",
            manifest.protocol
        ));
    }
    if manifest.run.is_empty() || !is_safe_run_program(&manifest.run[0]) {
        let line = line_of(raw, "run");
        return Err(format!(
            "line {line}: `run` must be a non-empty argv list with no `..` path traversal"
        ));
    }
    if let Some(build) = &manifest.build
        && (build.is_empty() || build[0].trim().is_empty())
    {
        let line = line_of(raw, "build");
        return Err(format!("line {line}: `build` cannot be an empty command list"));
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

    if manifest.rail.len() > MAX_RAIL_CHIPS {
        let line = line_of(raw, "[[rail]]");
        return Err(format!(
            "line {line}: plugin declares {} rail chips (at most {MAX_RAIL_CHIPS} allowed)",
            manifest.rail.len()
        ));
    }
    let mut seen_rail = HashSet::new();
    for chip in &manifest.rail {
        if chip.id.trim().is_empty() || chip.title.trim().is_empty() {
            let line = line_of(raw, "[[rail]]");
            return Err(format!("line {line}: rail `id` and `title` cannot be empty"));
        }
        if !seen_rail.insert(chip.id.as_str()) {
            let line = line_of(raw, &chip.id);
            return Err(format!("line {line}: duplicate rail id `{}`", chip.id));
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

    if manifest.fences.len() > MAX_FENCES {
        let line = line_of(raw, "[[fences]]");
        return Err(format!(
            "line {line}: plugin declares {} fences (at most {MAX_FENCES} allowed)",
            manifest.fences.len()
        ));
    }
    let mut seen_fences = HashSet::new();
    for fence in &manifest.fences {
        if fence.lang.trim().is_empty() {
            let line = line_of(raw, "[[fences]]");
            return Err(format!("line {line}: fence `lang` cannot be empty"));
        }
        if !seen_fences.insert(fence.lang.as_str()) {
            let line = line_of(raw, &fence.lang);
            return Err(format!("line {line}: duplicate fence lang `{}`", fence.lang));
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
        if setting.key.trim().is_empty() || setting.title.trim().is_empty() {
            let line = line_of(raw, "[[settings]]");
            return Err(format!("line {line}: setting `key` and `title` cannot be empty"));
        }
        if !seen_settings.insert(setting.key.as_str()) {
            let line = line_of(raw, &setting.key);
            return Err(format!("line {line}: duplicate setting key `{}`", setting.key));
        }
        match setting.kind {
            SettingKind::Switch => {
                if !setting.default.is_boolean() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a boolean", setting.key));
                }
            }
            SettingKind::Text => {
                if !setting.default.is_string() {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a string", setting.key));
                }
            }
            SettingKind::Number => {
                let Some(num) = setting.default.as_f64() else {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` default must be a number", setting.key));
                };
                if let (Some(min), Some(max)) = (setting.min, setting.max)
                    && min > max
                {
                    let line = line_of(raw, &setting.key);
                    return Err(format!("line {line}: setting `{}` min ({min}) exceeds max ({max})", setting.key));
                }
                if setting.min.is_some_and(|min| num < min) || setting.max.is_some_and(|max| num > max) {
                    let line = line_of(raw, &setting.key);
                    return Err(format!(
                        "line {line}: setting `{}` default ({num}) is outside [min, max]",
                        setting.key
                    ));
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

/// Resolves the first word of `manifest.run` in `plugin_dir` first, then in `PATH`.
pub fn resolve_run_argv(manifest: &PluginManifest, plugin_dir: &Path) -> Result<(PathBuf, Vec<String>), String> {
    let Some(first) = manifest.run.first() else {
        return Err("manifest `run` is empty".into());
    };
    if !is_safe_run_program(first) {
        return Err(format!("`run` program `{first}` is not a safe path"));
    }
    let args = manifest.run[1..].to_vec();
    let candidate = plugin_dir.join(first);
    if candidate.is_file() {
        return Ok((candidate, args));
    }
    if first.contains('/') {
        return Err(format!("program `{first}` was not found in {}", plugin_dir.display()));
    }
    Ok((PathBuf::from(first), args))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MANIFEST: &str = r#"
id = "linear-tasks"
name = "Linear Tasks"
version = "0.1.0"
description = "Show the current branch's Linear issue on the rail."
protocol = 1
run = ["bin/plugin", "--serve"]
build = ["cargo", "build", "--release"]

[[commands]]
id = "sync"
title = "Linear: Sync Issues"
keywords = ["linear", "issues"]

[[rail]]
id = "issue"
title = "Current Issue"

[[panels]]
id = "issues"
title = "Linear Issues"

[[fences]]
lang = "linear"

[[settings]]
key = "team"
kind = "text"
title = "Team key"
default = "ENG"

[[settings]]
key = "poll_secs"
kind = "number"
title = "Poll interval"
default = 30
min = 5
max = 300

[[tools]]
name = "linear_fetch"

[[openers]]
pattern = "*.linear"
"#;

    #[test]
    fn manifest_parses_all_sections_and_records_unknown_tables_as_ignored() {
        let parsed = parse_manifest(SAMPLE_MANIFEST, "linear-tasks").expect("valid manifest");
        assert_eq!(parsed.id, "linear-tasks");
        assert_eq!(parsed.name, "Linear Tasks");
        assert_eq!(parsed.version, "0.1.0");
        assert_eq!(parsed.protocol, 1);
        assert_eq!(parsed.run, vec!["bin/plugin", "--serve"]);
        assert_eq!(parsed.build.as_deref(), Some(&["cargo".to_string(), "build".to_string(), "--release".to_string()][..]));
        assert_eq!(parsed.commands.len(), 1);
        assert_eq!(parsed.commands[0].keywords, vec!["linear", "issues"]);
        assert_eq!(parsed.rail.len(), 1);
        assert_eq!(parsed.panels.len(), 1);
        assert_eq!(parsed.fences.len(), 1);
        assert_eq!(parsed.settings.len(), 2);
        assert!(parsed.unknown.contains(&"tools".to_string()));
        assert!(parsed.unknown.contains(&"openers".to_string()));
        assert_eq!(parsed.ignored_note().as_deref(), Some("ignored: openers, tools"));
    }

    #[test]
    fn manifest_rejects_id_mismatch_higher_protocol_and_cap_overflows_with_line_numbers() {
        let mismatch = parse_manifest(SAMPLE_MANIFEST, "wrong-folder").unwrap_err();
        assert!(mismatch.starts_with("line 2:"), "got: {mismatch}");
        assert!(mismatch.contains("does not match folder name"));

        let bad_id = SAMPLE_MANIFEST.replace("id = \"linear-tasks\"", "id = \"bad_underscore\"");
        let err = parse_manifest(&bad_id, "bad_underscore").unwrap_err();
        assert!(err.starts_with("line 2:"), "got: {err}");

        let higher_proto = SAMPLE_MANIFEST.replace("protocol = 1", "protocol = 2");
        let err = parse_manifest(&higher_proto, "linear-tasks").unwrap_err();
        assert!(err.starts_with("line 6:"), "got: {err}");
        assert!(err.contains("unsupported protocol 2"));

        let mut many_panels = SAMPLE_MANIFEST.to_string();
        for i in 0..4 {
            many_panels.push_str(&format!("\n[[panels]]\nid = \"p{i}\"\ntitle = \"P{i}\"\n"));
        }
        let err = parse_manifest(&many_panels, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 4 allowed"), "got: {err}");

        let mut many_cmds = SAMPLE_MANIFEST.to_string();
        for i in 0..32 {
            many_cmds.push_str(&format!("\n[[commands]]\nid = \"c{i}\"\ntitle = \"C {i}\"\n"));
        }
        let err = parse_manifest(&many_cmds, "linear-tasks").unwrap_err();
        assert!(err.contains("at most 32 allowed"), "got: {err}");

        let syntax_err = parse_manifest("id = [unclosed", "foo").unwrap_err();
        assert!(syntax_err.starts_with("line 1:"), "got: {syntax_err}");
    }
}
