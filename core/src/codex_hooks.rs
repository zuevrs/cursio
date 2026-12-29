//! Codex's hooks.
//!
//! Codex reads hooks from `hooks.json` in its folder, written the way Claude
//! Code's settings are, and runs each with the report of what happened on its
//! standard input. It runs only the ones it was told to trust. What it knows
//! them by is kept in its `config.toml`: for each hook a table
//! `[hooks.state."<hooks.json>:<event>:<entry>:<hook>"]` that has a
//! `trusted_hash`, the SHA-256 of what the hook is (below). A hook that is
//! new, or was changed since, is skipped until it is looked at in Codex's
//! `/hooks`.
//!
//! Cursio's own hooks are added to `hooks.json` among the others, and can have
//! that trust recorded, so that it takes one command rather than two steps,
//! one of them in Codex. Nothing that is not Cursio's is touched.

use crate::install;
use crate::sha256;
use crate::vendors::codex::{CODEX_EVENTS, codex_folder, codex_hook, codex_remove, notify_is_ours};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// How many seconds Codex lets a hook take when the hook does not say.
const DEFAULT_TIMEOUT: u64 = 600;

/// Where Codex keeps its hooks.
pub fn hooks_path() -> PathBuf {
    codex_folder().join("hooks.json")
}

/// How many seconds Codex gives a hook, which is what it knows it by: the
/// `timeout` the hook has (but not less than one), or six hundred for one that
/// has none. A hook of `SessionEnd` or `Interrupt` gets one when it has none, and
/// three at the most.
fn seconds_of(event: &str, hook: &Value) -> u64 {
    let brief = matches!(event, "SessionEnd" | "Interrupt");
    let seconds = hook.get("timeout").and_then(Value::as_u64).unwrap_or(if brief { 1 } else { DEFAULT_TIMEOUT }).max(1);
    if brief { seconds.min(3) } else { seconds }
}

/// An event's name as Codex writes it in the keys it keeps: `SessionStart`
/// is `session_start`.
fn snake(event: &str) -> String {
    let mut name = String::new();
    for (at, letter) in event.chars().enumerate() {
        if letter.is_uppercase() {
            if at > 0 {
                name.push('_');
            }
            name.extend(letter.to_lowercase());
        } else {
            name.push(letter);
        }
    }
    name
}

/// A value as JSON written in the one way there is for it: the keys of an
/// object in order, no spaces.
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(members) => {
            let mut keys: Vec<&String> = members.keys().collect();
            keys.sort();
            let members: Vec<String> =
                keys.into_iter().map(|key| format!("{}:{}", Value::String(key.clone()), canonical(&members[key]))).collect();
            format!("{{{}}}", members.join(","))
        }
        Value::Array(items) => format!("[{}]", items.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// What Codex knows a hook by: the event, the matcher of its entry if it has
/// one, and the hook with what it is told to do and how long it may take.
/// Nothing else counts (a message to show while it runs does not), and
/// what is left out is what it is by default.
pub fn hash_of(event: &str, entry: &Value, hook: &Value) -> String {
    hash_for(event, entry, hook, cfg!(windows))
}

/// The command of a hook that Codex runs, and so hashes, when it is built for Windows (`windows`) or for another
/// system. On Windows it is the hook's `commandWindows` (`command_windows`) if it has one, and its `command`
/// otherwise; Codex picks it before it hashes anything (`append_matcher_groups` of `hooks/src/engine/discovery.rs`),
/// and what it hashes is a hook with no `command_windows` left, so that the field counts for nothing of itself.
/// Elsewhere it is `command`. A hook that Cursio writes has no `commandWindows` (its `command` is the line for the
/// system it is written on), so this is for the entry of a hook that someone else added a Windows line to.
fn command_for(hook: &Value, windows: bool) -> Value {
    let own = hook.get("command").cloned().unwrap_or(Value::Null);
    if !windows {
        return own;
    }
    ["commandWindows", "command_windows"]
        .into_iter()
        .find_map(|key| hook.get(key).and_then(Value::as_str))
        .map_or(own, |windows| Value::String(windows.to_string()))
}

/// `hash_of`, for Codex on Windows or on another system (so that a test asks both).
fn hash_for(event: &str, entry: &Value, hook: &Value, windows: bool) -> String {
    let timeout = seconds_of(event, hook);
    let mut known = json!({
        "event_name": snake(event),
        "hooks": [{
            "type": "command",
            "command": command_for(hook, windows),
            "timeout": timeout,
            "async": hook.get("async").and_then(Value::as_bool).unwrap_or(false),
        }],
    });
    if let Some(matcher) = entry.get("matcher").and_then(Value::as_str) {
        known["matcher"] = Value::String(matcher.to_string());
    }
    format!("sha256:{}", sha256::hex(canonical(&known).as_bytes()))
}

/// The name under which Codex keeps what it was told of a hook: where it is
/// written, and the place in it.
fn key_of(hooks: &Path, event: &str, entry: usize, hook: usize) -> String {
    format!("{}:{}:{entry}:{hook}", hooks.display(), snake(event))
}

/// One hook of Cursio's that stands in `hooks.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mine {
    pub event: String,
    pub key: String,
    pub hash: String,
}

