//! Putting Cursio's hooks into the settings of Claude Code, Codex, Gemini CLI,
//! Cursor Agent and Grok, and taking them out again (and its extensions into pi,
//! OpenCode and dsh: see `plugins`).
//!
//! Those are files that people have written by hand and keep, so this is
//! careful: nothing is changed that is not Cursio's, an entry that is already
//! there is not added again, what cannot be read is left alone and said so,
//! the file as it was is kept beside it, and a file that is a link to
//! somewhere (a dotfiles repository) is written where it points.

use crate::codex_hooks;
use crate::hooks::{
    CLAUDE_EVENTS, CODEX_EVENTS, CURSOR_EVENTS, GEMINI_EVENTS, GROK_EVENTS, cursor_hook, gemini_hook, grok_hook,
};
use crate::limits;
use crate::plugins;
use crate::procinfo;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Where Claude Code keeps its things.
pub fn claude_folder() -> PathBuf {
    agent_folder("CLAUDE_CONFIG_DIR", ".claude")
}

/// Where Claude Code keeps its settings.
pub fn claude_path() -> PathBuf {
    claude_folder().join("settings.json")
}

/// Where Codex keeps its things, hooks included, by the name Codex knows it
/// by. Given in `CODEX_HOME`, Codex has followed the links in it (on a Mac
/// `/tmp` is `/private/tmp`) and made it absolute before it names a file in
/// it, and it names a hook by where its file is; the default `~/.codex` it
/// takes as it is, a link or not.
pub fn codex_folder() -> PathBuf {
    let given = std::env::var_os("CODEX_HOME").is_some_and(|path| !path.is_empty());
    named_folder(agent_folder("CODEX_HOME", ".codex"), given)
}

fn named_folder(folder: PathBuf, given: bool) -> PathBuf {
    if given { std::fs::canonicalize(&folder).unwrap_or(folder) } else { folder }
}

/// Where Codex keeps its settings.
pub fn codex_path() -> PathBuf {
    codex_folder().join("config.toml")
}

/// Where Gemini CLI keeps its things: `.gemini` in the folder it is told to
/// treat as home (`GEMINI_CLI_HOME`), or in the home of the user.
pub fn gemini_folder() -> PathBuf {
    match std::env::var_os("GEMINI_CLI_HOME").filter(|path| !path.is_empty()) {
        Some(root) => PathBuf::from(root).join(".gemini"),
        None => procinfo::home().unwrap_or_default().join(".gemini"),
    }
}

/// Where Gemini CLI keeps its settings.
pub fn gemini_path() -> PathBuf {
    gemini_folder().join("settings.json")
}

/// Where Cursor keeps its things, the hooks it runs for the user among them.
pub fn cursor_folder() -> PathBuf {
    procinfo::home().unwrap_or_default().join(".cursor")
}

/// Where Cursor keeps the hooks of the user.
pub fn cursor_path() -> PathBuf {
    cursor_folder().join("hooks.json")
}

/// Where Grok keeps its things.
pub fn grok_folder() -> PathBuf {
    agent_folder("GROK_HOME", ".grok")
}

/// Cursio's own file among the hooks of Grok, which reads every file of its
/// `hooks` folder: what is there of other people's is never touched.
pub fn grok_path() -> PathBuf {
    grok_folder().join("hooks").join("cursio.json")
}

fn agent_folder(variable: &str, default: &str) -> PathBuf {
    std::env::var_os(variable)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| procinfo::home().unwrap_or_default().join(default))
}

/// Whether a hook command is Cursio's.
fn ours(command: &str, agent: &str) -> bool {
    command.contains("CURSIO_BIN") && command.contains(&format!("hook {agent}"))
}

// ---- hooks in a JSON file ----------------------------------------------------------
//
// Claude Code's settings and Codex's `hooks.json` have them the same way:
// `"hooks": { "<event>": [ { "hooks": [ { "type": "command", "command": ... } ] } ] }`.

/// A JSON file's object, or what is wrong with it; none at all is an empty one.
pub(crate) fn parse_json(text: Option<&str>) -> Result<Map<String, Value>, String> {
    let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
        return Ok(Map::new());
    };
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err("is not a JSON object".to_string()),
        Err(error) => Err(format!("is not valid JSON ({error})")),
    }
}

fn pretty(settings: Map<String, Value>) -> String {
    let mut text = serde_json::to_string_pretty(&Value::Object(settings)).unwrap_or_default();
    text.push('\n');
    text
}

/// Whether a hook is Cursio's, for that agent.
pub(crate) fn is_ours(hook: &Value, agent: &str) -> bool {
    hook.get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| ours(command, agent))
}

/// Whether one entry of an event's list has a hook of Cursio's in it.
fn has_ours(entry: &Value, agent: &str) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hooks| hooks.iter().any(|hook| is_ours(hook, agent)))
}

/// Puts `hook` where an entry has a hook of Cursio's that is not it. Whether anything was changed.
fn refresh(entry: &mut Value, agent: &str, hook: &Value) -> bool {
    let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) else {
        return false;
    };
    let mut changed = false;
    for old in list.iter_mut().filter(|old| is_ours(old, agent) && *old != hook) {
        *old = hook.clone();
        changed = true;
    }
    changed
}

/// The settings with Cursio's hook in them for each of the events, and which
/// events it was added to (or brought up to date in). `None` when it was in
/// all of them already, as it is now.
pub(crate) fn hooks_add(
    text: Option<&str>,
    agent: &str,
    events: &[&'static str],
    hook: &Value,
) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add_matching(text, agent, events, hook, None)
}

/// The same, with the entries that are added saying what they match (Gemini CLI
/// is told it is everything).
pub(crate) fn hooks_add_matching(
    text: Option<&str>,
    agent: &str,
    events: &[&'static str],
    hook: &Value,
    matcher: Option<&str>,
) -> Result<Option<(String, Vec<&'static str>)>, String> {
    let mut settings = parse_json(text)?;
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("has a \"hooks\" that is not an object")?;
    let mut added = Vec::new();
    for &event in events {
        let entries = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        if let Some(entry) = entries.iter_mut().find(|entry| has_ours(entry, agent)) {
            // Cursio's hook is there. One that an earlier build wrote may say less than this one's does (it did not
            // reach an agent that runs outside a pane): it is brought up to date, and counts as added to.
            if refresh(entry, agent, hook) {
                added.push(event);
            }
            continue;
        }
        entries.push(match matcher {
            Some(matcher) => json!({ "matcher": matcher, "hooks": [hook] }),
            None => json!({ "hooks": [hook] }),
        });
        added.push(event);
    }
    Ok((!added.is_empty()).then(|| (pretty(settings), added)))
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub(crate) fn hooks_remove(text: Option<&str>, agent: &str) -> Result<Option<(String, Vec<String>)>, String> {
    let mut settings = parse_json(text)?;
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut removed = Vec::new();
    for (event, entries) in hooks.iter_mut() {
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        if !entries.iter().any(|entry| has_ours(entry, agent)) {
            continue;
        }
        let mut kept = Vec::new();
        for mut entry in std::mem::take(entries) {
            if has_ours(&entry, agent)
                && let Some(list) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
                    list.retain(|hook| !is_ours(hook, agent));
                    // An entry that was nothing but Cursio's goes with it; one
                    // that has other hooks beside it keeps them.
                    if list.is_empty() {
                        continue;
                    }
                }
            kept.push(entry);
        }
        *entries = kept;
        removed.push(event.clone());
    }
    // A list that Cursio emptied is taken away, and so is `hooks` if that left
    // it with nothing.
    for event in &removed {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !removed.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok((!removed.is_empty()).then(|| (pretty(settings), removed)))
}

/// Which of the events the settings have a hook of Cursio's for.
pub(crate) fn hooks_has(text: Option<&str>, agent: &str, events: &[&'static str]) -> Result<Vec<&'static str>, String> {
    let settings = parse_json(text)?;
    Ok(events
        .iter()
        .copied()
        .filter(|event| {
            settings
                .get("hooks")
                .and_then(|hooks| hooks.get(*event))
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|entry| has_ours(entry, agent)))
        })
        .collect())
}

// ---- Claude Code ---------------------------------------------------------------------

fn claude_hook() -> Value {
    json!({ "type": "command", "command": crate::hooks::run_for("claude") })
}

/// The settings with Cursio's hooks in them, and which events were added to.
/// `None` when they were all there already.
pub fn claude_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add(text, "claude", &CLAUDE_EVENTS, &claude_hook())
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub fn claude_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "claude")
}

/// Which of Cursio's hooks the settings have.
pub fn claude_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "claude", &CLAUDE_EVENTS)
}

// ---- Gemini CLI ----------------------------------------------------------------------

/// The settings with Cursio's hooks in them, and which events were added to.
/// Gemini CLI has them the way Claude Code does, for everything.
pub fn gemini_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add_matching(text, "gemini", &GEMINI_EVENTS, &gemini_hook(), Some("*"))
}

pub fn gemini_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "gemini")
}

pub fn gemini_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "gemini", &GEMINI_EVENTS)
}

// ---- Cursor Agent --------------------------------------------------------------------
//
// Cursor's `hooks.json` has the hooks of an event in a list as they are, and
// says which version of the file it is: `{ "version": 1, "hooks": { "<event>":
// [ { "command": ... } ] } }`.

/// The settings with Cursio's hooks in them, and which events were added to.
pub fn cursor_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    let mut settings = parse_json(text)?;
    settings.entry("version").or_insert_with(|| json!(1));
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("has a \"hooks\" that is not an object")?;
    let mut added = Vec::new();
    for &event in &CURSOR_EVENTS {
        let entries = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("has hooks for {event} that are not a list"))?;
        if entries.iter().any(|hook| is_ours(hook, "cursor")) {
            continue;
        }
        entries.push(cursor_hook());
        added.push(event);
    }
    Ok((!added.is_empty()).then(|| (pretty(settings), added)))
}

/// The settings without Cursio's hooks, and which events had them. `None` when
/// there were none.
pub fn cursor_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    let mut settings = parse_json(text)?;
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut removed = Vec::new();
    for (event, entries) in hooks.iter_mut() {
        let Some(entries) = entries.as_array_mut() else {
            continue;
        };
        let before = entries.len();
        entries.retain(|hook| !is_ours(hook, "cursor"));
        if entries.len() != before {
            removed.push(event.clone());
        }
    }
    for event in &removed {
        if hooks.get(event).and_then(Value::as_array).is_some_and(Vec::is_empty) {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() && !removed.is_empty() {
        settings.shift_remove("hooks");
    }
    Ok((!removed.is_empty()).then(|| (pretty(settings), removed)))
}

/// Which of the events the settings have a hook of Cursio's for.
pub fn cursor_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    let settings = parse_json(text)?;
    Ok(CURSOR_EVENTS
        .iter()
        .copied()
        .filter(|event| {
            settings
                .get("hooks")
                .and_then(|hooks| hooks.get(*event))
                .and_then(Value::as_array)
                .is_some_and(|entries| entries.iter().any(|hook| is_ours(hook, "cursor")))
        })
        .collect())
}

// ---- Grok ------------------------------------------------------------------------------
//
// Grok has the hooks the way Claude Code does, in as many files of its `hooks`
// folder as there are: Cursio's is one of its own.

pub fn grok_add(text: Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String> {
    hooks_add(text, "grok", &GROK_EVENTS, &grok_hook())
}

pub fn grok_remove(text: Option<&str>) -> Result<Option<(String, Vec<String>)>, String> {
    hooks_remove(text, "grok")
}

pub fn grok_has(text: Option<&str>) -> Result<Vec<&'static str>, String> {
    hooks_has(text, "grok", &GROK_EVENTS)
}

// ---- Codex -----------------------------------------------------------------------------

fn parse_codex(text: &str) -> Result<toml::Table, String> {
    toml::from_str::<toml::Table>(text).map_err(|error| format!("is not valid TOML ({})", error.message()))
}

/// Whether the `notify` of a Codex config is Cursio's: an earlier Cursio put one
/// there, before Codex had hooks. Cursio takes that out again, and adds no more.
pub(crate) fn notify_is_ours(table: &toml::Table) -> Option<bool> {
    let notify = table.get("notify")?;
    let words: Vec<&str> = notify
        .as_array()
        .map(|words| words.iter().filter_map(toml::Value::as_str).collect())
        .unwrap_or_default();
    Some(words.iter().any(|word| ours(word, "codex")))
}

