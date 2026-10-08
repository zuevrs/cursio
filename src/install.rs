//! Putting Cursio's hooks into the settings of Claude Code and Codex, and taking
//! them out again (and its extensions into pi and OpenCode: see `plugins`).
//!
//! Those are files that people have written by hand and keep, so this is
//! careful: nothing is changed that is not Cursio's, an entry that is already
//! there is not added again, what cannot be read is left alone and said so,
//! the file as it was is kept beside it, and a file that is a link to
//! somewhere (a dotfiles repository) is written where it points.

use crate::codex_hooks;
use crate::hooks::{CLAUDE_EVENTS, CODEX_EVENTS, RUN_CLAUDE};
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

/// The settings with Cursio's hook in them for each of the events, and which
/// events it was added to. `None` when it was in all of them already.
pub(crate) fn hooks_add(
    text: Option<&str>,
    agent: &str,
    events: &[&'static str],
    hook: &Value,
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
        if entries.iter().any(|entry| has_ours(entry, agent)) {
            continue;
        }
        entries.push(json!({ "hooks": [hook] }));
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
    json!({ "type": "command", "command": RUN_CLAUDE })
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
    std::fs::write(&staging, after).map_err(io)?;
    if let Ok(metadata) = std::fs::metadata(&target) {
        let _ = std::fs::set_permissions(&staging, metadata.permissions());
    }
    if let Err(error) = std::fs::rename(&staging, &target) {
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

/// `cursio hooks install|uninstall|status [claude|codex|pi|opencode]`. Without
/// an agent named, the ones that are installed on this computer.
pub fn command(verb: &str, args: &[String]) -> i32 {
    let which = args.iter().find(|arg| !arg.starts_with('-')).map(String::as_str);
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    let (dry, trust) = (flag("--dry-run"), !flag("--no-trust"));
    let known = |arg: &str| arg == "--dry-run" || (arg == "--no-trust" && verb == "install");
    // omp is not in the usage: it has nothing to be given, which is said if it is named.
    let understood = which.is_none_or(|word| matches!(word, "claude" | "codex" | "omp") || plugins::Which::from_word(word).is_some());
    if !understood || args.iter().any(|arg| arg.starts_with('-') && !known(arg)) {
        let flags = match verb {
            "status" => "",
            "install" => " [--dry-run] [--no-trust]",
            _ => " [--dry-run]",
        };
        eprintln!("usage: cursio hooks {verb} [claude|codex|pi|opencode]{flags}");
        return 2;
    }
    let mut failed = false;
    for agent in ["claude", "codex"] {
        if which.is_some_and(|wanted| wanted != agent) {
            continue;
        }
        let (name, folder) = match agent {
            "claude" => ("Claude Code", claude_folder()),
            _ => ("Codex", codex_folder()),
        };
        // An agent that was not asked for by name, and is not here, is not
        // given a file to be created.
        if which.is_none() && !folder.exists() {
            println!("{name}: not found ({} does not exist)", shown(&folder));
            continue;
        }
        let (lines, problem) = match agent {
            "claude" => claude_command(verb, dry),
            _ => codex_command(verb, dry, trust),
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
    match agent {
        "claude" => claude_command(verb, false),
        "codex" => codex_command(verb, false, true),
        other => match plugins::Which::from_word(other) {
            Some(which) => plugins::command(verb, which, false),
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

/// What the verb comes to for Claude Code: its settings are one file.
fn claude_command(verb: &str, dry: bool) -> Told {
    let path = claude_path();
    let done = match verb {
        "status" => status_claude(&path),
        "install" => change(&path, dry, |text| claude_add(text).map(|done| done.map(|(text, _)| text))),
        _ => change(&path, dry, |text| claude_remove(text).map(|done| done.map(|(text, _)| text))),
    };
    let (did, nothing) = words_of(verb);
    match done {
        Ok(done) => (vec![done.says(&path, did, nothing)], None),
        Err(problem) => (Vec::new(), Some(problem)),
    }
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
    match verb {
        "status" => match status_codex(&hooks, &config) {
            Ok(text) => (vec![text], None),
            Err(problem) => (Vec::new(), Some(problem)),
        },
        "install" => codex_install(&hooks, &config, dry, trust),
        _ => codex_uninstall(&hooks, &config, dry),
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
    hooked_in(agent, &if agent == "claude" { claude_folder() } else { codex_folder() })
}

fn hooked_in(agent: &str, folder: &Path) -> (Hooked, String) {
    if agent == "claude" {
        let path = folder.join("settings.json");
        let place = shown(&path);
        if !folder.exists() {
            return (Hooked::NotHere, place);
        }
        let text = match read_for_status(&path) {
            Ok(text) => text,
            Err(problem) => return (Hooked::Unreadable(problem), place),
        };
        let state = match claude_has(text.as_deref()) {
            Err(problem) => Hooked::Unreadable(format!("{place} {problem}")),
            Ok(have) if have.is_empty() => Hooked::No,
            Ok(have) if have.len() == CLAUDE_EVENTS.len() => Hooked::Yes,
            Ok(have) => Hooked::Partly(have.len(), CLAUDE_EVENTS.len()),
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

fn status_claude(path: &Path) -> Result<Done, String> {
    let text = read_for_status(path)?;
    let have = claude_has(text.as_deref()).map_err(|problem| format!("{} {problem}", path.display()))?;
    Ok(Done::Told(match have.len() {
        0 => format!("no hooks in {}", shown(path)),
        n if n == CLAUDE_EVENTS.len() => format!("installed in {}", shown(path)),
        _ => format!("only some hooks in {} ({}); `cursio hooks install claude` adds the rest", shown(path), have.join(", ")),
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
            {"type": "command", "command": RUN_CLAUDE},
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
}