/// Cursio's hooks that `hooks.json` (the text of it, if there is a file) has,
/// and what Codex would have to be told to trust each.
pub fn mine(hooks: &Path, text: Option<&str>) -> Result<Vec<Mine>, String> {
    let settings = install::parse_json(text)?;
    let mut found = Vec::new();
    let Some(events) = settings.get("hooks").and_then(Value::as_object) else {
        return Ok(found);
    };
    for (event, entries) in events {
        for (entry_at, entry) in entries.as_array().into_iter().flatten().enumerate() {
            for (hook_at, hook) in entry.get("hooks").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if install::is_ours(hook, "codex") {
                    found.push(Mine {
                        event: event.clone(),
                        key: key_of(hooks, event, entry_at, hook_at),
                        hash: hash_of(event, entry, hook),
                    });
                }
            }
        }
    }
    Ok(found)
}

// ---- hooks.json -------------------------------------------------------------------

/// `hooks.json` with Cursio's hooks in it, and which events they were added
/// to; `None` when they were all there already.
pub fn add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    install::hooks_add(text, "codex", &CODEX_EVENTS, &codex_hook())
}

/// `hooks.json` without Cursio's hooks, and which events had them; `None` when
/// there were none.
pub fn remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    install::hooks_remove(text, "codex")
}

// ---- config.toml ----------------------------------------------------------------

/// What Codex's config says of a hook of Cursio's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// It was told to trust it.
    Trusted,
    /// It was not told anything: the hook is new.
    Not,
    /// It was told to trust something else: the hook was changed since.
    Changed,
    /// Trusted, and then turned off by the user, which is theirs to decide.
    Off,
}

fn parse_config(text: Option<&str>) -> Result<toml::Table, String> {
    toml::from_str::<toml::Table>(text.unwrap_or(""))
        .map_err(|error| format!("is not valid TOML ({})", error.message()))
}

/// The table Codex keeps about the hooks, if the config has one.
fn state_of(config: &toml::Table) -> Option<&toml::Table> {
    config.get("hooks")?.as_table()?.get("state")?.as_table()
}

/// How Codex stands to one hook of Cursio's.
pub fn trust_of(config: &toml::Table, one: &Mine) -> Trust {
    let Some(entry) = state_of(config).and_then(|state| state.get(&one.key)).and_then(toml::Value::as_table) else {
        return Trust::Not;
    };
    match entry.get("trusted_hash").and_then(toml::Value::as_str) {
        None => Trust::Not,
        Some(hash) if hash != one.hash => Trust::Changed,
        Some(_) if entry.get("enabled").and_then(toml::Value::as_bool) == Some(false) => Trust::Off,
        Some(_) => Trust::Trusted,
    }
}

/// One program of a `hooks.json` that Codex skips, with what a person needs in order to decide on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub event: String,
    /// The name that Codex keeps what it was told of the hook under, built from the REAL path of the file: Codex follows a link before it keys a file, so a line
    /// written under this name is the one that it reads (`trust` writes it).
    pub key: String,
    /// What the hook is now (`hash_of`): what a press of Trust would tell Codex to trust.
    pub hash: String,
    /// The program, as the file says it.
    pub command: String,
    /// `Not` where Codex was never told anything of it (a new hook), `Changed` where it was told to trust something else (the hook was changed since).
    pub trust: Trust,
}

/// The programs of `hooks.json` that Codex skips: every hook with a command that is not Cursio's and that Codex was never told to trust, or was told to trust when it was
/// something else (`trust_of`, which is the rule for any entry: the hash is of the entry and the key is the file's own path, and a hook that was trusted and then turned
/// off is the person's own decision and is not listed). A skipped hook gives no sign anywhere in a Thread. Codex keys what it knows by the real path of the file, and a folder that is
/// itself a link may be given as it stands, so a table under either key is the trust. In the order of the file.
pub fn skipped_hooks(hooks: &Path, hooks_text: Option<&str>, config_text: Option<&str>) -> Result<Vec<Skipped>, String> {
    let settings = install::parse_json(hooks_text)?;
    let config = parse_config(config_text)?;
    let real = crate::os_fs::canonical(hooks).unwrap_or_else(|_| hooks.to_path_buf());
    let mut found = Vec::new();
    let Some(events) = settings.get("hooks").and_then(Value::as_object) else {
        return Ok(found);
    };
    for (event, entries) in events {
        for (entry_at, entry) in entries.as_array().into_iter().flatten().enumerate() {
            for (hook_at, hook) in entry.get("hooks").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if hook.get("command").is_none() || install::is_ours(hook, "codex") {
                    continue;
                }
                let hash = hash_of(event, entry, hook);
                let (mut told, mut changed) = (false, false);
                for file in [hooks, real.as_path()] {
                    let one = Mine { event: event.clone(), key: key_of(file, event, entry_at, hook_at), hash: hash.clone() };
                    match trust_of(&config, &one) {
                        Trust::Trusted | Trust::Off => told = true,
                        Trust::Changed => changed = true,
                        Trust::Not => {}
                    }
                }
                if !told {
                    let command = hook.get("command").and_then(Value::as_str).map_or_else(|| hook["command"].to_string(), str::to_string);
                    found.push(Skipped {
                        event: event.clone(),
                        key: key_of(&real, event, entry_at, hook_at),
                        hash,
                        command,
                        trust: if changed { Trust::Changed } else { Trust::Not },
                    });
                }
            }
        }
    }
    Ok(found)
}