/// The settings without Cursio's `notify` line. `None` when there was none.
pub fn codex_remove(text: Option<&str>) -> Result<Option<String>, String> {
    let text = text.unwrap_or("");
    let before = parse_codex(text)?;
    if notify_is_ours(&before) != Some(true) {
        return Ok(None);
    }
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            !(line.starts_with("notify") && ours(line, "codex"))
        })
        .collect();
    let mut changed = kept.join("\n");
    if !changed.is_empty() {
        changed.push('\n');
    }
    let after = parse_codex(&changed).map_err(|error| format!("would not be valid after the change ({error})"))?;
    let mut expected = before;
    expected.remove("notify");
    if after != expected {
        // A `notify` that is written over several lines: not Cursio's to cut.
        return Err("has a `notify` of Cursio's that is written in a way Cursio does not cut out; remove it by hand".into());
    }
    Ok(Some(changed))
}

// ---- the files -----------------------------------------------------------------------

/// Where the copy of a file as it was is kept.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".cursio-backup");
    path.with_file_name(name)
}

/// What happened to a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    /// There was nothing to change.
    Nothing,
    /// The file was written; this is where the old one was kept, if there was one.
    Changed { backup: Option<PathBuf> },
}

/// Changes a file with `edit`, which is given what is in it (nothing, if
/// there is no file) and says what should be, or that nothing should. The old
/// file is kept beside it; the new one is written whole or not at all, and
/// where a link points rather than over the link.
pub fn rewrite(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Wrote, String> {
    rewrite_with(path, edit, false)
}

/// The same, but a copy that is already beside the file stays: it is the file
/// as it was before Cursio first changed it, and a window that changes a
/// setting at every click would otherwise keep nothing but the last one.
pub fn rewrite_keeping_first(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Wrote, String> {
    rewrite_with(path, edit, true)
}

/// A new, empty file for what `target` is to say next, made with the mode that `target` has from its first moment. One made with
/// the default mode and given the old one after the writing is readable by others for as long as the writing takes, and that
/// is a config with a token in it. What a crash left at `staging` is taken away, not written into.
pub(crate) fn staging_file(staging: &Path, target: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    let mode = std::fs::metadata(target).ok().map(|metadata| metadata.permissions().mode() & 0o7777);
    let _ = std::fs::remove_file(staging);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    if let Some(mode) = mode {
        options.mode(mode);
    }
    let file = options.open(staging)?;
    // The mask of the process takes bits off the mode that a file is made with; the old file's own are what this one has.
    if let Some(mode) = mode {
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    }
    Ok(file)
}

fn rewrite_with(
    path: &Path,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    keep_first: bool,
) -> Result<Wrote, String> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let before = match std::fs::read_to_string(&target) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    let Some(after) = edit(before.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))? else {
        return Ok(Wrote::Nothing);
    };
    let io = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let backup = match &before {
        Some(_) => {
            let backup = backup_path(&target);
            if !(keep_first && backup.exists()) {
                std::fs::copy(&target, &backup).map_err(io)?;
            }
            Some(backup)
        }
        None => None,
    };
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".cursio-new");
    let staging = target.with_file_name(name);
    // The new file is on the disk before it takes the old one's place: a rename that came first and a power cut after it leave an
    // empty file where the settings were.
    let written = staging_file(&staging, &target).and_then(|mut file| {
        use std::io::Write as _;
        file.write_all(after.as_bytes())?;
        file.sync_all()
    });
    if let Err(error) = written.and_then(|()| std::fs::rename(&staging, &target)) {
        let _ = std::fs::remove_file(&staging);
        return Err(io(error));
    }
    Ok(Wrote::Changed { backup })
}

// ---- the commands ------------------------------------------------------------------------

pub(crate) fn shown(path: &Path) -> String {
    match procinfo::home() {
        Some(home) => match path.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        },
        None => path.display().to_string(),
    }
}

/// What was done to a file, in words.
fn said(path: &Path, wrote: &Wrote, did: &str, nothing: &str) -> String {
    match wrote {
        Wrote::Nothing => format!("{} {nothing}", shown(path)),
        Wrote::Changed { backup: Some(backup) } => {
            format!("{did} {} (as it was, it is kept in {})", shown(path), shown(backup))
        }
        Wrote::Changed { backup: None } => format!("{did} {} (a new file)", shown(path)),
    }
}

/// What was done to an agent's settings, line by line, and what went wrong if
/// something did.
type Told = (Vec<String>, Option<String>);

/// `cursio hooks install|uninstall|status [claude|codex|gemini|cursor|grok|pi|opencode|dsh]`.
/// Without an agent named, the ones that are installed on this computer.
pub fn command(verb: &str, args: &[String]) -> i32 {
    let which = args.iter().find(|arg| !arg.starts_with('-')).map(String::as_str);
    // Cursor is also called by the name of its program.
    let which = which.map(|word| if word == "cursor-agent" { "cursor" } else { word });
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    // The limits of Claude Code are a setting of their own, not one of the hooks: `--usage` is never implied.
    if flag("--usage") {
        return usage_flag(verb, args, which);
    }
    let (dry, trust) = (flag("--dry-run"), !flag("--no-trust"));
    let known = |arg: &str| arg == "--dry-run" || (arg == "--no-trust" && verb == "install");
    // omp is not in the usage: it has nothing to be given, which is said if it is named.
    let understood = which.is_none_or(|word| {
        matches!(word, "claude" | "codex" | "gemini" | "cursor" | "grok" | "omp" | "dsh") || plugins::Which::from_word(word).is_some()
    });
    if !understood || args.iter().any(|arg| arg.starts_with('-') && !known(arg)) {
        let flags = match verb {
            "status" => "",
            "install" => " [--dry-run] [--no-trust]",
            _ => " [--dry-run]",
        };
        eprintln!("usage: cursio hooks {verb} [claude|codex|gemini|cursor|grok|pi|opencode|dsh]{flags}");
        return 2;
    }
    let mut failed = false;
    for agent in ["claude", "codex", "gemini", "cursor", "grok"] {
        if which.is_some_and(|wanted| wanted != agent) {
            continue;
        }
        let (name, folder) = match agent {
            "claude" => ("Claude Code", claude_folder()),
            "codex" => ("Codex", codex_folder()),
            "gemini" => ("Gemini CLI", gemini_folder()),
            "cursor" => ("Cursor Agent", cursor_folder()),
            _ => ("Grok", grok_folder()),
        };
        // An agent that was not asked for by name, and is not here, is not
        // given a file to be created. (Cursor's folder is the editor's too:
        // there it is the program that says whether the agent is here.)
        let here = if agent == "cursor" {
            folder.exists() && crate::agents::installed(&["cursor-agent"], &crate::agents::search_dirs()).contains("cursor-agent")
        } else {
            folder.exists()
        };
        if which.is_none() && !here {
            println!("{name}: not found ({} does not exist)", shown(&folder));
            continue;
        }
        let (lines, problem) = match agent {
            "claude" => claude_command(verb, dry),
            "codex" => codex_command(verb, dry, trust),
            "gemini" => gemini_command(verb, dry),
            "cursor" => cursor_command(verb, dry),
            _ => grok_command(verb, dry),
        };
        failed |= tell(name, lines, problem);
    }
    for kind in plugins::Which::ALL {
        if which.is_some_and(|wanted| wanted != kind.word()) {
            continue;
        }
        let folder = kind.folder();
        if which.is_none() && !folder.exists() {
            println!("{}: not found ({} does not exist)", kind.title(), shown(&folder));
            continue;
        }
        let (lines, problem) = plugins::command(verb, kind, dry);
        failed |= tell(kind.title(), lines, problem);
    }
    if which.is_none_or(|wanted| wanted == "dsh") {
        let folder = plugins::dsh::folder();
        if which.is_none() && !folder.exists() {
            println!("dsh: not found ({} does not exist)", shown(&folder));
        } else {
            let (lines, problem) = dsh_command_in(&folder, verb, dry);
            failed |= tell("dsh", lines, problem);
        }
    }
    if which == Some("omp") {
        println!("omp: nothing to {verb}: omp tells Cursio how it is by itself, in a pane of Cursio");
    }
    i32::from(failed)
}

/// What `cursio hooks install` (or `uninstall`) comes to for one agent, for the
/// window to do on a click: what was said of it, line by line, and what went
/// wrong if something did. An agent that is named is given its file even if it
/// has not been used here yet.
pub fn change_for(verb: &str, agent: &str) -> (Vec<String>, Option<String>) {
    change_with(verb, agent, false)
}

/// What `change_for` would come to, said and not done (`cursio hooks install NAME --dry-run`): the text that a window shows
/// before it asks to go on.
pub fn would_change_for(verb: &str, agent: &str) -> (Vec<String>, Option<String>) {
    change_with(verb, agent, true)
}

fn change_with(verb: &str, agent: &str, dry: bool) -> (Vec<String>, Option<String>) {
    match agent {
        "claude" => claude_command(verb, dry),
        "codex" => codex_command(verb, dry, true),
        "gemini" => gemini_command(verb, dry),
        "cursor" | "cursor-agent" => cursor_command(verb, dry),
        "grok" => grok_command(verb, dry),
        "dsh" => dsh_command_in(&plugins::dsh::folder(), verb, dry),
        other => match plugins::Which::from_word(other) {
            Some(which) => plugins::command(verb, which, dry),
            None => (Vec::new(), Some(format!("{other} has nothing to {verb}"))),
        },
    }
}

/// What was done to an agent, as it is said; whether something went wrong.
fn tell(name: &str, lines: Vec<String>, problem: Option<String>) -> bool {
    for line in lines {
        println!("{name}: {line}");
    }
    if let Some(problem) = problem {
        eprintln!("cursio: {name}: {problem}");
        return true;
    }
    false
}

/// What was done to a file, as the settings of an agent have it done.
enum Done {
    Told(String),
    Wrote(Wrote),
    /// What would be done, as the lines of the file before and after; none
    /// when it would be left as it is.
    Would(Option<(usize, usize)>),
}

impl Done {
    /// Whether nothing was, or would have been, changed.
    fn nothing(&self) -> bool {
        matches!(self, Done::Wrote(Wrote::Nothing) | Done::Would(None))
    }

    /// In words, for the file it was done to.
    fn says(&self, path: &Path, did: &str, nothing: &str) -> String {
        match self {
            Done::Told(text) => text.clone(),
            Done::Wrote(wrote) => said(path, wrote, did, nothing),
            Done::Would(Some((before, after))) => format!(
                "would change {}: {before} lines become {after} (nothing was written)",
                shown(path)
            ),
            Done::Would(None) => format!("would change {}: nothing, it is as wanted", shown(path)),
        }
    }
}

fn change(
    path: &Path,
    dry: bool,
    edit: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Result<Done, String> {
    if dry {
        let before = match std::fs::read_to_string(path.canonicalize().unwrap_or_else(|_| path.to_path_buf())) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        return Ok(Done::Would(
            edit(before.as_deref())
                .map_err(|problem| format!("{} {problem}", path.display()))?
                .map(|after| (before.as_deref().map_or(0, |text| text.lines().count()), after.lines().count())),
        ));
    }
    rewrite(path, edit).map(Done::Wrote)
}

fn read_for_status(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// What the verb comes to for an agent whose hooks are in one JSON file: what
/// is said of the file, or what went wrong.
fn json_command(
    path: &Path,
    verb: &str,
    dry: bool,
    status: impl FnOnce(&Path) -> Result<Done, String>,
    add: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
    remove: impl FnOnce(Option<&str>) -> Result<Option<String>, String>,
) -> Told {
    let done = match verb {
        "status" => status(path),
        "install" => change(path, dry, add),
        _ => change(path, dry, remove),
    };
    let (did, nothing) = words_of(verb);
    match done {
        Ok(done) => (vec![done.says(path, did, nothing)], None),
        Err(problem) => (Vec::new(), Some(problem)),
    }
}

/// What the verb comes to for Claude Code: its settings are one file.
fn claude_command(verb: &str, dry: bool) -> Told {
    claude_command_at(&claude_path(), verb, dry)
}

fn claude_command_at(path: &Path, verb: &str, dry: bool) -> Told {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "claude", &CLAUDE_EVENTS.len(), claude_has),
        |text| claude_add(text).map(|done| done.map(|(text, _)| text)),
        |text| claude_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

/// The same for Gemini CLI: its settings are one file.
fn gemini_command(verb: &str, dry: bool) -> Told {
    gemini_command_at(&gemini_path(), verb, dry)
}

fn gemini_command_at(path: &Path, verb: &str, dry: bool) -> Told {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "gemini", &GEMINI_EVENTS.len(), gemini_has),
        |text| gemini_add(text).map(|done| done.map(|(text, _)| text)),
        |text| gemini_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

/// The same for Cursor Agent: the hooks of the user are one file.
fn cursor_command(verb: &str, dry: bool) -> Told {
    cursor_command_at(&cursor_path(), verb, dry)
}

fn cursor_command_at(path: &Path, verb: &str, dry: bool) -> Told {
    json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "cursor", &CURSOR_EVENTS.len(), cursor_has),
        |text| cursor_add(text).map(|done| done.map(|(text, _)| text)),
        |text| cursor_remove(text).map(|done| done.map(|(text, _)| text)),
    )
}