/// How the hooks of Cursio's stand with Codex, counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// How many of the events have a hook of Cursio's.
    pub present: usize,
    /// How many of the hooks of Cursio's Codex was told to trust.
    pub trusted: usize,
    /// How many hooks of Cursio's there are.
    pub hooks: usize,
    /// Whether the config has a `notify` of Cursio's from before there were hooks.
    pub notify: bool,
}

/// How the hooks of Cursio's stand, from the text of `hooks.json` and of
/// Codex's config (nothing, when there is no file); what is wrong with either
/// if it cannot be read, with where it is.
pub fn standing(
    hooks: &Path,
    hooks_text: Option<&str>,
    config_path: &Path,
    config_text: Option<&str>,
) -> Result<Standing, String> {
    let wrong = |path: &Path| {
        let path = path.display().to_string();
        move |problem: String| format!("{path} {problem}")
    };
    let present = install::hooks_has(hooks_text, "codex", &CODEX_EVENTS).map_err(wrong(hooks))?.len();
    let found = mine(hooks, hooks_text).map_err(wrong(hooks))?;
    let config = parse_config(config_text).map_err(wrong(config_path))?;
    Ok(Standing {
        present,
        trusted: found.iter().filter(|one| trust_of(&config, one) == Trust::Trusted).count(),
        hooks: found.len(),
        notify: notify_is_ours(&config) == Some(true),
    })
}

/// A key as a TOML table's name, quoted the one way. A name with a line
/// break in it is not one Cursio writes.
fn quoted(key: &str) -> Result<String, String> {
    if key.chars().any(char::is_control) {
        return Err(format!("has a path with a control character in it ({key:?}); Cursio left it alone"));
    }
    Ok(format!("\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// The key that a `[hooks.state."..."]` line is the head of, however it is
/// quoted.
fn head_of(line: &str) -> Option<String> {
    let line = line.trim();
    if !line.starts_with("[hooks.state.") || !line.ends_with(']') || line.starts_with("[[") {
        return None;
    }
    let table = toml::from_str::<toml::Table>(&format!("{line}\n")).ok()?;
    let state = table.get("hooks")?.as_table()?.get("state")?.as_table()?;
    (state.len() == 1).then(|| state.keys().next().cloned()).flatten()
}

/// Where the lines of the table that begins at `head` end: before the next
/// table, or the end. The comment that stands right above the next table (with
/// no blank line between) says what that table is, and so it is the next
/// table's and not this one's, and so are the blank lines above the comment.
fn body_end(lines: &[String], head: usize) -> usize {
    let Some(next) = lines[head + 1..].iter().position(|line| line.trim_start().starts_with('[')).map(|at| head + 1 + at) else {
        return lines.len();
    };
    let mut end = next;
    while end > head + 1 && lines[end - 1].trim_start().starts_with('#') {
        end -= 1;
    }
    if end == next {
        return next;
    }
    while end > head + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    end
}

/// The config with those keys left out of what Codex keeps about its hooks,
/// and the tables that leaves empty, so that two configs can be compared for
/// what is not those.
fn without(mut config: toml::Table, keys: &[String]) -> toml::Table {
    if let Some(hooks) = config.get_mut("hooks").and_then(toml::Value::as_table_mut) {
        if let Some(state) = hooks.get_mut("state").and_then(toml::Value::as_table_mut) {
            for key in keys {
                state.remove(key);
            }
            if state.is_empty() {
                hooks.remove("state");
            }
        }
        if hooks.is_empty() {
            config.remove("hooks");
        }
    }
    config
}

/// The line break a config is written with: a file that has CRLF in it keeps it, for every line that is joined again, and for the lines
/// that are added (a config a person keeps in a repository from a Windows machine has every line ending in CRLF, and each of them is
/// the person's).
fn line_break_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// The config with Codex told to trust these hooks. Where a table for one is
/// there, the hash in it is put right; the rest are added after everything
/// else. `None` when they are all trusted already. What was in the config is
/// still there: that is checked before it is given back.
pub fn trust(text: Option<&str>, hooks: &[Mine]) -> Result<Option<String>, String> {
    let before = parse_config(text)?;
    let wanted: Vec<&Mine> = hooks
        .iter()
        .filter(|one| matches!(trust_of(&before, one), Trust::Not | Trust::Changed))
        .collect();
    if wanted.is_empty() {
        return Ok(None);
    }
    let mut lines: Vec<String> = text.unwrap_or("").lines().map(str::to_string).collect();
    for one in &wanted {
        let line = format!("trusted_hash = \"{}\"", one.hash);
        match lines.iter().position(|line| head_of(line).as_deref() == Some(one.key.as_str())) {
            Some(head) => {
                let end = body_end(&lines, head);
                match lines[head + 1..end].iter().position(|line| line.trim_start().starts_with("trusted_hash")) {
                    Some(at) => lines[head + 1 + at] = line,
                    None => lines.insert(head + 1, line),
                }
            }
            None => {
                if lines.last().is_some_and(|last| !last.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(format!("[hooks.state.{}]", quoted(&one.key)?));
                lines.push(line);
            }
        }
    }
    let eol = line_break_of(text.unwrap_or(""));
    let mut changed = lines.join(eol);
    changed.push_str(eol);
    let after = parse_config(Some(&changed)).map_err(|problem| format!("would not be valid after the change ({problem})"))?;
    let keys: Vec<String> = wanted.iter().map(|one| one.key.clone()).collect();
    // (A hook the user turned off stays off, and is trusted all the same.)
    if wanted.iter().any(|one| !matches!(trust_of(&after, one), Trust::Trusted | Trust::Off))
        || without(after, &keys) != without(before, &keys)
    {
        return Err("would have changed something else; Cursio left it alone".to_string());
    }
    Ok(Some(changed))
}

/// The config with what Codex was told about these hooks taken out, and
/// Cursio's `notify` line from before there were hooks, if it has one.
/// `None` when there was nothing to take out.
pub fn forget(text: Option<&str>, keys: &[String]) -> Result<Option<String>, String> {
    let before = parse_config(text)?;
    let mut lines: Vec<String> = text.unwrap_or("").lines().map(str::to_string).collect();
    let mut taken = false;
    for key in keys {
        // A table is its head and the lines to the next one, and the blank
        // line that set it apart from what was before it.
        while let Some(head) = lines.iter().position(|line| head_of(line).as_deref() == Some(key.as_str())) {
            let end = body_end(&lines, head);
            let from = if head > 0 && lines[head - 1].trim().is_empty() { head - 1 } else { head };
            lines.drain(from..end);
            taken = true;
        }
    }
    let notify = notify_is_ours(&before) == Some(true);
    if !taken && !notify {
        return Ok(None);
    }
    let eol = line_break_of(text.unwrap_or(""));
    let mut changed = lines.join(eol);
    if !changed.is_empty() {
        changed.push_str(eol);
    }
    // The line of Cursio's comes out with the care that has always taken it out.
    if notify && let Some(cut) = codex_remove(Some(&changed))? {
        changed = cut;
    }
    let after = parse_config(Some(&changed)).map_err(|problem| format!("would not be valid after the change ({problem})"))?;
    // Nothing is gone but what was meant to go.
    let mut expected = without(before, keys);
    if notify {
        expected.remove("notify");
    }
    if without(after, &[]) != expected {
        return Err("would have changed something else; Cursio left it alone".to_string());
    }
    Ok(Some(changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::codex::{CODEX_TIMEOUT, RUN_CODEX};

    const HOOKS: &str = "/home/me/.codex/hooks.json";

    fn added(text: Option<&str>) -> String {
        add(text).unwrap().unwrap().0
    }

    fn found(text: &str) -> Vec<Mine> {
        mine(Path::new(HOOKS), Some(text)).unwrap()
    }

    fn table(text: &str) -> toml::Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn events_are_named_the_way_codex_names_them() {
        assert_eq!(snake("SessionStart"), "session_start");
        assert_eq!(snake("UserPromptSubmit"), "user_prompt_submit");
        assert_eq!(snake("PermissionRequest"), "permission_request");
        assert_eq!(snake("Stop"), "stop");
        assert_eq!(snake("PostToolUse"), "post_tool_use");
    }

    #[test]
    fn json_is_written_the_one_way() {
        let value = json!({ "b": [1, { "z": null, "a": "x\"y" }], "a": true, "é": "ü" });
        assert_eq!(canonical(&value), r#"{"a":true,"b":[1,{"a":"x\"y","z":null}],"é":"ü"}"#);
    }

    /// The rule was found out from the hashes Codex keeps of eight hooks (it
    /// holds for all of them), and these are what Codex itself (0.160.0) says
    /// of six hooks of this kind, with ten seconds written for each:
    /// `hooks/list` of its app server, `currentHash`. They were recorded when
    /// the program had another name, so the command is as it was then: the
    /// hash is of the words, and other words have another hash.
    #[test]
    fn a_hook_is_known_by_what_it_runs_and_for_how_long() {
        const AS_RECORDED: &str = r#"[ -z "$WING_BIN" ] || "$WING_BIN" hook codex"#;
        let ten = json!({ "type": "command", "command": AS_RECORDED, "timeout": 10 });
        let entry = json!({ "hooks": [ten.clone()] });
        let known = |event: &str| hash_of(event, &entry, &ten);
        assert_eq!(known("Stop"), "sha256:5a5fa4b1c5a5ed6308b9ae840ffe3069c71fd2fc65f8e3bb67657b72708b7966");
        assert_eq!(known("SessionStart"), "sha256:37dc8be78b46dae923e3627947402dd2428bd4c3b952fd8eba1e67a9bd83d8f3");
        assert_eq!(known("UserPromptSubmit"), "sha256:d08ed07a6d85f6eb401d6cf4924fd42965c8b5c5436022620d2ba6ec9ed9cdbe");
        assert_eq!(known("PermissionRequest"), "sha256:e4955986268ff41b696f86debdcc82a81b851cbad69ba5cc8708bac5380a37a2");
        assert_eq!(known("PostToolUse"), "sha256:760a57a3d50acd7811429762def7990f7477e61c33d4493104e48ae1e6710680");
        // Ten seconds for `SessionEnd` are three: Codex says so and goes by that.
        assert_eq!(known("SessionEnd"), "sha256:353fdef9d9eb648513e52e468b97583859f3220d58909d79efa5cc598db71d0b");

        // No timeout is ten minutes; none at all and 0 are not the same.
        let bare = json!({ "type": "command", "command": "echo hi" });
        assert_eq!(
            hash_of("Stop", &json!({}), &bare),
            "sha256:f2aa169c7a1cf9b7cc9b61ce5ecec0315e0f7d13ac35935b1aa74440f9a839f8"
        );
        let mut slow = bare.clone();
        slow["timeout"] = json!(600);
        assert_eq!(hash_of("Stop", &json!({}), &slow), hash_of("Stop", &json!({}), &bare));
        slow["timeout"] = json!(0);
        let mut one = bare.clone();
        one["timeout"] = json!(1);
        assert_eq!(hash_of("Stop", &json!({}), &slow), hash_of("Stop", &json!({}), &one));

        // Whatever is not in the rule does not change it...
        let mut shown = ten.clone();
        shown["statusMessage"] = json!("Telling Cursio");
        assert_eq!(hash_of("Stop", &entry, &shown), known("Stop"));
        // ...and what is does: the words, the time, the way of running, the event, the matcher.
        let mut other = ten.clone();
        other["command"] = json!("something else");
        assert_ne!(hash_of("Stop", &entry, &other), known("Stop"));
        let mut longer = ten.clone();
        longer["timeout"] = json!(11);
        assert_ne!(hash_of("Stop", &entry, &longer), known("Stop"));
        let mut later = ten.clone();
        later["async"] = json!(true);
        assert_ne!(hash_of("Stop", &entry, &later), known("Stop"));
        assert_ne!(known("Stop"), known("SessionEnd"));
        assert_ne!(hash_of("PostToolUse", &json!({ "matcher": "Bash" }), &ten), known("PostToolUse"));
        // Non-ASCII text is written as it is.
        let words = json!({ "type": "command", "command": "echo ünï \"q\"", "timeout": 3 });
        assert_eq!(
            hash_of("PostToolUse", &json!({}), &words),
            "sha256:343fe2bcdd1eea0e1782c8fd19754036e3712848309bdc94017b2a5581e34efe"
        );
    }

    /// Codex built for Windows runs the `commandWindows` of a hook where it has one, and its hash is of that
    /// command and not of `command`; elsewhere `commandWindows` is read past (Codex source, commits 9ab7f4e and
    /// 75a4146, `append_matcher_groups`: `command_windows.unwrap_or(command)` under `cfg!(windows)`, then a hook
    /// whose `command_windows` is none is hashed). The two hashes below are of what that makes, written out the way
    /// Codex writes it (the keys in order, no spaces) and hashed by a program that is not Cursio's, with `echo unix` and
    /// `echo windows` for the commands and three seconds, the event `Stop`:
    /// `{"event_name":"stop","hooks":[{"async":false,"command":"echo windows","timeout":3,"type":"command"}]}`.
    #[test]
    fn a_windows_command_is_hashed_on_windows_and_read_past_elsewhere() {
        const UNIX: &str = "sha256:796dcb88f08fa17826da518f592ce6fe0e6ab5c777d0d87e2c8c292ab4baaffe";
        const WINDOWS: &str = "sha256:a70e9ac300bb140a6d549cae4660e34a7c0a5825ebd5f7807067fda91d68ccc8";
        let entry = json!({});
        let both = json!({ "type": "command", "command": "echo unix", "commandWindows": "echo windows", "timeout": 3 });
        assert_eq!(hash_for("Stop", &entry, &both, false), UNIX);
        assert_eq!(hash_for("Stop", &entry, &both, true), WINDOWS);

        // The name in snake case is read as well, as Codex does, and the key that says Windows is not part of what it hashes.
        let snake_case = json!({ "type": "command", "command": "echo unix", "command_windows": "echo windows", "timeout": 3 });
        assert_eq!(hash_for("Stop", &entry, &snake_case, false), UNIX);
        assert_eq!(hash_for("Stop", &entry, &snake_case, true), WINDOWS);

        // A hook with only a command, which is every hook of Cursio's, is the same hash on both.
        let unix = json!({ "type": "command", "command": "echo unix", "timeout": 3 });
        let windows = json!({ "type": "command", "command": "echo windows", "timeout": 3 });
        for on_windows in [false, true] {
            assert_eq!(hash_for("Stop", &entry, &unix, on_windows), UNIX);
            assert_eq!(hash_for("Stop", &entry, &windows, on_windows), WINDOWS);
        }
        assert_eq!(codex_hook().get("commandWindows"), None);
        assert_eq!(codex_hook().get("command_windows"), None);
        let ours = hash_for("Stop", &entry, &codex_hook(), true);
        assert_eq!(ours, hash_for("Stop", &entry, &codex_hook(), false));
        assert_eq!(ours, hash_of("Stop", &entry, &codex_hook()));

        // A `commandWindows` that is not text is no line (Codex would not read the file, so there is nothing to follow): the command is hashed.
        let odd = json!({ "type": "command", "command": "echo unix", "commandWindows": 7, "timeout": 3 });
        assert_eq!(hash_for("Stop", &entry, &odd, true), UNIX);
        // And what `hash_of` is asked is what this build of Cursio is, as Codex is built for the system it runs on.
        assert_eq!(hash_of("Stop", &entry, &both), if cfg!(windows) { WINDOWS } else { UNIX });
    }

    /// What `hooks/list` of Codex's app server says of a hook that has no timeout,
    /// a timeout of 0, 10 and 100000: the seconds it will have.
    #[test]
    fn the_time_a_hook_has_is_what_codex_gives_it() {
        let with = |timeout: Option<u64>| match timeout {
            Some(seconds) => json!({ "type": "command", "command": "x", "timeout": seconds }),
            None => json!({ "type": "command", "command": "x" }),
        };
        for event in ["PreToolUse", "PermissionRequest", "PostToolUse", "SessionStart", "UserPromptSubmit", "Stop"] {
            assert_eq!(seconds_of(event, &with(None)), 600, "{event}");
            assert_eq!(seconds_of(event, &with(Some(0))), 1, "{event}");
            assert_eq!(seconds_of(event, &with(Some(10))), 10, "{event}");
            assert_eq!(seconds_of(event, &with(Some(100_000))), 100_000, "{event}");
        }
        for event in ["SessionEnd", "Interrupt"] {
            assert_eq!(seconds_of(event, &with(None)), 1, "{event}");
            assert_eq!(seconds_of(event, &with(Some(0))), 1, "{event}");
            assert_eq!(seconds_of(event, &with(Some(2))), 2, "{event}");
            assert_eq!(seconds_of(event, &with(Some(10))), 3, "{event}");
            assert_eq!(seconds_of(event, &with(Some(100_000))), 3, "{event}");
        }
        // So that Codex has nothing to say about Cursio's own.
        const { assert!(CODEX_TIMEOUT <= 3) };
        assert_eq!(seconds_of("SessionEnd", &codex_hook()), CODEX_TIMEOUT);
    }

    #[test]
    fn cursio_hooks_are_found_by_where_they_stand() {
        let text = added(None);
        let all = found(&text);
        assert_eq!(all.len(), CODEX_EVENTS.len());
        assert_eq!(all[0].key, format!("{HOOKS}:session_start:0:0"));
        assert_eq!(all[1].key, format!("{HOOKS}:user_prompt_submit:0:0"));
        assert!(all.iter().all(|one| one.hash.starts_with("sha256:") && one.hash.len() == 7 + 64));

        // Beside the user's own, in an entry before and in one after.
        let before = json!({ "hooks": {
            "Stop": [
                { "hooks": [{ "type": "command", "command": "say done" }] },
            ],
            "SessionEnd": [
                { "hooks": [{ "type": "command", "command": "echo a" }, { "type": "command", "command": RUN_CODEX }] },
            ],
        }});
        let text = added(Some(&before.to_string()));
        let all = found(&text);
        let stop = all.iter().find(|one| one.event == "Stop").unwrap();
        assert_eq!(stop.key, format!("{HOOKS}:stop:1:0"), "after the user's entry");
        let end = all.iter().find(|one| one.event == "SessionEnd").unwrap();
        assert_eq!(end.key, format!("{HOOKS}:session_end:0:1"), "second in its entry");
        // A hook of Claude's is not Cursio's for Codex.
        let claude = json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": crate::hooks::RUN_CLAUDE }] }] } });
        assert!(found(&claude.to_string()).is_empty());
        assert!(mine(Path::new(HOOKS), None).unwrap().is_empty());
        assert!(mine(Path::new(HOOKS), Some("{ no")).unwrap_err().contains("not valid JSON"));
    }

    #[test]
    fn hooks_are_added_once_and_taken_out_again() {
        let text = added(None);
        assert_eq!(add(Some(&text)).unwrap(), None);
        let value: Value = serde_json::from_str(&text).unwrap();
        for event in CODEX_EVENTS {
            assert_eq!(value["hooks"][event][0]["hooks"][0], codex_hook(), "{event}");
        }
        let (left, events) = remove(Some(&text)).unwrap().unwrap();
        assert_eq!(events.len(), CODEX_EVENTS.len());
        assert_eq!(serde_json::from_str::<Value>(&left).unwrap(), json!({}));
        assert_eq!(remove(Some(&left)).unwrap(), None);
    }

    #[test]
    fn a_config_is_told_to_trust_the_hooks_and_nothing_else_changes() {
        let hooks = found(&added(None));
        let before = "# my settings\nmodel = \"o3\"\n\n[hooks.state]\n\n[hooks.state.\"/else/hooks.json:stop:0:0\"]\ntrusted_hash = \"sha256:abc\"\n\n[tui]\ntheme = \"dark\"\n";
        let after = trust(Some(before), &hooks).unwrap().unwrap();
        let config = table(&after);
        for one in &hooks {
            assert_eq!(trust_of(&config, one), Trust::Trusted, "{}", one.key);
        }
        // What was there is there, and in its place.
        assert!(after.starts_with(before), "added at the end:\n{after}");
        assert_eq!(config["model"].as_str(), Some("o3"));
        assert_eq!(config["tui"]["theme"].as_str(), Some("dark"));
        assert_eq!(config["hooks"]["state"]["/else/hooks.json:stop:0:0"]["trusted_hash"].as_str(), Some("sha256:abc"));
        // The way Codex writes its own.
        assert!(after.contains(&format!("[hooks.state.\"{HOOKS}:stop:0:0\"]\ntrusted_hash = \"")), "{after}");
        // Not twice.
        assert_eq!(trust(Some(&after), &hooks).unwrap(), None);
        // A config that is not there, and one that is empty.
        for none in [None, Some(""), Some("\n")] {
            let fresh = trust(none, &hooks).unwrap().unwrap();
            assert!(fresh.trim_start().starts_with("[hooks.state."), "{fresh}");
            assert_eq!(trust_of(&table(&fresh), &hooks[0]), Trust::Trusted);
        }
        // Without a newline at the end.
        let bare = trust(Some("model = \"o3\""), &hooks).unwrap().unwrap();
        assert!(bare.starts_with("model = \"o3\"\n\n[hooks.state."), "{bare}");
    }

    #[test]
    fn what_is_wrong_in_the_config_is_put_right_in_place() {
        let hooks = found(&added(None));
        let stop = hooks.iter().find(|one| one.event == "Stop").unwrap();
        // A hash of something the hook was before is replaced, not added to.
        let stale = format!("[hooks.state.\"{}\"]\ntrusted_hash = \"sha256:old\"\n\n[tui]\ntheme = \"dark\"\n", stop.key);
        assert_eq!(trust_of(&table(&stale), stop), Trust::Changed);
        let fixed = trust(Some(&stale), &hooks).unwrap().unwrap();
        assert_eq!(fixed.matches(&format!("[hooks.state.\"{}\"]", stop.key)).count(), 1, "{fixed}");
        assert_eq!(trust_of(&table(&fixed), stop), Trust::Trusted);
        assert_eq!(table(&fixed)["tui"]["theme"].as_str(), Some("dark"));
        // A table with no hash gets one, where it is.
        let bare = format!("[hooks.state.\"{}\"]\nenabled = true\n", stop.key);
        assert_eq!(trust_of(&table(&bare), stop), Trust::Not);
        let given = trust(Some(&bare), &hooks).unwrap().unwrap();
        assert_eq!(table(&given)["hooks"]["state"][&stop.key]["enabled"].as_bool(), Some(true));
        assert_eq!(trust_of(&table(&given), stop), Trust::Trusted);
        // One the user turned off is theirs: trusted, and still off.
        let off = format!("[hooks.state.\"{}\"]\nenabled = false\n", stop.key);
        let given = trust(Some(&off), &hooks).unwrap().unwrap();
        assert_eq!(trust_of(&table(&given), stop), Trust::Off);
        assert_eq!(table(&given)["hooks"]["state"][&stop.key]["enabled"].as_bool(), Some(false));
        // Nor is that something to change again.
        assert_eq!(trust(Some(&given), std::slice::from_ref(stop)).unwrap(), None);
    }

    #[test]
    fn a_config_that_cannot_take_it_is_left_alone() {
        let hooks = found(&added(None));
        assert!(trust(Some("model = "), &hooks).unwrap_err().contains("not valid TOML"));
        // `hooks` written as one value cannot have a table put under it.
        let inline = "hooks = { state = { x = { trusted_hash = \"y\" } } }\n";
        let error = trust(Some(inline), &hooks).unwrap_err();
        assert!(error.contains("not be valid after the change"), "{error}");
        // A path with a line break in it is not written.
        let odd = Mine { event: "Stop".into(), key: "/a\nb/hooks.json:stop:0:0".into(), hash: "sha256:x".into() };
        assert!(trust(None, &[odd]).unwrap_err().contains("control character"));
    }

    #[test]
    fn paths_with_quotes_and_backslashes_are_written_so_they_read_back() {
        let one = Mine {
            event: "Stop".into(),
            key: r#"/my "dir"\x/hooks.json:stop:0:0"#.into(),
            hash: hash_of("Stop", &json!({}), &codex_hook()),
        };
        let after = trust(None, std::slice::from_ref(&one)).unwrap().unwrap();
        assert_eq!(trust_of(&table(&after), &one), Trust::Trusted, "{after}");
        assert_eq!(head_of(after.lines().next().unwrap()).as_deref(), Some(one.key.as_str()));
    }

    #[test]
    fn what_codex_was_told_is_forgotten_and_the_rest_is_kept() {
        let hooks = found(&added(None));
        let keys: Vec<String> = hooks.iter().map(|one| one.key.clone()).collect();
        let original = "# my settings\nmodel = \"o3\"\n\n[hooks.state]\n\n[hooks.state.\"/else/hooks.json:stop:0:0\"]\ntrusted_hash = \"sha256:abc\"\n\n[tui]\ntheme = \"dark\"\n";
        let told = trust(Some(original), &hooks).unwrap().unwrap();
        let back = forget(Some(&told), &keys).unwrap().unwrap();
        assert_eq!(back, original, "as it was, to the letter");
        assert_eq!(forget(Some(&back), &keys).unwrap(), None);
        // From a config that was only that.
        let only = trust(None, &hooks).unwrap().unwrap();
        let empty = forget(Some(&only), &keys).unwrap().unwrap();
        assert!(table(&empty).is_empty(), "{empty:?}");
        // Another's table in the middle, and Cursio's among them.
        let mixed = format!(
            "[hooks.state.\"/else/hooks.json:stop:0:0\"]\ntrusted_hash = \"sha256:abc\"\n\n[hooks.state.\"{}\"]\ntrusted_hash = \"{}\"\nenabled = true\n\n[hooks.state.\"/else/hooks.json:stop:1:0\"]\ntrusted_hash = \"sha256:def\"\n",
            keys[0], hooks[0].hash
        );
        let left = forget(Some(&mixed), &keys).unwrap().unwrap();
        let config = table(&left);
        assert_eq!(config["hooks"]["state"].as_table().unwrap().len(), 2, "{left}");
        assert_eq!(config["hooks"]["state"]["/else/hooks.json:stop:1:0"]["trusted_hash"].as_str(), Some("sha256:def"));
        assert!(!left.contains(&keys[0]));
        // Nothing of Cursio's to forget.
        assert_eq!(forget(Some("model = \"o3\"\n"), &keys).unwrap(), None);
        assert_eq!(forget(None, &keys).unwrap(), None);
        assert!(forget(Some("model = "), &keys).is_err());
    }

    #[test]
    fn the_notify_line_from_before_there_were_hooks_goes_with_them() {
        let hooks = found(&added(None));
        let keys: Vec<String> = hooks.iter().map(|one| one.key.clone()).collect();
        let old = r#"notify = ["sh", "-c", "[ -z \"$CURSIO_BIN\" ] || \"$CURSIO_BIN\" hook codex \"$1\"", "cursio"]"#;
        let config = format!("model = \"o3\"\n{old}\n\n[tui]\ntheme = \"dark\"\n");
        // It alone is something to take out.
        let cut = forget(Some(&config), &[]).unwrap().unwrap();
        assert!(!cut.contains("notify"), "{cut}");
        assert_eq!(table(&cut)["tui"]["theme"].as_str(), Some("dark"));
        // With the trust, in one go.
        let told = trust(Some(&config), &hooks).unwrap().unwrap();
        let cut = forget(Some(&told), &keys).unwrap().unwrap();
        assert!(!cut.contains("notify") && !cut.contains("hooks.state"), "{cut}");
        assert_eq!(table(&cut)["model"].as_str(), Some("o3"));
        // Somebody else's `notify` stays.
        let theirs = "notify = [\"python3\", \"/home/me/notify.py\"]\n";
        assert_eq!(forget(Some(theirs), &keys).unwrap(), None);
        let told = trust(Some(theirs), &hooks).unwrap().unwrap();
        let cut = forget(Some(&told), &keys).unwrap().unwrap();
        assert_eq!(cut, theirs);
    }

    #[test]
    fn how_the_hooks_stand_is_counted() {
        let hooks = Path::new(HOOKS);
        let config_path = Path::new("/home/me/.codex/config.toml");
        let none = standing(hooks, None, config_path, None).unwrap();
        assert_eq!(none, Standing { present: 0, trusted: 0, hooks: 0, notify: false });

        let text = added(None);
        let all = CODEX_EVENTS.len();
        let untrusted = standing(hooks, Some(&text), config_path, None).unwrap();
        assert_eq!(untrusted, Standing { present: all, trusted: 0, hooks: all, notify: false });

        let config = trust(None, &found(&text)).unwrap().unwrap();
        let trusted = standing(hooks, Some(&text), config_path, Some(&config)).unwrap();
        assert_eq!(trusted, Standing { present: all, trusted: all, hooks: all, notify: false });

        // One that was changed is not trusted any more.
        let changed = text.replacen("hook codex", "hook codex --x", 1);
        let after = standing(hooks, Some(&changed), config_path, Some(&config)).unwrap();
        assert_eq!(after.trusted, all - 1);
        // One that moved to another place is not either.
        let moved = json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }] } });
        let moved = added(Some(&moved.to_string()));
        let after = standing(hooks, Some(&moved), config_path, Some(&config)).unwrap();
        assert_eq!(after.trusted, all - 1, "its key was entry 0 and is entry 1 now");

        // What cannot be read says where.
        let error = standing(hooks, Some("{ no"), config_path, None).unwrap_err();
        assert!(error.starts_with(HOOKS) && error.contains("not valid JSON"), "{error}");
        let error = standing(hooks, Some(&text), config_path, Some("x = ")).unwrap_err();
        assert!(error.starts_with("/home/me/.codex/config.toml") && error.contains("not valid TOML"), "{error}");
        // The line from before there were hooks is noticed.
        let old = "notify = [\"sh\", \"-c\", \"[ -z \\\"$CURSIO_BIN\\\" ] || \\\"$CURSIO_BIN\\\" hook codex \\\"$1\\\"\", \"cursio\"]\n";
        assert!(standing(hooks, None, config_path, Some(old)).unwrap().notify);
    }
}

// What `forget` leaves of the comments that stand around the tables it takes out.
#[cfg(test)]
mod comment_tests;