/// The same for Grok, whose file for Cursio is Cursio's own: when what is in it
/// is gone, so is the file.
fn grok_command(verb: &str, dry: bool) -> Told {
    grok_command_at(&grok_path(), verb, dry)
}

fn grok_command_at(path: &Path, verb: &str, dry: bool) -> Told {
    let told = json_command(
        path,
        verb,
        dry,
        |path| status_json(path, "grok", &GROK_EVENTS.len(), grok_has),
        |text| grok_add(text).map(|done| done.map(|(text, _)| text)),
        |text| grok_remove(text).map(|done| done.map(|(text, _)| text)),
    );
    let empty = std::fs::read_to_string(path).is_ok_and(|text| parse_json(Some(&text)).is_ok_and(|settings| settings.is_empty()));
    if verb == "uninstall" && !dry && told.1.is_none() && empty {
        let _ = std::fs::remove_file(path);
    }
    told
}

const ADDED: &str = "added Cursio's hooks to";
const HAS: &str = "already has Cursio's hooks";
const TOOK: &str = "took Cursio's hooks out of";
const HAS_NONE: &str = "has none of Cursio's hooks";

/// What is said of a file that was changed, and of one that was not, by the
/// verb that changed it (or would have: `status` says it itself).
fn words_of(verb: &str) -> (&'static str, &'static str) {
    if verb == "uninstall" { (TOOK, HAS_NONE) } else { (ADDED, HAS) }
}

/// What the verb comes to for Codex: its hooks are one file and what it was
/// told to trust another.
fn codex_command(verb: &str, dry: bool, trust: bool) -> Told {
    let hooks = codex_hooks::hooks_path();
    let config = codex_path();
    codex_command_at(&hooks, &config, verb, dry, trust)
}

fn codex_command_at(hooks: &Path, config: &Path, verb: &str, dry: bool, trust: bool) -> Told {
    match verb {
        "status" => match status_codex(hooks, config) {
            Ok(text) => (vec![text], None),
            Err(problem) => (Vec::new(), Some(problem)),
        },
        "install" => codex_install(hooks, config, dry, trust),
        _ => codex_uninstall(hooks, config, dry),
    }
}

fn codex_install(hooks: &Path, config: &Path, dry: bool, trust: bool) -> Told {
    let mut lines = Vec::new();
    // What `hooks.json` comes to with Cursio's hooks in it: what Codex has to
    // be told to trust.
    let mut after = None;
    let first = change(hooks, dry, |text| {
        let added = codex_hooks::add(text)?;
        after = Some(match &added {
            Some((changed, _)) => changed.clone(),
            None => text.unwrap_or("").to_string(),
        });
        Ok(added.map(|(changed, _)| changed))
    });
    let first = match first {
        Ok(first) => first,
        Err(problem) => return (lines, Some(problem)),
    };
    lines.push(first.says(hooks, ADDED, HAS));
    if !trust {
        lines.push(
            "Codex runs a hook only once it was told to trust it: look at Cursio's in its /hooks, \
             or run `cursio hooks install codex` without --no-trust"
                .to_string(),
        );
        return (lines, None);
    }
    let hooks_of_ours = match codex_hooks::mine(hooks, after.as_deref()) {
        Ok(found) => found,
        Err(problem) => return (lines, Some(format!("{} {problem}", hooks.display()))),
    };
    match change(config, dry, |text| codex_hooks::trust(text, &hooks_of_ours)) {
        Ok(done) => lines.push(done.says(config, "recorded that Codex trusts Cursio's hooks in", "already has Cursio's hooks trusted")),
        Err(problem) => {
            lines.push(
                "the hooks are in, but Codex was not told to trust them; it skips them until it is \
                 (look at them in its /hooks)"
                    .to_string(),
            );
            return (lines, Some(problem));
        }
    }
    if !dry && !first.nothing() {
        lines.push("(a Codex that is running reads its hooks when it starts: they count from its next session)".to_string());
    }
    (lines, None)
}

fn codex_uninstall(hooks: &Path, config: &Path, dry: bool) -> Told {
    let mut lines = Vec::new();
    // What Codex was told of the hooks is kept under the name of each one;
    // the names are read off `hooks.json` before the hooks are gone from it.
    let keys = match read_for_status(hooks)
        .and_then(|text| codex_hooks::mine(hooks, text.as_deref()).map_err(|problem| format!("{} {problem}", hooks.display())))
    {
        Ok(found) => found.into_iter().map(|one| one.key).collect::<Vec<_>>(),
        Err(problem) => return (lines, Some(problem)),
    };
    match change(hooks, dry, |text| codex_hooks::remove(text).map(|done| done.map(|(changed, _)| changed))) {
        Ok(done) => lines.push(done.says(hooks, TOOK, HAS_NONE)),
        Err(problem) => return (lines, Some(problem)),
    }
    match change(config, dry, |text| codex_hooks::forget(text, &keys)) {
        Ok(done) if done.nothing() => {}
        Ok(done) => lines.push(done.says(config, "took what Codex was told about Cursio's hooks out of", "")),
        Err(problem) => return (lines, Some(problem)),
    }
    (lines, None)
}

/// How an agent stands with Cursio's hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hooked {
    /// The agent has no folder on this computer: it has not been used here.
    NotHere,
    /// None of Cursio's hooks are in its settings.
    No,
    /// Some are: so many of so many.
    Partly(usize, usize),
    /// Codex has them, and has not been told to trust so many of them, which
    /// it does not run until it is.
    Untrusted(usize),
    Yes,
    /// What is there is an older Cursio's extension (of pi or OpenCode).
    Old,
    /// The settings cannot be read; what is wrong with them.
    Unreadable(String),
}

/// Whether Claude Code (`"claude"`) or Codex has Cursio's hooks, and where
/// they are, as it is shown. Changes nothing.
pub fn hooked(agent: &str) -> (Hooked, String) {
    if agent == "dsh" {
        return dsh_hooked_in(&plugins::dsh::folder());
    }
    let folder = match agent {
        "claude" => claude_folder(),
        "gemini" => gemini_folder(),
        "cursor" => cursor_folder(),
        "grok" => grok_folder(),
        _ => codex_folder(),
    };
    hooked_in(agent, &folder)
}

/// How `agent` stands with Cursio's hooks inside `folder`, without changing anything.
#[cfg(any(feature = "gui", test))]
pub fn hooked_in_folder(agent: &str, folder: &Path) -> (Hooked, String) {
    if agent == "dsh" {
        return dsh_hooked_in(folder);
    }
    hooked_in(agent, folder)
}

/// Installs or uninstalls Cursio's hooks for `agent` inside `folder`, backing up any existing settings file.
#[cfg(any(feature = "gui", test))]
pub fn change_in_folder(verb: &str, agent: &str, folder: &Path) -> (Vec<String>, Option<String>) {
    match agent {
        "claude" => claude_command_at(&folder.join("settings.json"), verb, false),
        "codex" => codex_command_at(&folder.join("hooks.json"), &folder.join("config.toml"), verb, false, true),
        "gemini" => gemini_command_at(&folder.join("settings.json"), verb, false),
        "cursor" | "cursor-agent" => cursor_command_at(&folder.join("hooks.json"), verb, false),
        "grok" => grok_command_at(&folder.join("hooks").join("cursio.json"), verb, false),
        "dsh" => dsh_command_in(folder, verb, false),
        other => (Vec::new(), Some(format!("{other} has nothing to {verb}"))),
    }
}

/// What tells which of the hooks of Cursio's are in the text of a file (none
/// when there is no file).
type Has = fn(Option<&str>) -> Result<Vec<&'static str>, String>;

fn hooked_in(agent: &str, folder: &Path) -> (Hooked, String) {
    // The agents whose hooks are in one JSON file: which, and how many there are.
    let json: Option<(PathBuf, usize, Has)> = match agent {
        "claude" => Some((folder.join("settings.json"), CLAUDE_EVENTS.len(), claude_has)),
        "gemini" => Some((folder.join("settings.json"), GEMINI_EVENTS.len(), gemini_has)),
        "cursor" => Some((folder.join("hooks.json"), CURSOR_EVENTS.len(), cursor_has)),
        "grok" => Some((folder.join("hooks").join("cursio.json"), GROK_EVENTS.len(), grok_has)),
        _ => None,
    };
    if let Some((path, total, has)) = json {
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == total => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), total),
        };
        return (state, place);
    }
    let hooks = folder.join("hooks.json");
    let config = folder.join("config.toml");
    let place = shown(&hooks);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let (hooks_text, config_text) = match (read_for_status(&hooks), read_for_status(&config)) {
        (Ok(hooks_text), Ok(config_text)) => (hooks_text, config_text),
        (Err(problem), _) | (_, Err(problem)) => return (Hooked::Unreadable(problem), place),
    };
    let state = match codex_hooks::standing(&hooks, hooks_text.as_deref(), &config, config_text.as_deref()) {
        Err(problem) => Hooked::Unreadable(problem),
        Ok(standing) if standing.present == 0 => Hooked::No,
        Ok(standing) if standing.present < CODEX_EVENTS.len() => Hooked::Partly(standing.present, CODEX_EVENTS.len()),
        Ok(standing) if standing.trusted < standing.hooks => Hooked::Untrusted(standing.hooks - standing.trusted),
        Ok(_) => Hooked::Yes,
    };
    (state, place)
}

fn status_json(
    path: &Path,
    word: &str,
    total: &usize,
    has: impl FnOnce(Option<&str>) -> Result<Vec<&'static str>, String>,
) -> Result<Done, String> {
    let text = read_for_status(path)?;
    let have = has(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
    Ok(Done::Told(match have.len() {
        0 => format!("no hooks in {}", shown(path)),
        n if n == *total => format!("installed in {}", shown(path)),
        _ => format!("only some hooks in {} ({}); `cursio hooks install {word}` adds the rest", shown(path), have.join(", ")),
    }))
}

fn status_codex(hooks: &Path, config: &Path) -> Result<String, String> {
    let hooks_text = read_for_status(hooks)?;
    let config_text = read_for_status(config)?;
    let standing = codex_hooks::standing(hooks, hooks_text.as_deref(), config, config_text.as_deref())?;
    let old = if standing.notify {
        format!(" (and a `notify` line of Cursio's from before there were hooks in {}; uninstall takes it out)", shown(config))
    } else {
        String::new()
    };
    Ok(if standing.present == 0 {
        format!("no hooks in {}{old}", shown(hooks))
    } else if standing.present < CODEX_EVENTS.len() {
        format!(
            "only some hooks in {} ({} of {}); `cursio hooks install codex` adds the rest{old}",
            shown(hooks),
            standing.present,
            CODEX_EVENTS.len()
        )
    } else if standing.trusted < standing.hooks {
        format!(
            "installed in {}, but Codex skips {} of them until it is told to trust them: \
             `cursio hooks install codex` records that (or look at them in Codex's /hooks){old}",
            shown(hooks),
            standing.hooks - standing.trusted
        )
    } else {
        format!("installed in {}, and Codex trusts them{old}", shown(hooks))
    })
}

// ---- dsh: a plugin file, and a block in the patch file that names it ----------------------

/// How dsh stands with Cursio's plugin, and the file that names it: two things are in its home, the plugin and the
/// block in `cordis.patch.yml` that names it, and one of the two is `Partly`.
fn dsh_hooked_in(folder: &Path) -> (Hooked, String) {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    let place = shown(&patch);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let (patch_text, plugin_text) = match (read_for_status(&patch), read_for_status(&plugin)) {
        (Ok(patch_text), Ok(plugin_text)) => (patch_text, plugin_text),
        (Err(problem), _) | (_, Err(problem)) => return (Hooked::Unreadable(problem), place),
    };
    let named = match plugins::dsh::has(patch_text.as_deref()) {
        Ok(named) => named,
        Err(problem) => return (Hooked::Unreadable(format!("{place} {problem}")), place),
    };
    let state = match plugin_text.as_deref() {
        None if !named => Hooked::No,
        None => Hooked::Partly(1, 2),
        Some(text) if !plugins::dsh::plugin_is_ours(text) => {
            Hooked::Unreadable(format!("{} is somebody else's file, not Cursio's", shown(&plugin)))
        }
        Some(_) if !named => Hooked::Partly(1, 2),
        Some(text) if text == plugins::dsh::PLUGIN => Hooked::Yes,
        Some(_) => Hooked::Old,
    };
    (state, place)
}

/// What the verb comes to for dsh, whose home is `folder`.
fn dsh_command_in(folder: &Path, verb: &str, dry: bool) -> Told {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    match verb {
        "status" => {
            let (state, place) = dsh_hooked_in(folder);
            let said = match state {
                Hooked::NotHere | Hooked::No => format!("no plugin in {place}"),
                Hooked::Yes => format!("installed in {place}, and the plugin is {}", shown(&plugin)),
                Hooked::Old => format!(
                    "{place} names an older Cursio's plugin ({}); `cursio hooks install dsh` brings it up to date",
                    shown(&plugin)
                ),
                Hooked::Partly(..) | Hooked::Untrusted(_) => format!(
                    "only half of it is there (the block in {place}, and the plugin file {}); `cursio hooks install dsh` puts the rest",
                    shown(&plugin)
                ),
                Hooked::Unreadable(problem) => return (Vec::new(), Some(problem)),
            };
            (vec![said], None)
        }
        "install" => dsh_install(&patch, &plugin, dry),
        _ => dsh_uninstall(&patch, &plugin, dry),
    }
}

/// The plugin goes in first, so that the patch file never names a file that is not there (dsh does not start with a
/// plugin it cannot load), and nothing is written at all when the patch file cannot be added to.
fn dsh_install(patch: &Path, plugin: &Path, dry: bool) -> Told {
    let fit = read_for_status(patch)
        .and_then(|text| plugins::dsh::add(text.as_deref()).map_err(|problem| format!("{} {problem}", patch.display())));
    if let Err(problem) = fit {
        return (Vec::new(), Some(problem));
    }
    let plugin_done = change(plugin, dry, |text| match text {
        Some(text) if !plugins::dsh::plugin_is_ours(text) => {
            Err("is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)".into())
        }
        Some(text) if text == plugins::dsh::PLUGIN => Ok(None),
        _ => Ok(Some(plugins::dsh::PLUGIN.to_string())),
    });
    let plugin_done = match plugin_done {
        Ok(done) => done,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let patch_done = match change(patch, dry, plugins::dsh::add) {
        Ok(done) => done,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let mut lines = vec![
        plugin_done.says(plugin, "put Cursio's plugin in", "has Cursio's plugin already"),
        patch_done.says(patch, "added Cursio's plugin to", "already names Cursio's plugin"),
    ];
    let unchanged = plugin_done.nothing() && patch_done.nothing();
    if !dry && !unchanged {
        lines.push("(a dsh that is running reads its patches when it starts: it counts from its next start)".to_string());
    }
    (lines, None)
}

/// The block goes out of the patch file first, so that it never names a plugin that is gone. A plugin file that is
/// not Cursio's is left where it is.
fn dsh_uninstall(patch: &Path, plugin: &Path, dry: bool) -> Told {
    let unpatched = match dsh_unpatch(patch, dry) {
        Ok(said) => said,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let unplugged = match read_for_status(plugin) {
        Err(problem) => return (vec![unpatched], Some(problem)),
        Ok(None) => format!("{} has none of Cursio's plugin: no file", shown(plugin)),
        Ok(Some(text)) if !plugins::dsh::plugin_is_ours(&text) => {
            format!("{} is somebody else's file, not Cursio's; it is left as it is", shown(plugin))
        }
        Ok(Some(_)) if dry => format!("would remove {} (nothing was removed)", shown(plugin)),
        Ok(Some(_)) => match std::fs::remove_file(plugin) {
            Ok(()) => format!("took Cursio's plugin out of {}: the file is gone", shown(plugin)),
            Err(error) => return (vec![unpatched], Some(format!("cannot remove {}: {error}", plugin.display()))),
        },
    };
    (vec![unpatched, unplugged], None)
}

/// Takes Cursio's block out of the patch file. A file that has nothing else in it was Cursio's to make, and is removed
/// (as it was, it is kept beside); a link is not removed, but left a list of nothing, which dsh starts with and an
/// empty file it does not.
fn dsh_unpatch(patch: &Path, dry: bool) -> Result<String, String> {
    let is_link = std::fs::symlink_metadata(patch).is_ok_and(|metadata| metadata.file_type().is_symlink());
    let before = read_for_status(patch)?;
    let after = plugins::dsh::remove(before.as_deref()).map_err(|problem| format!("{} {problem}", patch.display()))?;
    if !is_link && after.as_deref().is_some_and(|after| after.trim().is_empty()) {
        if dry {
            return Ok(format!(
                "would take Cursio's plugin out of {}: nothing else is in it, so the file would go (nothing was removed)",
                shown(patch)
            ));
        }
        let backup = backup_path(patch);
        std::fs::copy(patch, &backup)
            .and_then(|_| std::fs::remove_file(patch))
            .map_err(|error| format!("cannot remove {}: {error}", patch.display()))?;
        return Ok(format!(
            "took Cursio's plugin out of {}: nothing else was in it, so the file is gone (as it was, it is kept in {})",
            shown(patch),
            shown(&backup)
        ));
    }
    let done = change(patch, dry, |text| {
        plugins::dsh::remove(text).map(|after| after.map(|after| if after.trim().is_empty() { "[]\n".to_string() } else { after }))
    })?;
    Ok(done.says(patch, "took Cursio's plugin out of", "has none of Cursio's plugin"))
}

// ---- Claude Code's limits ------------------------------------------------------------------
//
// Claude Code tells how much of its 5-hour and weekly limits is used to one program only: the status line, on its
// standard input. So that Cursio can show them, `cursio hooks install claude --usage` has Claude Code run `cursio
// statusline` there, which keeps what it is told and runs the status line that the user had inside it, printing what
// that prints. The status line as it was is set aside in a file of Cursio's, and `uninstall` puts it back.

/// How the settings of Claude Code have its status line.
#[derive(Debug, PartialEq)]
enum Line {
    /// There is none.
    Nothing,
    /// Cursio's (`cursio statusline`).
    Cursio,
    /// The user's own: the `statusLine` as it is.
    Own(Value),
}

fn line_of(settings: &Map<String, Value>) -> Line {
    match settings.get("statusLine") {
        None => Line::Nothing,
        Some(line) if line.get("command").and_then(Value::as_str).is_some_and(limits::is_ours) => Line::Cursio,
        Some(line) => Line::Own(line.clone()),
    }
}

fn usage_line(text: Option<&str>) -> Result<Line, String> {
    Ok(line_of(&parse_json(text)?))
}

/// The command of a status line, for a line that says it.
fn command_of(line: &Value) -> String {
    line.get("command").and_then(Value::as_str).map_or_else(|| "which is not a command".to_string(), |command| format!("`{command}`"))
}

/// The command that has Claude Code run Cursio's status line, for the program of Cursio at `program`: quoted for the
/// shell when it has to be.
fn statusline_for(program: &str) -> String {
    let plain = !program.is_empty() && program.chars().all(|ch| ch.is_ascii_alphanumeric() || "/._-+@%:=,".contains(ch));
    if plain { format!("{program} statusline") } else { format!("'{}' statusline", program.replace('\'', r"'\''")) }
}

/// The settings with Cursio's status line in them, and the status line of the user's that it takes the place of (to be
/// set aside: it is run inside Cursio's, and put back by `usage_remove`). `None` when Cursio's is there already. What
/// else the user set for their status line (its `padding`) stays, so that it looks as it did.
pub(crate) fn usage_add(text: Option<&str>, program: &str) -> Result<Option<(String, Option<Value>)>, String> {
    let mut settings = parse_json(text)?;
    let ours = statusline_for(program);
    // A status line that Cursio does not know for its own would be run inside itself.
    if !limits::is_ours(&ours) {
        return Err(format!("cannot be given Cursio's status line, which is known by the program being called cursio ({program} is not)"));
    }
    let kept = match line_of(&settings) {
        Line::Cursio => return Ok(None),
        Line::Nothing => None,
        Line::Own(line) => {
            let command = line.get("command").and_then(Value::as_str).is_some_and(|command| !command.trim().is_empty());
            if !command || line.get("type").and_then(Value::as_str).is_some_and(|kind| kind != "command") {
                return Err("has a status line that is not a command, which Cursio could not run inside its own: it is left as it is".to_string());
            }
            Some(line)
        }
    };
    let mut line = kept.clone().unwrap_or_else(|| json!({}));
    line["type"] = json!("command");
    line["command"] = json!(ours);
    settings.insert("statusLine".to_string(), line);
    Ok(Some((pretty(settings), kept)))
}

/// The settings with the status line of the user's where Cursio's is (given by `kept`, which is asked only then), or with
/// none if they had none, and what was put back. `None` when Cursio's is not what they have.
pub(crate) fn usage_remove(
    text: Option<&str>,
    kept: impl FnOnce() -> Result<Option<Value>, String>,
) -> Result<Option<(String, Option<Value>)>, String> {
    let mut settings = parse_json(text)?;
    if line_of(&settings) != Line::Cursio {
        return Ok(None);
    }
    let line = kept()?;
    match &line {
        Some(line) => {
            settings.insert("statusLine".to_string(), line.clone());
        }
        None => {
            settings.shift_remove("statusLine");
        }
    }
    Ok(Some((pretty(settings), line)))
}

/// The status line of the user's that was set aside, if one was.
fn kept_line(original: &Path) -> Result<Option<Value>, String> {
    match std::fs::read_to_string(original) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("cannot put your status line back: what was set aside in {} is not valid JSON ({error})", shown(original))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", shown(original))),
    }
}

/// Sets the status line of the user's aside (and no file at all when there is none, so that one from before is not run).
fn keep_line(original: &Path, line: Option<&Value>) -> Result<(), String> {
    let io = |error: std::io::Error| format!("cannot write {}: {error}", shown(original));
    match line {
        Some(line) => limits::write_private(original, &format!("{}\n", serde_json::to_string_pretty(line).unwrap_or_default())).map_err(io),
        None => match std::fs::remove_file(original) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io(error)),
            _ => Ok(()),
        },
    }
}

fn usage_status(path: &Path, original: &Path) -> Result<String, String> {
    let text = read_for_status(path)?;
    let line = usage_line(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
    Ok(match line {
        Line::Cursio => {
            let inside = match kept_line(original) {
                Ok(Some(line)) => format!("; yours runs inside it: {}", command_of(&line)),
                Ok(None) => "; you had no status line of your own".to_string(),
                Err(problem) => format!("; {problem}"),
            };
            format!("Cursio's status line is in {}, and Cursio shows Claude Code's limits{inside}", shown(path))
        }
        Line::Own(line) => format!(
            "the status line in {} is your own ({}): Cursio does not show Claude Code's limits; \
             `cursio hooks install claude --usage` has Cursio's run it, and yours inside it",
            shown(path),
            command_of(&line)
        ),
        Line::Nothing => format!(
            "no status line in {}: Cursio does not show Claude Code's limits; `cursio hooks install claude --usage` sets one",
            shown(path)
        ),
    })
}

/// What the verb comes to for the status line of Claude Code's settings in `path`, with the status line of the user's set
/// aside in `original`, and `program` for Cursio's.
fn usage_command_at(path: &Path, original: &Path, program: &str, verb: &str, dry: bool) -> Told {
    let problem = |problem: String| (Vec::new(), Some(problem));
    match verb {
        "status" => usage_status(path, original).map_or_else(problem, |line| (vec![line], None)),
        "install" => {
            let mut set_aside = None;
            let done = change(path, dry, |text| {
                let Some((after, kept)) = usage_add(text, program)? else { return Ok(None) };
                // Set aside before the settings change: if that fails, they are as they were.
                if !dry {
                    keep_line(original, kept.as_ref())?;
                }
                set_aside = Some(kept);
                Ok(Some(after))
            });
            match done {
                Err(wrong) => problem(wrong),
                Ok(done) => {
                    let nothing = "already has Cursio's status line, which shows Claude Code's limits";
                    let mut lines = vec![done.says(path, "set Cursio's status line, which shows Claude Code's limits, in", nothing)];
                    if let Some(kept) = set_aside {
                        lines.push(match kept {
                            Some(line) => format!(
                                "yours, {}, runs inside it and shows what it showed; `cursio hooks uninstall claude --usage` puts it back",
                                command_of(&line)
                            ),
                            None => "it shows one short line of the limits (5h 24% \u{b7} 7d 41%); `cursio hooks uninstall claude --usage` takes it out"
                                .to_string(),
                        });
                    }
                    (lines, None)
                }
            }
        }
        _ => {
            let mut put_back = None;
            let done = change(path, dry, |text| {
                Ok(usage_remove(text, || kept_line(original))?.map(|(after, line)| {
                    put_back = Some(line);
                    after
                }))
            });
            // What was set aside is of no use once the settings no longer have Cursio's status line.
            if done.is_ok() && !dry {
                let _ = std::fs::remove_file(original);
            }
            match done {
                Err(wrong) => problem(wrong),
                Ok(done) => {
                    let mut lines = vec![done.says(path, "took Cursio's status line out of", "has no status line of Cursio's")];
                    if let Some(line) = put_back {
                        lines.push(match line {
                            Some(line) => format!("yours, {}, is back as it was", command_of(&line)),
                            None => "you had none before it, and have none now".to_string(),
                        });
                    }
                    (lines, None)
                }
            }
        }
    }
}

/// The same for the settings of Claude Code on this computer, with the program that is running as Cursio's.
fn usage_command(verb: &str, dry: bool) -> Told {
    let program = match std::env::current_exe() {
        Ok(program) => program.display().to_string(),
        Err(error) if verb == "install" => return (Vec::new(), Some(format!("cannot tell where Cursio is: {error}"))),
        Err(_) => String::new(),
    };
    usage_command_at(&claude_path(), &limits::usage_dir().join(limits::ORIGINAL_FILE), &program, verb, dry)
}

/// `cursio hooks install|uninstall|status claude --usage [--dry-run]`.
fn usage_flag(verb: &str, args: &[String], which: Option<&str>) -> i32 {
    let fine = args.iter().all(|arg| matches!(arg.as_str(), "claude" | "--usage" | "--dry-run"));
    if which != Some("claude") || !fine {
        let flags = if verb == "status" { "" } else { " [--dry-run]" };
        eprintln!("usage: cursio hooks {verb} claude --usage{flags}");
        return 2;
    }
    let (lines, problem) = usage_command(verb, args.iter().any(|arg| arg == "--dry-run"));
    i32::from(tell("Claude Code", lines, problem))
}

/// Whether Claude Code's status line is Cursio's, which is what tells Cursio its limits. Changes nothing.
pub fn usage_on() -> bool {
    usage_on_at(&claude_path())
}

fn usage_on_at(path: &Path) -> bool {
    matches!(read_for_status(path).and_then(|text| usage_line(text.as_deref())), Ok(Line::Cursio))
}

/// What `cursio hooks install claude --usage` (or `uninstall`) comes to, for the window to do on a click: what was said
/// of it, line by line, and what went wrong if something did.
pub fn usage_change(verb: &str) -> (Vec<String>, Option<String>) {
    usage_command(verb, false)
}

/// How the limits of Claude Code stand here, as the line `cursio hooks look claude --usage` prints for a window on another
/// computer to read: `claude-limits`, `on` (Cursio's status line is in the settings), `off`, `own` (the user's is) or
/// `trouble` and what it is, and the file, with a tab between. Changes nothing.
pub fn usage_look() -> String {
    usage_look_at(&claude_path())
}

fn usage_look_at(path: &Path) -> String {
    let state = match read_for_status(path).and_then(|text| usage_line(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))) {
        Ok(Line::Cursio) => "on".to_string(),
        Ok(Line::Own(_)) => "own".to_string(),
        Ok(Line::Nothing) => "off".to_string(),
        Err(problem) => format!("trouble {}", problem.replace(['\t', '\n'], " ")),
    };
    format!("claude-limits\t{state}\t{}\n", shown(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_file_is_said_for_the_verb_that_changed_it() {
        // Uninstalling is not adding: the words of the one are not the other's.
        assert_eq!(words_of("install"), (ADDED, HAS));
        assert_eq!(words_of("uninstall"), (TOOK, HAS_NONE));
        let path = Path::new("/home/nobody/.claude/settings.json");
        let changed = Wrote::Changed { backup: None };
        assert!(said(path, &changed, TOOK, HAS_NONE).starts_with("took Cursio's hooks out of "));
        assert!(said(path, &Wrote::Nothing, TOOK, HAS_NONE).ends_with("has none of Cursio's hooks"));
        assert!(said(path, &changed, ADDED, HAS).starts_with("added Cursio's hooks to "));
    }

    fn events(settings: &str) -> Vec<String> {
        let value: Value = serde_json::from_str(settings).unwrap();
        value["hooks"].as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn the_folder_is_named_the_way_codex_names_it() {
        let dir = std::env::temp_dir().join(format!("cursio-named-{}", std::process::id()));
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let resolved = std::fs::canonicalize(&real).unwrap();
        // Given in CODEX_HOME: followed to where it is.
        assert_eq!(named_folder(link.clone(), true), resolved);
        assert_eq!(named_folder(real.clone(), true), resolved);
        // The default is taken as it is, a link or not.
        assert_eq!(named_folder(link.clone(), false), link);
        // A folder that is not there yet is named as it was given.
        assert_eq!(named_folder(dir.join("nowhere"), true), dir.join("nowhere"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_agent_has_of_cursio_hooks_is_told_without_changing_anything() {
        let dir = folder("claude");
        let path = dir.join("settings.json");
        assert_eq!(hooked_in("claude", &dir.join("nowhere")).0, Hooked::NotHere);
        assert_eq!(hooked_in("claude", &dir).0, Hooked::No, "a folder and no file");
        let (text, _) = claude_add(None).unwrap().unwrap();
        std::fs::write(&path, &text).unwrap();
        assert_eq!(hooked_in("claude", &dir).0, Hooked::Yes);
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Notification");
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(hooked_in("claude", &dir).0, Hooked::Partly(CLAUDE_EVENTS.len() - 1, CLAUDE_EVENTS.len()));
        std::fs::write(&path, r#"{"model": "opus"}"#).unwrap();
        assert_eq!(hooked_in("claude", &dir).0, Hooked::No);
        std::fs::write(&path, "{ not json").unwrap();
        let (state, place) = hooked_in("claude", &dir);
        assert!(matches!(&state, Hooked::Unreadable(problem) if problem.contains("not valid JSON")), "{state:?}");
        assert!(place.ends_with("settings.json"));
        // Looking left it as it was.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_has_cursio_hooks_trusted_or_not_or_none() {
        let dir = folder("codex");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        assert_eq!(hooked_in("codex", &dir.join("nowhere")).0, Hooked::NotHere);
        assert_eq!(hooked_in("codex", &dir).0, Hooked::No, "a folder and no files");
        std::fs::write(&config, "model = \"o3\"\n").unwrap();
        assert_eq!(hooked_in("codex", &dir).0, Hooked::No);

        // In hooks.json, and Codex has not been told to trust them.
        let text = codex_hooks::add(None).unwrap().unwrap().0;
        std::fs::write(&hooks, &text).unwrap();
        let (state, place) = hooked_in("codex", &dir);
        assert_eq!(state, Hooked::Untrusted(CODEX_EVENTS.len()));
        assert!(place.ends_with("hooks.json"), "{place}");

        // Told.
        let told = codex_hooks::trust(Some("model = \"o3\"\n"), &codex_hooks::mine(&hooks, Some(&text)).unwrap())
            .unwrap()
            .unwrap();
        std::fs::write(&config, &told).unwrap();
        assert_eq!(hooked_in("codex", &dir).0, Hooked::Yes);

        // Some of them: the others are what is missing.
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Stop");
        std::fs::write(&hooks, serde_json::to_string(&value).unwrap()).unwrap();
        assert_eq!(hooked_in("codex", &dir).0, Hooked::Partly(CODEX_EVENTS.len() - 1, CODEX_EVENTS.len()));

        // What cannot be read is said, and left as it was.
        std::fs::write(&hooks, "{ not json").unwrap();
        assert!(matches!(hooked_in("codex", &dir).0, Hooked::Unreadable(problem) if problem.contains("not valid JSON")));
        std::fs::write(&hooks, &text).unwrap();
        std::fs::write(&config, "= broken").unwrap();
        assert!(matches!(hooked_in("codex", &dir).0, Hooked::Unreadable(problem) if problem.contains("not valid TOML")));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "= broken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hooks_are_added_to_settings_that_have_none() {
        let (text, added) = claude_add(None).unwrap().unwrap();
        assert_eq!(added, CLAUDE_EVENTS);
        assert_eq!(events(&text), CLAUDE_EVENTS);
        assert!(text.ends_with("}\n"));
        // What it says is what `cursio hooks` prints.
        let printed: Value = serde_json::from_str(&crate::hooks::claude_settings()).unwrap();
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(printed, written);
        // An empty file is the same as none.
        assert_eq!(claude_add(Some("  \n")).unwrap().unwrap().1, CLAUDE_EVENTS);
    }

    #[test]
    fn what_was_there_stays_where_it_was() {
        let before = r#"{
  "model": "opus",
  "permissions": { "allow": ["Bash(ls)"], "deny": [] },
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }],
    "PreCompact": [{ "hooks": [{ "type": "command", "command": "echo compacting" }] }]
  },
  "env": { "A": "1" }
}"#;
        let (text, added) = claude_add(Some(before)).unwrap().unwrap();
        assert_eq!(added, CLAUDE_EVENTS);
        let value: Value = serde_json::from_str(&text).unwrap();
        // The order of the keys is the order they had.
        let keys: Vec<&String> = value.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "permissions", "hooks", "env"]);
        let hooks = value["hooks"].as_object().unwrap();
        let order: Vec<&String> = hooks.keys().collect();
        assert_eq!(&order[..2], ["Stop", "PreCompact"]);
        assert_eq!(value["permissions"]["allow"][0], "Bash(ls)");
        assert_eq!(value["env"]["A"], "1");
        // The user's own hook for the same event is still first.
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        assert_eq!(value["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(value["hooks"]["PreCompact"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn hooks_are_not_added_twice() {
        let (text, _) = claude_add(None).unwrap().unwrap();
        assert_eq!(claude_add(Some(&text)).unwrap(), None);
        // Some are there: the rest are added.
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["hooks"].as_object_mut().unwrap().shift_remove("Notification");
        let partial = serde_json::to_string(&value).unwrap();
        let (_, added) = claude_add(Some(&partial)).unwrap().unwrap();
        assert_eq!(added, ["Notification"]);
        assert_eq!(claude_has(Some(&partial)).unwrap().len(), CLAUDE_EVENTS.len() - 1);
        assert_eq!(claude_has(Some(&text)).unwrap(), CLAUDE_EVENTS);
        assert_eq!(claude_has(None).unwrap(), Vec::<&str>::new());
    }

    #[test]
    fn settings_that_cannot_be_understood_are_not_touched() {
        assert!(claude_add(Some("{ not json")).unwrap_err().contains("not valid JSON"));
        assert!(claude_add(Some("[1, 2]")).unwrap_err().contains("not a JSON object"));
        assert!(claude_add(Some(r#"{"hooks": 3}"#)).unwrap_err().contains("not an object"));
        assert!(claude_add(Some(r#"{"hooks": {"Stop": {}}}"#)).unwrap_err().contains("not a list"));
        assert!(claude_remove(Some("{ not json")).is_err());
    }

    #[test]
    fn taking_the_hooks_out_leaves_the_rest() {
        let before = r#"{
  "model": "opus",
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }]
  }
}"#;
        let (added, _) = claude_add(Some(before)).unwrap().unwrap();
        let (removed, events) = claude_remove(Some(&added)).unwrap().unwrap();
        assert_eq!(events.len(), CLAUDE_EVENTS.len());
        let value: Value = serde_json::from_str(&removed).unwrap();
        let original: Value = serde_json::from_str(before).unwrap();
        // As if it had never been: the user's hook, and the key order.
        assert_eq!(value, original);
        // Nothing more to take out.
        assert_eq!(claude_remove(Some(&removed)).unwrap(), None);

        // From a file that was only Cursio's, the hooks go and so does the key.
        let (only, _) = claude_add(None).unwrap().unwrap();
        let (empty, _) = claude_remove(Some(&only)).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&empty).unwrap(), json!({}));

        // A hook of the user's beside Cursio's in one entry stays.
        let mixed = json!({"hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": "say done"},
            {"type": "command", "command": crate::hooks::RUN_CLAUDE},
        ]}]}})
        .to_string();
        let (left, _) = claude_remove(Some(&mixed)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&left).unwrap();
        assert_eq!(value["hooks"]["Stop"][0]["hooks"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
        // Settings with no hooks at all: nothing to do.
        assert_eq!(claude_remove(Some(r#"{"model": "x"}"#)).unwrap(), None);
        assert_eq!(claude_remove(None).unwrap(), None);
    }

    /// What an earlier Cursio put in Codex's config, before Codex had hooks.
    const OLD_NOTIFY: &str = r#"notify = ["sh", "-c", "[ -z \"$CURSIO_BIN\" ] || \"$CURSIO_BIN\" hook codex \"$1\"", "cursio"]"#;

    #[test]
    fn the_notify_line_of_an_earlier_cursio_is_noticed_and_given_back() {
        let before = "# my settings\nmodel = \"o3\"\n\n[profiles.fast]\nmodel = \"mini\"\n";
        let with = format!("# my settings\nmodel = \"o3\"\n{OLD_NOTIFY}\n\n[profiles.fast]\nmodel = \"mini\"\n");
        assert_eq!(notify_is_ours(&toml::from_str(&with).unwrap()), Some(true));
        let removed = codex_remove(Some(&with)).unwrap().unwrap();
        let table: toml::Table = toml::from_str(&removed).unwrap();
        let original: toml::Table = toml::from_str(before).unwrap();
        assert_eq!(table, original);
        assert!(removed.starts_with("# my settings\nmodel"));
        assert_eq!(codex_remove(Some(&removed)).unwrap(), None);
        assert_eq!(codex_remove(None).unwrap(), None);
    }

    #[test]
    fn a_notify_of_somebody_elses_is_left_alone() {
        let before = "notify = [\"python3\", \"/home/me/notify.py\"]\n";
        assert_eq!(notify_is_ours(&toml::from_str(before).unwrap()), Some(false));
        assert_eq!(codex_remove(Some(before)).unwrap(), None);
        assert_eq!(notify_is_ours(&toml::from_str("model = \"o3\"").unwrap()), None);
        // A notify in a section is a different key.
        let nested = format!("[tui]\n{OLD_NOTIFY}\n");
        assert_eq!(codex_remove(Some(&nested)).unwrap(), None);
        // One that is written over several lines is not Cursio's to cut.
        let several = "notify = [\n  \"sh\", \"-c\",\n  \"[ -z $CURSIO_BIN ] || $CURSIO_BIN hook codex\",\n]\n";
        let error = codex_remove(Some(several)).unwrap_err();
        assert!(error.contains("remove it by hand"), "{error}");
        assert!(codex_remove(Some("model = ")).unwrap_err().contains("not valid TOML"));
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn codex_gets_its_hooks_and_the_trust_for_them_and_gives_both_back() {
        let dir = folder("codex-flow");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        let mine = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#;
        std::fs::write(&hooks, mine).unwrap();
        std::fs::write(&config, "model = \"o3\"\n").unwrap();

        // Saying what would be done changes nothing.
        let (lines, problem) = codex_install(&hooks, &config, true, true);
        assert_eq!(problem, None);
        assert!(lines.len() == 2 && lines.iter().all(|line| line.starts_with("would change")), "{lines:?}");
        assert_eq!(read(&hooks), mine);
        assert_eq!(read(&config), "model = \"o3\"\n");
        assert!(!backup_path(&hooks).exists());

        // For real: both files, each kept as it was.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("added Cursio's hooks to") && lines[0].contains("is kept in"), "{lines:?}");
        assert!(lines[1].starts_with("recorded that Codex trusts Cursio's hooks in"), "{lines:?}");
        assert!(lines[2].contains("from its next session"), "{lines:?}");
        assert_eq!(read(&backup_path(&hooks)), mine);
        assert_eq!(read(&backup_path(&config)), "model = \"o3\"\n");
        assert_eq!(hooked_in("codex", &dir).0, Hooked::Yes);
        let value: Value = serde_json::from_str(&read(&hooks)).unwrap();
        assert_eq!(value["hooks"]["Stop"][0]["hooks"][0]["command"], "say done", "the user's own is first");
        assert_eq!(value["hooks"]["Stop"].as_array().unwrap().len(), 2);
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.contains("installed in") && status.contains("Codex trusts them"), "{status}");

        // Again: nothing is left to do.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].contains("already has Cursio's hooks"), "{lines:?}");
        assert!(lines[1].contains("already has Cursio's hooks trusted"), "{lines:?}");
        assert_eq!(lines.len(), 2, "{lines:?}");

        // Taking them out: both files are as they were, but for what they are.
        let (lines, problem) = codex_uninstall(&hooks, &config, false);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("took Cursio's hooks out of"), "{lines:?}");
        assert!(lines[1].starts_with("took what Codex was told about Cursio's hooks out of"), "{lines:?}");
        assert_eq!(serde_json::from_str::<Value>(&read(&hooks)).unwrap(), serde_json::from_str::<Value>(mine).unwrap());
        assert_eq!(read(&config), "model = \"o3\"\n");
        assert_eq!(hooked_in("codex", &dir).0, Hooked::No);
        // And again: there is nothing, and the config is not even mentioned.
        let (lines, problem) = codex_uninstall(&hooks, &config, false);
        assert_eq!(problem, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("has none of Cursio's hooks"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_can_be_given_the_hooks_and_left_to_trust_them_itself() {
        let dir = folder("codex-notrust");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, "model = \"o3\"\n").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, false);
        assert_eq!(problem, None);
        assert!(lines[0].starts_with("added Cursio's hooks to") && lines[0].contains("a new file"), "{lines:?}");
        assert!(lines[1].contains("/hooks"), "{lines:?}");
        assert_eq!(read(&config), "model = \"o3\"\n", "the config is not touched");
        assert!(!backup_path(&config).exists());
        assert_eq!(hooked_in("codex", &dir).0, Hooked::Untrusted(CODEX_EVENTS.len()));
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.contains(&format!("skips {} of them until it is told to trust them", CODEX_EVENTS.len())), "{status}");
        assert!(status.contains("cursio hooks install codex"), "{status}");
        // Later, with the trust: the hooks are there already, the trust is new.
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert_eq!(problem, None);
        assert!(lines[0].contains("already has Cursio's hooks"), "{lines:?}");
        assert!(lines[1].starts_with("recorded that Codex trusts"), "{lines:?}");
        assert_eq!(hooked_in("codex", &dir).0, Hooked::Yes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_codex_cannot_be_told_in_leaves_the_hooks_in_and_says_so() {
        let dir = folder("codex-broken");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, "model = ").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert!(problem.is_some_and(|problem| problem.contains("not valid TOML")));
        assert!(lines[0].starts_with("added Cursio's hooks to"), "{lines:?}");
        assert!(lines[1].contains("was not told to trust them"), "{lines:?}");
        assert_eq!(read(&config), "model = ", "left as it was");
        // A hooks.json that cannot be read is where it stops.
        std::fs::write(&hooks, "{ nope").unwrap();
        let (lines, problem) = codex_install(&hooks, &config, false, true);
        assert!(lines.is_empty());
        assert!(problem.is_some_and(|problem| problem.contains("not valid JSON")));
        assert_eq!(read(&hooks), "{ nope");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_earlier_cursio_left_in_the_config_goes_when_the_hooks_do() {
        let dir = folder("codex-old");
        let hooks = dir.join("hooks.json");
        let config = dir.join("config.toml");
        std::fs::write(&config, format!("model = \"o3\"\n{OLD_NOTIFY}\n")).unwrap();
        let status = status_codex(&hooks, &config).unwrap();
        assert!(status.starts_with("no hooks in") && status.contains("`notify` line of Cursio's"), "{status}");
        codex_install(&hooks, &config, false, true);
        assert!(read(&config).contains("notify"), "installing adds, and takes nothing out");
        codex_uninstall(&hooks, &config, false);
        let after = read(&config);
        assert!(!after.contains("notify") && !after.contains("hooks.state"), "{after}");
        assert!(after.contains("model = \"o3\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_new_file_has_the_mode_of_the_old_one_from_its_first_moment() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = folder("staging");
        let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        let target = dir.join("config.toml");
        std::fs::write(&target, "token = \"x\"\n").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
        let staging = dir.join("config.toml.cursio-new");
        // Looked at while it is still empty: nothing is written to it yet, so this is its mode for all the time that it has text.
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(file.metadata().unwrap().len(), 0);
        assert_eq!(mode_of(&staging), 0o600, "the file that is to take a mode-600 one's place is readable by others at first");
        drop(file);
        // What a crash left, at a mode that is wider, is not written into as it is.
        std::fs::write(&staging, "left").unwrap();
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o644)).unwrap();
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(mode_of(&staging), 0o600);
        assert_eq!(file.metadata().unwrap().len(), 0, "what a crash left is not kept");
        drop(file);
        // The mode is the old file's own and not what the mask of the process lets through: 664 stays 664.
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o664)).unwrap();
        let file = staging_file(&staging, &target).unwrap();
        assert_eq!(mode_of(&staging), 0o664);
        drop(file);
        // With no old file there is nothing to keep, and the file is made as any is.
        let fresh = staging_file(&dir.join("new.cursio-new"), &dir.join("new")).unwrap();
        assert_eq!(fresh.metadata().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_is_kept_beside_the_new_one_and_a_link_is_followed() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let dir = folder("files");
        // A new file: nothing to keep.
        let fresh = dir.join("fresh/settings.json");
        let wrote = rewrite(&fresh, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert_eq!(wrote, Wrote::Changed { backup: None });
        assert!(std::fs::read_to_string(&fresh).unwrap().contains("UserPromptSubmit"));
        // Again: nothing is written, and nothing is kept.
        let before = std::fs::metadata(&fresh).unwrap().modified().unwrap();
        let wrote = rewrite(&fresh, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert_eq!(wrote, Wrote::Nothing);
        assert_eq!(std::fs::metadata(&fresh).unwrap().modified().unwrap(), before);
        assert!(!backup_path(&fresh).exists());

        // A file that was there is kept as it was, and its permissions stay.
        let mine = dir.join("settings.json");
        std::fs::write(&mine, "{\"model\": \"opus\"}\n").unwrap();
        std::fs::set_permissions(&mine, std::fs::Permissions::from_mode(0o600)).unwrap();
        let wrote = rewrite(&mine, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        // (Where the folder is, as the system spells it.)
        let spelled = mine.canonicalize().unwrap();
        assert_eq!(wrote, Wrote::Changed { backup: Some(backup_path(&spelled)) });
        assert_eq!(std::fs::read_to_string(backup_path(&mine)).unwrap(), "{\"model\": \"opus\"}\n");
        assert_eq!(std::fs::metadata(&mine).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(std::fs::read_to_string(&mine).unwrap().contains("\"model\": \"opus\""));
        // No staging file is left behind.
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(".cursio-new"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");

        // A link (a dotfiles repository) stays a link: the file it points at changes.
        let real = dir.join("dotfiles/settings.json");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "{}").unwrap();
        let link = dir.join("linked.json");
        symlink(&real, &link).unwrap();
        rewrite(&link, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains("hooks"));
        assert_eq!(std::fs::read_to_string(backup_path(&real)).unwrap(), "{}");

        // A file that cannot be understood is not touched, and not kept.
        let broken = dir.join("broken.json");
        std::fs::write(&broken, "{ nope").unwrap();
        let error = rewrite(&broken, |text| claude_add(text).map(|done| done.map(|(text, _)| text))).unwrap_err();
        assert!(error.contains("broken.json") && error.contains("not valid JSON"), "{error}");
        assert_eq!(std::fs::read_to_string(&broken).unwrap(), "{ nope");
        assert!(!backup_path(&broken).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- Gemini CLI, Cursor Agent and Grok ---------------------------------------------

    #[test]
    fn gemini_has_entries_that_match_everything_and_the_rest_of_its_settings_stay() {
        let before = r#"{"ui": {"theme": "dark"}, "hooks": {"AfterAgent": [{"matcher": "*", "hooks": [{"name": "mine", "type": "command", "command": "./log.sh"}]}]}}"#;
        let (after, added) = gemini_add(Some(before)).unwrap().unwrap();
        assert_eq!(added, GEMINI_EVENTS);
        let value: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(value["ui"]["theme"], "dark");
        let after_agent = value["hooks"]["AfterAgent"].as_array().unwrap();
        assert_eq!(after_agent.len(), 2, "his entry is kept, and ours is beside it");
        assert_eq!(after_agent[0]["hooks"][0]["name"], "mine");
        assert_eq!(after_agent[1]["matcher"], "*");
        assert_eq!(after_agent[1]["hooks"][0]["name"], "cursio");
        // Not added twice.
        assert!(gemini_add(Some(&after)).unwrap().is_none());
        assert_eq!(gemini_has(Some(&after)).unwrap().len(), GEMINI_EVENTS.len());
        // Taken out, his are left.
        let (gone, removed) = gemini_remove(Some(&after)).unwrap().unwrap();
        assert_eq!(removed.len(), GEMINI_EVENTS.len());
        let value: Value = serde_json::from_str(&gone).unwrap();
        assert_eq!(value["hooks"]["AfterAgent"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"].as_object().unwrap().len(), 1, "the lists that were only ours are gone");
        assert_eq!(value["ui"]["theme"], "dark");
        assert!(gemini_remove(Some(&gone)).unwrap().is_none());
    }

    #[test]
    fn cursor_gets_its_hooks_as_they_are_listed_and_the_version_of_the_file() {
        let (text, added) = cursor_add(None).unwrap().unwrap();
        assert_eq!(added, CURSOR_EVENTS);
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["hooks"]["stop"][0]["command"], crate::hooks::run_for("cursor"));
        // What is his stays where it was, whatever the version he gave.
        let before = r#"{"version": 2, "hooks": {"stop": [{"command": "./audit.sh", "loop_limit": 3}], "preToolUse": [{"command": "./guard.sh"}]}}"#;
        let (after, _) = cursor_add(Some(before)).unwrap().unwrap();
        let value: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(value["version"], 2);
        let stop = value["hooks"]["stop"].as_array().unwrap();
        assert_eq!((stop.len(), stop[0]["command"].as_str(), stop[0]["loop_limit"].as_u64()), (2, Some("./audit.sh"), Some(3)));
        assert_eq!(value["hooks"]["preToolUse"].as_array().unwrap().len(), 1, "what Cursio does not listen to is not touched");
        assert!(cursor_add(Some(&after)).unwrap().is_none(), "not added twice");
        assert_eq!(cursor_has(Some(&after)).unwrap().len(), CURSOR_EVENTS.len());
        // Taken out, his are left.
        let (gone, removed) = cursor_remove(Some(&after)).unwrap().unwrap();
        assert_eq!(removed.len(), CURSOR_EVENTS.len());
        let value: Value = serde_json::from_str(&gone).unwrap();
        assert_eq!(value["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(value["hooks"].as_object().unwrap().len(), 2, "his two events, and no more");
        assert!(cursor_remove(Some(&gone)).unwrap().is_none());
        // What cannot be understood is not touched.
        assert!(cursor_add(Some(r#"{"hooks": []}"#)).unwrap_err().contains("not an object"));
        assert!(cursor_add(Some(r#"{"hooks": {"stop": {}}}"#)).unwrap_err().contains("not a list"));
        assert!(cursor_add(Some("[1]")).is_err());
    }

    #[test]
    fn grok_has_a_file_of_cursios_own() {
        let (text, added) = grok_add(None).unwrap().unwrap();
        assert_eq!(added, GROK_EVENTS);
        assert_eq!(grok_has(Some(&text)).unwrap().len(), GROK_EVENTS.len());
        assert!(grok_add(Some(&text)).unwrap().is_none());
        let (gone, _) = grok_remove(Some(&text)).unwrap().unwrap();
        assert!(parse_json(Some(&gone)).unwrap().is_empty());
    }

    #[test]
    fn how_gemini_cursor_and_grok_stand_is_told_without_changing_anything() {
        type Adding = fn(Option<&str>) -> Result<Option<(String, Vec<&'static str>)>, String>;
        let cases: [(&str, &[&str], Adding); 3] = [
            ("gemini", &["settings.json"], gemini_add),
            ("cursor", &["hooks.json"], cursor_add),
            ("grok", &["hooks", "cursio.json"], grok_add),
        ];
        for (agent, parts, add) in cases {
            let dir = folder(agent);
            let path = parts.iter().fold(dir.clone(), |path, part| path.join(part));
            assert_eq!(hooked_in(agent, &dir.join("nowhere")).0, Hooked::NotHere, "{agent}");
            assert_eq!(hooked_in(agent, &dir).0, Hooked::No, "{agent}: a folder and no file");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let (text, added) = add(None).unwrap().unwrap();
            std::fs::write(&path, &text).unwrap();
            assert_eq!(hooked_in(agent, &dir).0, Hooked::Yes, "{agent}");
            let mut value: Value = serde_json::from_str(&text).unwrap();
            value["hooks"].as_object_mut().unwrap().shift_remove(added[0]);
            std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
            assert_eq!(hooked_in(agent, &dir).0, Hooked::Partly(added.len() - 1, added.len()), "{agent}");
            std::fs::write(&path, "{ not json").unwrap();
            let (state, place) = hooked_in(agent, &dir);
            assert!(matches!(&state, Hooked::Unreadable(problem) if problem.contains("not valid JSON")), "{agent}: {state:?}");
            assert!(place.ends_with(parts.last().unwrap()), "{place}");
            // Looking left it as it was.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json", "{agent}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_verbs_set_the_three_up_and_take_them_out_in_a_folder_of_their_own() {
        let dir = folder("verbs3");
        let gemini = dir.join("gemini").join("settings.json");
        let cursor = dir.join("cursor").join("hooks.json");
        let grok = dir.join("grok").join("hooks").join("cursio.json");
        // The files he has are kept as they were beside the new ones.
        std::fs::create_dir_all(gemini.parent().unwrap()).unwrap();
        std::fs::write(&gemini, "{\n  \"ui\": {\"theme\": \"dark\"}\n}\n").unwrap();
        for (verb, dry) in [("install", true), ("status", false), ("install", false), ("status", false)] {
            for told in [gemini_command_at(&gemini, verb, dry), cursor_command_at(&cursor, verb, dry), grok_command_at(&grok, verb, dry)] {
                assert!(told.1.is_none(), "{verb}: {:?}", told.1);
                assert_eq!(told.0.len(), 1);
                assert!(!told.0[0].is_empty());
            }
            if dry {
                assert!(!cursor.exists() && !grok.exists(), "a dry run writes nothing");
            }
        }
        assert!(cursor.exists() && grok.exists());
        assert_eq!(gemini_command_at(&gemini, "status", false).0[0].split(' ').next(), Some("installed"));
        assert!(backup_path(&gemini).exists(), "the file as it was is kept");
        assert!(std::fs::read_to_string(backup_path(&gemini)).unwrap().contains("dark"));
        assert!(gemini_command_at(&gemini, "install", false).0[0].contains("already has"), "the second time is no change");
        // Taken out: his own settings stay, the file of Grok that was only ours goes.
        for told in [gemini_command_at(&gemini, "uninstall", false), cursor_command_at(&cursor, "uninstall", false), grok_command_at(&grok, "uninstall", false)] {
            assert!(told.1.is_none() && told.0[0].starts_with("took Cursio's hooks out of"), "{told:?}");
        }
        assert!(!grok.exists(), "Cursio's file is gone with what was in it");
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&gemini).unwrap()).unwrap();
        assert_eq!(kept["ui"]["theme"], "dark");
        assert!(kept.get("hooks").is_none());
        // What cannot be read is left alone, and it is said.
        std::fs::write(&cursor, "{ not json").unwrap();
        let told = cursor_command_at(&cursor, "install", false);
        assert!(told.1.is_some_and(|problem| problem.contains("not valid JSON")));
        assert_eq!(std::fs::read_to_string(&cursor).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grok_keeps_the_file_when_it_has_hooks_that_are_not_cursios() {
        let dir = folder("grokmine");
        let path = dir.join("cursio.json");
        std::fs::write(&path, r#"{"hooks": {"PreToolUse": [{"hooks": [{"type": "command", "command": "./mine.sh"}]}]}}"#).unwrap();
        assert!(grok_command_at(&path, "install", false).1.is_none());
        assert!(grok_command_at(&path, "uninstall", false).1.is_none());
        let kept = std::fs::read_to_string(&path).unwrap();
        assert!(kept.contains("mine.sh") && !kept.contains("CURSIO_BIN"), "{kept}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- dsh -----------------------------------------------------------------------------

    const DSH_THEIRS: &str = "# my patches\n- insert:\n    - id: mine\n      name: ./mine.mjs\n\n# and this\n- remove: [other]\n";

    #[test]
    fn dsh_gets_a_plugin_and_a_block_in_its_patch_file_and_loses_both_again() {
        let dir = folder("dsh-cycle");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        let (lines, problem) = dsh_command_in(&dir, "status", false);
        assert!(problem.is_none() && lines[0].starts_with("no plugin in "), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::No);

        // A dry run says what would be done to each of the two, and does nothing.
        let (lines, problem) = dsh_command_in(&dir, "install", true);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("would change ") && lines[0].contains("cursio-status.mjs"), "{lines:?}");
        assert!(lines[1].starts_with("would change ") && lines[1].contains("cordis.patch.yml: 7 lines become 13"), "{lines:?}");
        assert_eq!(lines.len(), 2, "nothing to count from next start: nothing was written");
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(!plugin.exists());

        // It goes in: the plugin whole, and the patch file as it was with a block after it; his file is kept beside.
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("put Cursio's plugin in ") && lines[0].ends_with("(a new file)"), "{lines:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].contains("it is kept in"), "{lines:?}");
        assert!(lines[2].contains("next start"), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        let patched = read(&patch);
        assert!(patched.starts_with(DSH_THEIRS), "what he wrote is kept to the byte: {patched}");
        assert!(patched.contains("- id: cursio-status") && patched.contains("name: ./cursio-status.mjs"), "{patched}");
        assert_eq!(read(&backup_path(&patch)), DSH_THEIRS);
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("installed in "));

        // Again: nothing is changed.
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].ends_with("has Cursio's plugin already") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(lines.len(), 2);
        assert_eq!(read(&patch), patched);

        // A dry uninstall leaves both; the real one gives him his file back as it was.
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].starts_with("would change ") && lines[1].starts_with("would remove "), "{lines:?}");
        assert!(plugin.exists() && read(&patch) == patched);
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("took Cursio's plugin out of ") && lines[1].contains("the file is gone"), "{lines:?}");
        assert_eq!(read(&patch), DSH_THEIRS, "the file is as he had it");
        assert!(!plugin.exists());
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].ends_with("has none of Cursio's plugin") && lines[1].contains("no file"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- Claude Code's limits ---------------------------------------------------------------
    //
    // (All of these are about copies of a settings file in a folder of their own: not the settings of anybody.)

    const CURSIO: &str = "/Applications/Cursio.app/Contents/MacOS/cursio";
    const OURS: &str = "/Applications/Cursio.app/Contents/MacOS/cursio statusline";

    /// A copy of a settings file for Claude Code (none, if no text), and where the status line of the user's is set aside.
    fn claude_copy(name: &str, text: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
        let dir = folder(name);
        let settings = dir.join("claude/settings.json");
        if let Some(text) = text {
            std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
            std::fs::write(&settings, text).unwrap();
        }
        let original = dir.join("cursio/usage").join(limits::ORIGINAL_FILE);
        (dir, settings, original)
    }

    fn put(settings: &Path, original: &Path, verb: &str) -> Told {
        usage_command_at(settings, original, CURSIO, verb, false)
    }

    fn keys(value: &Value) -> Vec<&str> {
        value.as_object().unwrap().keys().map(String::as_str).collect()
    }

    #[test]
    fn the_status_line_of_the_user_is_set_aside_and_put_back_byte_for_byte() {
        use std::os::unix::fs::PermissionsExt as _;
        let before = "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"~/.claude/statusline.sh\",\n    \"padding\": 0\n  },\n  \"permissions\": {\n    \"allow\": [\n      \"Bash(ls:*)\"\n    ]\n  }\n}\n";
        let (dir, settings, original) = claude_copy("usage-own", Some(before));
        let told = put(&settings, &original, "install");
        assert!(told.1.is_none(), "{told:?}");
        assert!(told.0[0].starts_with("set Cursio's status line") && told.0[1].contains("`~/.claude/statusline.sh`"), "{told:?}");
        let value: Value = serde_json::from_str(&read(&settings)).unwrap();
        // What else he set for it stays, and so does everything else, in its place.
        assert_eq!(value["statusLine"], json!({"type": "command", "command": OURS, "padding": 0}));
        assert_eq!(value["permissions"]["allow"][0], "Bash(ls:*)");
        assert_eq!(keys(&value), ["model", "statusLine", "permissions"]);
        // His is set aside as the value it was, for him alone to read.
        let kept: Value = serde_json::from_str(&read(&original)).unwrap();
        assert_eq!(kept, json!({"type": "command", "command": "~/.claude/statusline.sh", "padding": 0}));
        assert_eq!(std::fs::metadata(&original).unwrap().permissions().mode() & 0o777, 0o600);
        // The file as it was is kept beside the new one.
        assert_eq!(read(&backup_path(&settings)), before);
        // Back: the same bytes, and nothing of Cursio's left of it.
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none(), "{told:?}");
        assert!(told.0[0].starts_with("took Cursio's status line out of") && told.0[1].contains("is back as it was"), "{told:?}");
        assert_eq!(read(&settings), before);
        assert!(!original.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_with_no_patch_file_is_given_one_and_it_goes_again_when_nothing_else_is_in_it() {
        let dir = folder("dsh-fresh");
        let patch = dir.join("cordis.patch.yml");
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].ends_with("(a new file)"), "{lines:?}");
        assert_eq!(read(&patch), plugins::dsh::block());
        // Taking it out leaves no file dsh could not start with (an empty one is not a list): the file is gone, and kept.
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].contains("nothing else was in it, so the file is gone"), "{lines:?}");
        assert!(!patch.exists());
        assert_eq!(read(&backup_path(&patch)), plugins::dsh::block());
        // A dry one says so too.
        dsh_command_in(&dir, "install", false);
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].contains("so the file would go"), "{lines:?}");
        assert!(patch.exists());
        // A link is not removed: it is left a list of nothing.
        std::fs::remove_file(&patch).unwrap();
        let real = dir.join("dotfiles/dsh.yml");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, plugins::dsh::block()).unwrap();
        std::os::unix::fs::symlink(&real, &patch).unwrap();
        let (_, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(std::fs::symlink_metadata(&patch).unwrap().file_type().is_symlink());
        assert_eq!(read(&real), "[]\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_no_status_line_of_his_there_is_none_to_set_aside_and_none_is_left_after() {
        let before = "{\n  \"model\": \"opus\"\n}\n";
        let (dir, settings, original) = claude_copy("usage-none", Some(before));
        // One that an earlier install set aside is not run for a status line that is not there.
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        std::fs::write(&original, r#"{"type":"command","command":"./old.sh"}"#).unwrap();
        let told = put(&settings, &original, "install");
        assert!(told.1.is_none() && told.0[1].contains("one short line"), "{told:?}");
        assert!(!original.exists());
        let value: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(value["statusLine"], json!({"type": "command", "command": OURS}));
        assert_eq!(keys(&value), ["model", "statusLine"]);
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0[1].contains("none before it"), "{told:?}");
        assert_eq!(read(&settings), before);
        // No file at all: one is made, and what is in it goes again.
        let (dir2, fresh, original2) = claude_copy("usage-new", None);
        let told = put(&fresh, &original2, "install");
        assert!(told.1.is_none() && told.0[0].ends_with("(a new file)"), "{told:?}");
        assert!(read(&fresh).contains(OURS));
        assert!(put(&fresh, &original2, "uninstall").1.is_none());
        assert_eq!(read(&fresh), "{}\n");
        let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(&dir2));
    }

    #[test]
    fn a_file_in_a_format_of_its_own_comes_back_the_same_in_every_value_and_in_its_order() {
        // Tabs, a CRLF, an odd comma, a key that is a comment of sorts, an escape, a float and a big number.
        let before = "{\t\"//\": \"a note to myself\",\n\"model\":   \"opus\" ,\n\n \"env\": {\"A\": \"caf\\u00e9\", \"N\": 1.50, \"BIG\": 12345678901},\r\n\"statusLine\":{\"type\":\"command\",\"command\":\"bash -c 'echo hi'\"}   }";
        let (dir, settings, original) = claude_copy("usage-odd", Some(before));
        assert!(put(&settings, &original, "install").1.is_none());
        assert!(read(&original).contains("bash -c 'echo hi'"));
        let between: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(between["statusLine"]["command"], OURS);
        assert_eq!(keys(&between), ["//", "model", "env", "statusLine"]);
        assert!(put(&settings, &original, "uninstall").1.is_none());
        let after: Value = serde_json::from_str(&read(&settings)).unwrap();
        assert_eq!(after, serde_json::from_str::<Value>(before).unwrap());
        assert_eq!(keys(&after), ["//", "model", "env", "statusLine"]);
        // (What is kept beside it is the file as it was before the last change: the one with Cursio's in it.)
        assert!(read(&backup_path(&settings)).contains(OURS));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_leaves_a_patch_file_it_cannot_add_to_and_a_plugin_that_is_not_cursios_alone() {
        let dir = folder("dsh-odd");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // Not a list: nothing is written, not even the plugin, and what to do is said.
        std::fs::write(&patch, "insert: []\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.as_deref().is_some_and(|problem| problem.contains("cordis.patch.yml") && problem.contains("cursio hooks dsh")), "{problem:?}");
        assert!(!plugin.exists());
        assert_eq!(read(&patch), "insert: []\n");
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::No), "no block, no plugin: not yet");
        // Somebody else's plugin of that name: neither file is touched.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        std::fs::write(&plugin, "export const name = 'mine'\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.is_some_and(|problem| problem.contains("somebody else's")));
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::Unreadable(why) if why.contains("somebody else's")));
        assert!(dsh_command_in(&dir, "status", false).1.is_some());
        // Uninstalling leaves it where it is, and says so, though the block (there is none here) goes.
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none() && lines[1].contains("somebody else's file"), "{lines:?}");
        assert_eq!(read(&plugin), "export const name = 'mine'\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_that_cannot_be_understood_are_not_touched_by_any_verb() {
        for before in ["// my settings\n{\n  \"model\": \"opus\"\n}\n", "/* c */ {}", "{ \"model\": \"opus\", }", "[1, 2]"] {
            let (dir, settings, original) = claude_copy("usage-broken", Some(before));
            for verb in ["install", "uninstall", "status"] {
                let told = put(&settings, &original, verb);
                let said = told.1.unwrap_or_default();
                assert!(told.0.is_empty() && said.contains("settings.json") && (said.contains("not valid JSON") || said.contains("not a JSON object")), "{verb}: {said}");
                assert_eq!(read(&settings), before);
            }
            assert!(!original.exists() && !backup_path(&settings).exists(), "{before}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_status_line_that_is_not_a_command_is_left_as_it_is() {
        for before in [
            r#"{"statusLine": "echo hi"}"#,
            r#"{"statusLine": {"type": "static", "text": "hi"}}"#,
            r#"{"statusLine": {"type": "command"}}"#,
            r#"{"statusLine": {"type": "command", "command": "  "}}"#,
            r#"{"statusLine": null}"#,
        ] {
            let (dir, settings, original) = claude_copy("usage-static", Some(before));
            let told = put(&settings, &original, "install");
            let said = told.1.clone().unwrap_or_default();
            assert!(told.0.is_empty() && said.contains("not a command") && said.contains("left as it is"), "{before}: {told:?}");
            assert_eq!(read(&settings), before);
            assert!(!original.exists() && !backup_path(&settings).exists(), "{before}");
            assert!(put(&settings, &original, "status").0[0].contains("is your own"), "{before}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn installing_twice_changes_nothing_and_what_was_set_aside_stays_the_users() {
        let before = r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#;
        let (dir, settings, original) = claude_copy("usage-twice", Some(before));
        assert!(put(&settings, &original, "install").1.is_none());
        let (once, kept) = (read(&settings), read(&original));
        let again = put(&settings, &original, "install");
        assert!(again.1.is_none() && again.0.len() == 1 && again.0[0].contains("already has Cursio's status line"), "{again:?}");
        assert_eq!(read(&settings), once);
        assert_eq!(read(&original), kept);
        assert!(kept.contains("./mine.sh") && !kept.contains("statusline"), "{kept}");
        // And one uninstall brings his back, however many installs there were.
        assert!(put(&settings, &original, "uninstall").1.is_none());
        assert_eq!(serde_json::from_str::<Value>(&read(&settings)).unwrap(), serde_json::from_str::<Value>(before).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_that_is_half_set_up_is_said_and_finished() {
        let dir = folder("dsh-half");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // The block with no plugin (somebody removed the file): dsh would not start, which is what to fix.
        std::fs::write(&patch, plugins::dsh::add(Some(DSH_THEIRS)).unwrap().unwrap()).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("only half of it is there"));
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none() && lines[0].starts_with("put Cursio's plugin in ") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        // An older Cursio's plugin is brought up to date.
        std::fs::write(&plugin, "// cursio-extension: dsh 0\nold\n").unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Old);
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].starts_with("put Cursio's plugin in "), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        // The plugin with no block.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        // No home at all is not given one by looking.
        let nowhere = dir.join("none");
        assert_eq!(dsh_hooked_in(&nowhere).0, Hooked::NotHere);
        assert!(!nowhere.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_says_which_status_line_is_in_place() {
        let (dir, settings, original) = claude_copy("usage-status", None);
        let told = put(&settings, &original, "status");
        assert!(told.1.is_none() && told.0[0].starts_with("no status line in"), "{told:?}");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"statusLine": {"type": "command", "command": "~/s.sh"}}"#).unwrap();
        let told = put(&settings, &original, "status");
        assert!(told.0[0].contains("is your own (`~/s.sh`)") && told.0[0].contains("does not show"), "{told:?}");
        assert!(!original.exists(), "asking changes nothing");
        assert!(put(&settings, &original, "install").1.is_none());
        let told = put(&settings, &original, "status");
        assert!(
            told.0[0].contains("Cursio's status line is in") && told.0[0].contains("shows Claude Code's limits") && told.0[0].contains("yours runs inside it: `~/s.sh`"),
            "{told:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dry_run_changes_nothing_and_sets_nothing_aside() {
        let before = r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#;
        let (dir, settings, original) = claude_copy("usage-dry", Some(before));
        let told = usage_command_at(&settings, &original, CURSIO, "install", true);
        assert!(told.1.is_none() && told.0[0].starts_with("would change"), "{told:?}");
        assert_eq!(read(&settings), before);
        assert!(!original.exists() && !backup_path(&settings).exists());
        assert!(put(&settings, &original, "install").1.is_none());
        let (after, kept) = (read(&settings), read(&original));
        let told = usage_command_at(&settings, &original, CURSIO, "uninstall", true);
        assert!(told.1.is_none() && told.0[0].starts_with("would change"), "{told:?}");
        assert_eq!(read(&settings), after);
        assert_eq!(read(&original), kept, "what was set aside is still there");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cursios_status_line_with_nothing_set_aside_is_taken_out_and_the_rest_stays() {
        let before = format!("{{\n  \"model\": \"opus\",\n  \"statusLine\": {{\n    \"type\": \"command\",\n    \"command\": \"{OURS}\"\n  }},\n  \"env\": {{}}\n}}\n");
        let (dir, settings, original) = claude_copy("usage-bare", Some(&before));
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0[1].contains("none before it"), "{told:?}");
        assert_eq!(read(&settings), "{\n  \"model\": \"opus\",\n  \"env\": {}\n}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_status_line_he_has_put_there_since_is_left_and_what_was_set_aside_goes() {
        let (dir, settings, original) = claude_copy("usage-since", Some(r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#));
        assert!(put(&settings, &original, "install").1.is_none());
        let newer = r#"{"statusLine": {"type": "command", "command": "./newer.sh"}}"#;
        std::fs::write(&settings, newer).unwrap();
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_none() && told.0.len() == 1 && told.0[0].ends_with("has no status line of Cursio's"), "{told:?}");
        assert_eq!(read(&settings), newer);
        assert!(!original.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_status_line_that_was_set_aside_and_cannot_be_read_is_not_thrown_away() {
        let (dir, settings, original) = claude_copy("usage-lost", Some(r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#));
        assert!(put(&settings, &original, "install").1.is_none());
        std::fs::write(&original, "{ not json").unwrap();
        let installed = read(&settings);
        let told = put(&settings, &original, "uninstall");
        assert!(told.1.is_some_and(|problem| problem.contains("cannot put your status line back")));
        assert_eq!(read(&settings), installed);
        assert_eq!(read(&original), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_is_not_called_cursio_is_not_made_a_status_line() {
        let (dir, settings, original) = claude_copy("usage-name", Some("{}"));
        let told = usage_command_at(&settings, &original, "/work/target/release/deps/cursio-585a734bdabb9712", "install", false);
        assert!(told.1.is_some_and(|problem| problem.contains("called cursio")));
        assert_eq!(read(&settings), "{}");
        assert!(!original.exists());
        // A path that has to be quoted is, and is still known for Cursio's.
        assert_eq!(statusline_for(CURSIO), OURS);
        let spaced = statusline_for("/Users/me/My Apps/cursio");
        assert_eq!(spaced, "'/Users/me/My Apps/cursio' statusline");
        assert!(limits::is_ours(&spaced));
        let apostrophe = statusline_for("/Users/o'neil/cursio");
        assert_eq!(apostrophe, r"'/Users/o'\''neil/cursio' statusline");
        assert!(limits::is_ours(&apostrophe));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn how_the_limits_stand_is_told_in_a_line_and_changes_nothing() {
        let (dir, settings, original) = claude_copy("usage-look", None);
        let line = usage_look_at;
        assert!(line(&settings).starts_with("claude-limits\toff\t"), "no file is no status line");
        assert!(!usage_on_at(&settings));
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"statusLine": {"type": "command", "command": "~/s.sh"}}"#).unwrap();
        assert!(line(&settings).starts_with("claude-limits\town\t"));
        assert!(!usage_on_at(&settings));
        assert!(put(&settings, &original, "install").1.is_none());
        assert!(line(&settings).starts_with("claude-limits\ton\t"));
        assert!(usage_on_at(&settings));
        std::fs::write(&settings, "{ not json\n\t").unwrap();
        let trouble = line(&settings);
        assert!(trouble.starts_with("claude-limits\ttrouble ") && trouble.ends_with('\n'), "{trouble:?}");
        assert_eq!(trouble.trim_end().split('\t').count(), 3, "a line of three, whatever the trouble: {trouble:?}");
        assert!(!usage_on_at(&settings));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_limits_are_asked_for_by_name_and_only_for_claude() {
        let words = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        // Each of these is refused before anything is read.
        for args in [
            words(&["--usage"]),
            words(&["codex", "--usage"]),
            words(&["claude", "--usage", "--no-trust"]),
            words(&["claude", "grok", "--usage"]),
            words(&["--usage", "--bogus", "claude"]),
        ] {
            for verb in ["install", "uninstall", "status"] {
                assert_eq!(command(verb, &args), 2, "{verb} {args:?}");
            }
        }
    }
}
