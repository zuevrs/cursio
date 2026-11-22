//! Cursio's own tools for the agent of a chat: `cursio mcp`, named in the requests that begin a session or go back to one.
//!
//! The protocol lets the client list tool servers in `session/new`, `session/load` and `session/resume`, and every agent has to
//! take the kind that is a program it starts and speaks to over its input and output (`mcpCapabilities` is for the others).
//! `cursio mcp` is such a program already, for the agents that are given it in a file of their own; here it is given through
//! the session itself, for this chat alone, so that nothing is written in any agent's files.

use std::cell::RefCell;
#[cfg(test)]
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::*;
use crate::config::ChatTools;

/// Individual tool group within a granular `ToolScope`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeGroup {
    Panes,
    Browser,
    Git,
    Screen,
    Publish,
    Plugins,
}

impl ScopeGroup {
    /// The `cursio mcp` command-line flag for this group.
    pub fn flag(self) -> &'static str {
        match self {
            ScopeGroup::Panes => "--panes",
            ScopeGroup::Browser => "--browser",
            ScopeGroup::Git => "--git",
            ScopeGroup::Screen => "--screen",
            ScopeGroup::Publish => "--publish",
            ScopeGroup::Plugins => "--plugins",
        }
    }
}

/// Granular tool scope for `cursio acp --tools` and `cursio mcp`.
///
/// Supports single levels (`none`, `read`, `panes`, `browser`, `git`, `all`) as well as comma-separated
/// combinations (such as `read,browser,git`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolScope {
    pub read: bool,
    pub all: bool,
    pub groups: Vec<ScopeGroup>,
    legacy: Option<ChatTools>,
}

impl ToolScope {
    /// No tools (`none`).
    pub fn none() -> Self {
        Self::from_chat_tools(ChatTools::None)
    }

    /// Converts a legacy `ChatTools` level into a `ToolScope`.
    pub fn from_chat_tools(level: ChatTools) -> Self {
        match level {
            ChatTools::None => Self { read: false, all: false, groups: Vec::new(), legacy: Some(ChatTools::None) },
            ChatTools::Read => Self {
                read: true,
                all: false,
                groups: vec![ScopeGroup::Panes, ScopeGroup::Browser, ScopeGroup::Git],
                legacy: Some(ChatTools::Read),
            },
            ChatTools::Panes => Self {
                read: false,
                all: false,
                groups: vec![ScopeGroup::Panes, ScopeGroup::Browser, ScopeGroup::Git],
                legacy: Some(ChatTools::Panes),
            },
            ChatTools::All => Self {
                read: false,
                all: true,
                groups: vec![
                    ScopeGroup::Panes,
                    ScopeGroup::Browser,
                    ScopeGroup::Git,
                    ScopeGroup::Screen,
                    ScopeGroup::Publish,
                    ScopeGroup::Plugins,
                ],
                legacy: Some(ChatTools::All),
            },
        }
    }

    /// Parses a single or comma-separated tool scope string (`none`, `read`, `panes`, `browser`, `git`, `all`,
    /// or combinations like `read,browser,git`).
    pub fn parse(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err("`--tools` wants a scope (none, read, panes, browser, git, all)".to_string());
        }
        if !trimmed.contains(',')
            && let Some(level) = ChatTools::parse(trimmed)
        {
            return Ok(Self::from_chat_tools(level));
        }
        let mut read = false;
        let mut all = false;
        let mut saw_none = false;
        let mut chosen = BTreeSet::new();
        for part in trimmed.split(',') {
            let word = part.trim().to_ascii_lowercase();
            match word.as_str() {
                "none" | "off" => saw_none = true,
                "read" | "read-only" => read = true,
                "panes" => {
                    chosen.insert(ScopeGroup::Panes);
                }
                "browser" => {
                    chosen.insert(ScopeGroup::Browser);
                }
                "git" | "project" => {
                    chosen.insert(ScopeGroup::Git);
                }
                "screen" => {
                    chosen.insert(ScopeGroup::Screen);
                }
                "publish" => {
                    chosen.insert(ScopeGroup::Publish);
                }
                "plugins" => {
                    chosen.insert(ScopeGroup::Plugins);
                }
                "all" => all = true,
                _ => {
                    return Err(format!("`{spec}` is not one of none, read, panes, all (or browser, git)"));
                }
            }
        }
        if saw_none {
            if read || all || !chosen.is_empty() {
                return Err("`none` cannot be combined with other tool scopes".to_string());
            }
            return Ok(Self::none());
        }
        let groups: Vec<ScopeGroup> = if all {
            vec![
                ScopeGroup::Panes,
                ScopeGroup::Browser,
                ScopeGroup::Git,
                ScopeGroup::Screen,
                ScopeGroup::Publish,
                ScopeGroup::Plugins,
            ]
        } else {
            chosen.into_iter().collect()
        };
        Ok(Self { read, all, groups, legacy: None })
    }

    /// Whether this scope disables `cursio mcp` injection (`none`).
    pub fn is_none(&self) -> bool {
        if let Some(level) = self.legacy {
            return level == ChatTools::None;
        }
        !self.read && !self.all && self.groups.is_empty()
    }

    /// Maps this scope to the closest `ChatTools` level for backwards compatibility.
    pub fn to_chat_tools(&self) -> ChatTools {
        if let Some(level) = self.legacy {
            return level;
        }
        if self.is_none() {
            ChatTools::None
        } else if self.all || self.groups.contains(&ScopeGroup::Screen) {
            ChatTools::All
        } else if self.read && self.groups.is_empty() {
            ChatTools::Read
        } else {
            ChatTools::Panes
        }
    }

    /// Returns the arguments passed to `cursio` (`["mcp", ...]`) to serve this scope, or `None` for `none`.
    pub fn serve_args(&self) -> Option<Vec<String>> {
        if let Some(level) = self.legacy {
            let serve = level.serve()?;
            let mut args = vec!["mcp".to_string()];
            args.extend(serve.iter().map(|word| word.to_string()));
            return Some(args);
        }
        if self.is_none() {
            return None;
        }
        let mut args = vec!["mcp".to_string()];
        if self.read {
            args.push("--read-only".to_string());
        }
        if self.all {
            args.push("--all".to_string());
        } else {
            for group in &self.groups {
                args.push(group.flag().to_string());
            }
        }
        Some(args)
    }
}

/// Whether the agent of a chat that is begun with `--tools SPEC` has the tool that reads an earlier Thread of the project (`thread_read`, a tool of the project
/// group of `cursio mcp`). What a scope gives is what `serve_args` says: the words that `cursio mcp` is started with, which that program reads as it reads any
/// of its own. A scope of none, or one that cannot be read, gives no tool at all. The brief of a switch names the tool only where this is so (b627, `fix179` t8).
pub(crate) fn scope_reads_threads(spec: &str) -> bool {
    let Some(args) = ToolScope::parse(spec).ok().and_then(|scope| scope.serve_args()) else {
        return false;
    };
    // The first word is `mcp`; the rest is what `cursio mcp` takes.
    args.get(1..).and_then(|flags| crate::mcp::Options::parse(flags).ok()).is_some_and(|options| options.groups.contains(&crate::mcp::Group::Project))
}

thread_local! {
    static LAST_PARSED_SCOPE: RefCell<Option<ToolScope>> = const { RefCell::new(None) };
    static LAST_SKIPPED_MCP_NOTES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LAST_THREAD_TOOLS_ENV: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

pub(super) fn remember_parsed_scope(scope: Option<ToolScope>) {
    LAST_PARSED_SCOPE.with(|slot| {
        *slot.borrow_mut() = scope;
    });
}

pub(super) fn remember_skipped_mcp_notes(notes: Vec<String>) {
    LAST_SKIPPED_MCP_NOTES.with(|slot| {
        *slot.borrow_mut() = notes;
    });
}

pub(super) fn take_skipped_mcp_notes() -> Vec<String> {
    LAST_SKIPPED_MCP_NOTES.with(|slot| std::mem::take(&mut *slot.borrow_mut()))
}

pub(super) fn remember_thread_tools_env(level: ChatTools, scope: &ToolScope) {
    let word = level.word().to_string();
    let args = scope.serve_args().unwrap_or_default().join(" ");
    LAST_THREAD_TOOLS_ENV.with(|slot| {
        *slot.borrow_mut() = Some((word, args));
    });
}

pub(super) fn last_thread_tools_env() -> Option<(String, String)> {
    LAST_THREAD_TOOLS_ENV.with(|slot| slot.borrow().clone())
}

pub(super) fn active_scope_for(level: ChatTools) -> ToolScope {
    LAST_PARSED_SCOPE.with(|slot| {
        if let Some(scope) = slot.borrow().as_ref()
            && scope.to_chat_tools() == level
        {
            return scope.clone();
        }
        ToolScope::from_chat_tools(level)
    })
}

/// A tool server that the agent is to start, as the protocol words it (`McpServerStdio`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerSpec {
    pub name: String,
    /// The program, by its whole path: the agent does not look for it.
    pub command: String,
    pub args: Vec<String>,
    /// What the program is started with besides what the agent gives it by itself.
    pub env: Vec<(String, String)>,
}

impl McpServerSpec {
    /// The server as the requests carry it. The variables are a list of `{name, value}` pairs and not an object: an agent that
    /// is given an object does not take the request. `args` and `env` are there even when empty, as the schema wants them. A variable that is named
    /// twice goes once, in the place of its first, with the value of the later: an environment has one value for a name, and ACP has an agent refuse a
    /// server that names one twice, which fails the whole request that begins the session.
    pub fn to_json(&self) -> Value {
        let mut env: Vec<(&String, &String)> = Vec::new();
        for (name, value) in &self.env {
            match env.iter_mut().find(|(seen, _)| *seen == name) {
                Some(slot) => slot.1 = value,
                None => env.push((name, value)),
            }
        }
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": env.iter().map(|(name, value)| json!({"name": name, "value": value})).collect::<Vec<_>>(),
        })
    }
    /// Converts an enabled stdio `library::Server` into an `McpServerSpec`.
    pub fn from_library_server(server: &crate::library::Server) -> Option<McpServerSpec> {
        if !server.enabled || server.command.trim().is_empty() || !server.url.trim().is_empty() {
            return None;
        }
        Some(McpServerSpec {
            name: server.name.clone(),
            command: server.command.clone(),
            args: server.args.clone(),
            env: server.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        })
    }
}

/// What the tool server is told of the world of the chat, when the chat has it: which session server to talk to, which pane the
/// chat is in (so that the tools never work it), and where Cursio keeps what it keeps. An agent often starts a tool server with
/// next to nothing in its environment, so these are said in the request itself. Paths and a number: never a key or a token, and
/// never the environment as it is.
const SERVER_ENV: &[&str] = &[
    "CURSIO_PANE",
    "CURSIO_SOCK",
    "CURSIO_HOME",
    "CURSIO_CONFIG",
    "CURSIO_BROWSER",
    "HOME",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
];

/// Builds the `cursio mcp` `McpServerSpec` for a granular `ToolScope`, or `None` when the scope is `none`.
pub fn server_for_scope(scope: &ToolScope, exe: &Path, env: impl Fn(&str) -> Option<String>) -> Option<McpServerSpec> {
    let args = scope.serve_args()?;
    let env = SERVER_ENV
        .iter()
        .filter_map(|name| env(name).filter(|value| !value.is_empty()).map(|value| (name.to_string(), value)))
        .collect();
    Some(McpServerSpec {
        name: crate::mcp_setup::NAME.to_string(),
        command: exe.to_string_lossy().into_owned(),
        args,
        env,
    })
}

/// The server that gives a level of tools, for the program at `exe` (which is the Cursio that runs the chat, so that the tools
/// are of the same build), with what `env` has of `SERVER_ENV`. None for the level that gives none.
#[cfg(test)]
pub fn server(level: ChatTools, exe: &Path, env: impl Fn(&str) -> Option<String>) -> Option<McpServerSpec> {
    server_for_scope(&ToolScope::from_chat_tools(level), exe, env)
}

/// Checks whether a server command can be found and executed on this computer.
pub fn command_can_start(command: &str, path_var: Option<&str>) -> Result<(), String> {
    let cmd = command.trim();
    if cmd.is_empty() {
        return Err("empty command".into());
    }
    let is_exec = |path: &Path| -> Result<(), String> {
        let meta = std::fs::metadata(path).map_err(|_| format!("{cmd} was not found"))?;
        if !meta.is_file() {
            return Err(format!("{cmd} is not a file"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o111 == 0 {
                return Err(format!("{cmd} is not executable"));
            }
        }
        Ok(())
    };
    // A program is its name, and where programs are run by their ending (Windows: `npx` is `npx.cmd`) its name with one of the endings.
    let files = crate::os_exec::program_names(cmd);
    if crate::os_exec::has_separator(cmd) {
        return if files.iter().any(|file| is_exec(Path::new(file)).is_ok()) { Ok(()) } else { is_exec(Path::new(cmd)) };
    }
    let search = path_var.unwrap_or("/usr/bin:/bin");
    for dir in crate::agents::path_dirs(std::ffi::OsStr::new(search)) {
        if files.iter().any(|file| is_exec(&dir.join(file)).is_ok()) {
            return Ok(());
        }
    }
    Err(format!("{cmd} was not found"))
}

/// The program of a server of the Library by its whole path, which is how the agent is given it (`McpServerSpec::command`): the agent starts the server with an environment of
/// its own and in a folder of its own, where a bare name (`npx`) may be found nowhere, or somewhere else, and a relative path leads elsewhere. A bare name is the file that
/// `command_can_start` finds for it in the folders of `path_var` (`agents::find`, as `agents::on_path` finds one in those of this program: the first of them that has it, by the ending
/// that a program has where programs are run by their ending: `npx.cmd`); a path with a folder in it that is not from the root is made whole with the folder that this program runs in
/// (the session's, which the agent is started in); one that is whole is left as it is. A command that cannot start is left alone: `command_can_start` says why, in its words.
fn whole_command(command: &str, path_var: Option<&str>) -> String {
    let cmd = command.trim();
    if crate::os_exec::has_separator(cmd) {
        let way = Path::new(cmd);
        let from_the_root = way.is_absolute() || way.components().next().is_some_and(|first| matches!(first, std::path::Component::Prefix(_) | std::path::Component::RootDir));
        return match std::env::current_dir() {
            Ok(here) if !from_the_root => {
                // `.` stands for the folder itself and is no part of a way that is made whole.
                let mut whole = here;
                whole.extend(way.components().filter(|part| !matches!(part, std::path::Component::CurDir)));
                whole.to_string_lossy().into_owned()
            }
            _ => cmd.to_string(),
        };
    }
    let dirs = crate::agents::path_dirs(std::ffi::OsStr::new(path_var.unwrap_or("/usr/bin:/bin")));
    crate::agents::find(cmd, &dirs).map_or_else(|| cmd.to_string(), |program| program.to_string_lossy().into_owned())
}

/// Resolves `cursio mcp` followed by the enabled Library MCP servers (`library.rs`), leaving out any server whose command cannot start
/// and returning a quiet note for each one left out; the program of each that is kept goes by its whole path (`whole_command`). Secrets in `env` are never included in the note. What a folder's own files name
/// (`.mcp.json`, `.cursor/mcp.json`) is for the agent to read by itself: none of it is in this list.
pub fn servers_for_session(
    scope: &ToolScope,
    exe: &Path,
    library: &crate::library::Library,
    env: impl Fn(&str) -> Option<String>,
) -> (Vec<McpServerSpec>, Vec<String>) {
    let Some(cursio) = server_for_scope(scope, exe, &env) else {
        return (Vec::new(), Vec::new());
    };
    let path_var = env("PATH");
    let mut seen = BTreeSet::new();
    seen.insert(cursio.name.clone());
    let mut servers = vec![cursio];
    let mut notes = Vec::new();
    for spec in discover_library_mcp(library) {
        if !seen.insert(spec.name.clone()) {
            continue;
        }
        match command_can_start(&spec.command, path_var.as_deref()) {
            Ok(()) => servers.push(McpServerSpec { command: whole_command(&spec.command, path_var.as_deref()), ..spec }),
            Err(why) => notes.push(format!("MCP server {} could not start ({why}) and was left out.", spec.name)),
        }
    }
    (servers, notes)
}

/// The tool servers of a chat that is run here: Cursio's own for the level that was asked (this program, with this chat's world),
/// followed by the enabled Library MCP servers (`library.rs`). The files of the folder the chat works in are the agent's own to read
/// and are not looked at. Where this program cannot find where it is, there are none, and it is said.
pub(super) fn servers_here(level: ChatTools) -> Vec<McpServerSpec> {
    remember_skipped_mcp_notes(Vec::new());
    let scope = active_scope_for(level);
    remember_thread_tools_env(level, &scope);
    if scope.is_none() {
        return Vec::new();
    }
    match std::env::current_exe() {
        Ok(exe) => {
            let library = crate::library::Library::current();
            let (servers, notes) = servers_for_session(&scope, &exe, &library, |name| std::env::var(name).ok());
            remember_skipped_mcp_notes(notes);
            servers
        }
        Err(error) => {
            eprintln!("cursio: acp: no tools for this chat: where is cursio? {}", crate::io_words::why(&error));
            Vec::new()
        }
    }
}

// What reads the MCP files of an agent (the census `discover_native_agent_mcp`, which the tests of the cards' paths use) is not run by any
// Thread: an agent is given Cursio's own server and the Library's, and what the files of a folder name is the agent's to read.
#[cfg(test)]
const MAX_MCP_CONFIG_BYTES: u64 = 16 * 1024 * 1024;

#[cfg(test)]
fn read_bounded_mcp(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_MCP_CONFIG_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
fn strings_from_json(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

#[cfg(test)]
fn env_from_json(value: Option<&Value>) -> Vec<(String, String)> {
    let Some(val) = value else {
        return Vec::new();
    };
    if let Some(obj) = val.as_object() {
        let mut sorted = BTreeMap::new();
        for (k, v) in obj {
            let text = match v {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                _ => None,
            };
            if let Some(text) = text {
                sorted.insert(k.clone(), text);
            }
        }
        return sorted.into_iter().collect();
    }
    if let Some(arr) = val.as_array() {
        let mut pairs = Vec::new();
        for item in arr {
            if let (Some(name), Some(val)) = (
                item.get("name").and_then(Value::as_str),
                item.get("value").and_then(Value::as_str),
            ) {
                pairs.push((name.to_string(), val.to_string()));
            }
        }
        return pairs;
    }
    Vec::new()
}

#[cfg(test)]
fn spec_from_json_entry(name: &str, entry: &Value, opencode: bool) -> Option<McpServerSpec> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return None;
    }
    if entry.get("enabled").and_then(Value::as_bool) == Some(false)
        || entry.get("disabled").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    if ["url", "httpUrl", "serverUrl"].into_iter().any(|k| entry.get(k).and_then(Value::as_str).is_some_and(|u| !u.trim().is_empty())) {
        return None;
    }
    if opencode {
        if entry.get("type").and_then(Value::as_str) == Some("remote") {
            return None;
        }
        let mut words = strings_from_json(entry.get("command")).into_iter();
        let command = words.next()?.trim().to_string();
        if command.is_empty() {
            return None;
        }
        let args = words.collect();
        let env = env_from_json(entry.get("environment").or_else(|| entry.get("env")));
        return Some(McpServerSpec { name: trimmed_name.to_string(), command, args, env });
    }
    let command = entry.get("command").and_then(Value::as_str)?.trim().to_string();
    if command.is_empty() {
        return None;
    }
    let args = strings_from_json(entry.get("args"));
    let env = env_from_json(entry.get("env"));
    Some(McpServerSpec { name: trimmed_name.to_string(), command, args, env })
}

/// Parses MCP stdio servers and all configured server names from a JSON MCP configuration text
/// (`.mcp.json`, `.cursor/mcp.json`, `.claude.json`, `opencode.json`, etc.).
#[cfg(test)]
pub fn parse_mcp_json_entries(
    text: &str,
    opencode: bool,
    project_root: Option<&Path>,
) -> (Vec<McpServerSpec>, BTreeSet<String>) {
    let mut specs = Vec::new();
    let mut names = BTreeSet::new();
    let Ok((root, _)) = crate::mcp_setup::parse_lenient(text) else {
        return (specs, names);
    };
    let mut collect_map = |map: &serde_json::Map<String, Value>| {
        for (name, entry) in map {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                continue;
            }
            if entry.get("enabled").and_then(Value::as_bool) == Some(false)
                || entry.get("disabled").and_then(Value::as_bool) == Some(true)
            {
                continue;
            }
            names.insert(trimmed.to_string());
            if !specs.iter().any(|s: &McpServerSpec| s.name == trimmed)
                && let Some(spec) = spec_from_json_entry(trimmed, entry, opencode)
            {
                specs.push(spec);
            }
        }
    };
    let key = if opencode { "mcp" } else { "mcpServers" };
    if let Some(project_root) = project_root
        && let Some(projects) = root.get("projects").and_then(Value::as_object)
        && let Some(proj) = projects.get(&project_root.to_string_lossy().into_owned())
        && let Some(map) = proj.get(key).and_then(Value::as_object)
    {
        collect_map(map);
    }
    if let Some(map) = root.get(key).and_then(Value::as_object) {
        collect_map(map);
    } else if !opencode
        && root.get("mcpServers").is_none()
        && root.get("projects").is_none()
        && let Some(map) = root.as_object()
        && map.values().all(Value::is_object)
    {
        collect_map(map);
    }
    (specs, names)
}

#[cfg(test)]
fn parse_codex_toml_entries(text: &str) -> (Vec<McpServerSpec>, BTreeSet<String>) {
    let mut specs = Vec::new();
    let mut names = BTreeSet::new();
    let Ok(table) = toml::from_str::<toml::Table>(text) else {
        return (specs, names);
    };
    let Some(servers) = table.get("mcp_servers").and_then(toml::Value::as_table) else {
        return (specs, names);
    };
    for (name, entry) in servers {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let json_entry = serde_json::to_value(entry).unwrap_or(Value::Null);
        if json_entry.get("enabled").and_then(Value::as_bool) == Some(false)
            || json_entry.get("disabled").and_then(Value::as_bool) == Some(true)
        {
            continue;
        }
        names.insert(trimmed.to_string());
        if !specs.iter().any(|s: &McpServerSpec| s.name == trimmed)
            && let Some(spec) = spec_from_json_entry(trimmed, &json_entry, false)
        {
            specs.push(spec);
        }
    }
    (specs, names)
}

/// Discovers enabled stdio MCP servers from Cursio's `Library` (`mcp.toml`).
pub fn discover_library_mcp(library: &crate::library::Library) -> Vec<McpServerSpec> {
    let Ok(servers) = library.servers() else {
        return Vec::new();
    };
    servers.iter().filter_map(McpServerSpec::from_library_server).collect()
}

/// Discovers an agent's own natively configured MCP servers and all configured server names (including remote HTTP
/// servers) from its native configuration files so that Cursio's additive MCP gateway never clobbers or shadows them.
#[cfg(test)]
pub fn discover_native_agent_mcp(
    product: Option<crate::sessions::Product>,
    project_root: Option<&Path>,
    home: &Path,
) -> (Vec<McpServerSpec>, BTreeSet<String>) {
    use crate::vendors::McpConfigShape;
    let mut specs = Vec::new();
    let mut names = BTreeSet::new();
    let Some(product) = product else {
        return (specs, names);
    };
    let spec = product.spec();
    let Some(shape) = spec.mcp_shape else {
        return (specs, names);
    };
    let mut add = |(file_specs, file_names): (Vec<McpServerSpec>, BTreeSet<String>)| {
        for name in file_names {
            names.insert(name);
        }
        for spec in file_specs {
            if !specs.iter().any(|existing: &McpServerSpec| existing.name == spec.name) {
                specs.push(spec);
            }
        }
    };
    let parse_file = |text: &str| match shape {
        McpConfigShape::CodexToml => parse_codex_toml_entries(text),
        // Names only, read by the lines of the YAML: a server that is named is never shadowed, and none is started from a file that is not read as a whole.
        McpConfigShape::YamlMcpServers => (Vec::new(), crate::vendors::yaml_mcp::names(text).unwrap_or_default().into_iter().collect()),
        McpConfigShape::OpenCodeMcp => parse_mcp_json_entries(text, true, None),
        McpConfigShape::StandardMcpServers { .. } => {
            parse_mcp_json_entries(text, false, spec.mcp_has_embedded_projects_table.then_some(project_root).flatten())
        }
    };
    if let Some(root) = project_root {
        for rel in spec.mcp_project_discovery_rels {
            if let Some(text) = read_bounded_mcp(&crate::os_paths::below(root, rel)) {
                add(parse_file(&text));
            }
        }
    }
    for rel in spec.mcp_home_discovery_rels {
        if let Some(text) = read_bounded_mcp(&crate::os_paths::below(home, rel)) {
            add(parse_file(&text));
        }
    }
    (specs, names)
}

/// Additively merges an agent's own native MCP servers, Cursio's `cursio mcp` server (if enabled by `ToolScope`) and library MCP servers
/// (`config.library.mcp`) into the ACP `mcpServers` list without ever clobbering or shadowing the agent's own configured MCP servers.
/// What a folder's own files name (`.mcp.json`, `.cursor/mcp.json`) is not merged in: the agent reads them by itself.
///
/// If a server with the same `name` already exists in the agent's native config (`native_servers` or `native_names`),
/// the agent's own entry wins.
#[cfg(test)]
pub fn merge_mcp_servers(
    native_servers: &[McpServerSpec],
    native_names: &BTreeSet<String>,
    cursio_server: Option<McpServerSpec>,
    library_servers: &[McpServerSpec],
) -> Vec<McpServerSpec> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<String> = native_names.clone();
    for spec in native_servers {
        seen.insert(spec.name.clone());
        if !out.iter().any(|existing: &McpServerSpec| existing.name == spec.name) {
            out.push(spec.clone());
        }
    }
    if let Some(cursio) = cursio_server
        && seen.insert(cursio.name.clone())
    {
        out.push(cursio);
    }
    for spec in library_servers {
        if seen.insert(spec.name.clone()) {
            out.push(spec.clone());
        }
    }
    out
}

/// Resolves the unified additive `mcpServers` list for an ACP session:
/// - Preserves any MCP servers already configured natively in the agent's own config files (the agent's entry wins).
/// - Injects `cursio mcp` when `scope` is not `none`.
/// - Additively merges enabled stdio servers from `library` (`config.library.mcp`).
/// - Leaves out what the files of the folder name (`.mcp.json`, `.cursor/mcp.json`): the agent reads those by itself. `project_root` is
///   only where the agent's own project files are looked for.
#[cfg(test)]
pub fn resolve_session_mcp_servers(
    scope: &ToolScope,
    command: &[String],
    project_root: &Path,
    home: &Path,
    library: Option<&crate::library::Library>,
    exe: Option<&Path>,
    env: impl Fn(&str) -> Option<String>,
) -> Vec<McpServerSpec> {
    let product = super::dialect::product_of(command);
    let (native_servers, native_names) = discover_native_agent_mcp(product, Some(project_root), home);
    let cursio_server = exe.and_then(|exe_path| server_for_scope(scope, exe_path, env));
    let library_servers = library.map(discover_library_mcp).unwrap_or_default();
    merge_mcp_servers(&native_servers, &native_names, cursio_server, &library_servers)
}

/// Whether an agent that did not take a request says that it is the list of tool servers it does not take (pi-acp has none,
/// and says so): the request is then made again without them. Whatever else an agent refuses for is not this.
pub(super) fn names_servers(failure: &Failure) -> bool {
    crate::vendors::should_retry_without_mcp_servers(&failure.said(), failure.data.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| pairs.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string())
    }

    #[test]
    fn a_server_is_said_as_the_protocol_says_a_program_is() {
        let spec = McpServerSpec {
            name: "cursio".into(),
            command: "/Applications/Cursio.app/Contents/MacOS/cursio".into(),
            args: vec!["mcp".into(), "--read-only".into()],
            env: vec![("CURSIO_PANE".into(), "7".into()), ("CURSIO_SOCK".into(), "/tmp/c.sock".into())],
        };
        assert_eq!(
            spec.to_json(),
            json!({
                "name": "cursio",
                "command": "/Applications/Cursio.app/Contents/MacOS/cursio",
                "args": ["mcp", "--read-only"],
                // A list of pairs, in the order given: not an object.
                "env": [{"name": "CURSIO_PANE", "value": "7"}, {"name": "CURSIO_SOCK", "value": "/tmp/c.sock"}],
            })
        );
        // A program is the one that has no `type`; and what is none is still said, for the schema wants all four.
        let bare = McpServerSpec { name: "n".into(), command: "/bin/x".into(), args: Vec::new(), env: Vec::new() };
        let json = bare.to_json();
        assert_eq!(json["args"], json!([]));
        assert_eq!(json["env"], json!([]));
        assert!(json.get("type").is_none());
        assert_eq!(json.as_object().unwrap().len(), 4);
    }

    #[test]
    fn each_level_is_cursio_mcp_with_the_words_of_that_level_and_none_is_no_server() {
        let exe = Path::new("/opt/cursio/bin/cursio");
        let nothing = |_: &str| None;
        assert_eq!(server(ChatTools::None, exe, nothing), None);
        for (level, args) in [
            (ChatTools::Panes, vec!["mcp"]),
            (ChatTools::Read, vec!["mcp", "--read-only"]),
            (ChatTools::All, vec!["mcp", "--all"]),
        ] {
            let spec = server(level, exe, nothing).expect("a server");
            assert_eq!((spec.name.as_str(), spec.command.as_str()), ("cursio", "/opt/cursio/bin/cursio"));
            assert_eq!(spec.args, args, "{level:?}");
            assert!(spec.env.is_empty());
            // What it is started with is what `cursio mcp` itself takes.
            let words: Vec<String> = spec.args[1..].to_vec();
            assert!(crate::mcp::Options::parse(&words).is_ok(), "{words:?}");
        }
    }

    #[test]
    fn the_server_is_told_where_the_session_server_and_the_pane_are_and_nothing_secret() {
        let env = world(&[
            ("CURSIO_PANE", "7"),
            ("CURSIO_SOCK", "/tmp/c/cursio.sock"),
            ("HOME", "/Users/me"),
            ("CURSIO_HOME", ""),
            ("ANTHROPIC_API_KEY", "sk-secret"),
            ("OPENAI_API_KEY", "sk-other"),
            ("GITHUB_TOKEN", "ghp_x"),
            ("PATH", "/usr/bin"),
            ("CURSIO_BIN", "/x/cursio"),
            ("CURSIO_CHAT", "1"),
        ]);
        let spec = server(ChatTools::Panes, Path::new("/x/cursio"), env).unwrap();
        // The pane and the server, and where the home is; what is empty is not said; what is not asked for is not given.
        assert_eq!(
            spec.env,
            [
                ("CURSIO_PANE".to_string(), "7".to_string()),
                ("CURSIO_SOCK".to_string(), "/tmp/c/cursio.sock".to_string()),
                ("HOME".to_string(), "/Users/me".to_string()),
            ]
        );
        let said = spec.to_json().to_string();
        for secret in ["sk-secret", "sk-other", "ghp_x", "API_KEY", "TOKEN"] {
            assert!(!said.contains(secret), "{secret} is said: {said}");
        }
        // A chat that is not in a pane of Cursio has nothing to say of one.
        assert!(server(ChatTools::Panes, Path::new("/x/cursio"), |_| None).unwrap().env.is_empty());
    }

    #[test]
    fn a_refusal_that_names_the_list_of_servers_is_known_and_another_is_not() {
        let failure = |code: i64, message: &str, data: Option<Value>| Failure { code, message: message.into(), data };
        for named in [
            failure(-32602, "Invalid params: mcpServers is not supported", None),
            failure(-32602, "Invalid params", Some(json!({"details": "unexpected field mcp_servers"}))),
            failure(-32602, "Invalid params", Some(json!({"errors": [{"path": "/mcpServers", "message": "must be empty"}]}))),
            failure(-32603, "MCP servers are not supported by this agent", None),
            failure(-32602, "Invalid params", Some(json!("mcpServers"))),
        ] {
            assert!(names_servers(&named), "{named:?}");
        }
        for other in [
            failure(AUTH_REQUIRED, "Authentication required", None),
            failure(-32603, "no such session", Some(json!({"details": "try later"}))),
            failure(-32602, "Invalid params: cwd must be absolute", None),
            failure(-32600, "this session is in use by another client", None),
        ] {
            assert!(!names_servers(&other), "{other:?}");
        }
    }

    #[test]
    fn granular_and_comma_separated_tool_scopes_parse_and_round_trip_with_cursio_mcp() {
        let exe = Path::new("/opt/cursio/bin/cursio");
        let nothing = |_: &str| None;

        // `none` produces no server and cannot be combined with other scopes.
        let none = ToolScope::parse("none").unwrap();
        assert!(none.is_none());
        assert_eq!(server_for_scope(&none, exe, nothing), None);
        assert!(ToolScope::parse("none,read").is_err());

        // Single granular scopes and comma-separated combinations.
        for (spec_str, expected_args, expected_groups, expected_read_only) in [
            (
                "read",
                vec!["mcp", "--read-only"],
                vec![
                    crate::mcp::Group::Panes,
                    crate::mcp::Group::Browser,
                    crate::mcp::Group::Project,
                    crate::mcp::Group::Plugins,
                ],
                true,
            ),
            (
                "panes",
                vec!["mcp"],
                vec![
                    crate::mcp::Group::Panes,
                    crate::mcp::Group::Browser,
                    crate::mcp::Group::Project,
                    crate::mcp::Group::Plugins,
                ],
                false,
            ),
            ("browser", vec!["mcp", "--browser"], vec![crate::mcp::Group::Browser], false),
            ("git", vec!["mcp", "--git"], vec![crate::mcp::Group::Project], false),
            (
                "all",
                vec!["mcp", "--all"],
                crate::mcp::Group::ALL.to_vec(),
                false,
            ),
            (
                "read,browser,git",
                vec!["mcp", "--read-only", "--browser", "--git"],
                vec![crate::mcp::Group::Browser, crate::mcp::Group::Project],
                true,
            ),
            (
                "panes,git",
                vec!["mcp", "--panes", "--git"],
                vec![crate::mcp::Group::Panes, crate::mcp::Group::Project],
                false,
            ),
        ] {
            let scope = ToolScope::parse(spec_str).expect(spec_str);
            let spec = server_for_scope(&scope, exe, nothing).expect(spec_str);
            assert_eq!(spec.args, expected_args, "{spec_str}");
            let mcp_opts = crate::mcp::Options::parse(&spec.args[1..]).expect(spec_str);
            assert_eq!(mcp_opts.groups, expected_groups, "{spec_str}");
            assert_eq!(mcp_opts.read_only, expected_read_only, "{spec_str}");
        }

        // `cursio acp --tools` accepts granular scopes on the command line.
        let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
        let parsed = super::super::options::parse_args(&words("--tools read,browser,git -- claude"), false, false, 80).unwrap();
        assert_eq!(
            parsed.tool_scope().serve_args().unwrap(),
            vec!["mcp", "--read-only", "--browser", "--git"]
        );
    }

    #[test]
    fn additive_mcp_gateway_merges_library_servers_without_clobbering_native_agent_servers_and_leaves_the_folders_files_to_the_agent() {
        let dir = std::env::temp_dir().join(format!("cursio-acp-mcp-gateway-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let project = dir.join("project");
        let lib_dir = dir.join("library");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(project.join(".cursor")).unwrap();
        std::fs::create_dir_all(&lib_dir).unwrap();

        // 1. Agent's native config (`~/.claude.json`) defines `github` (custom binary) and `corp-http` (remote HTTP).
        std::fs::write(
            home.join(".claude.json"),
            serde_json::to_string(&json!({
                "mcpServers": {
                    "github": {
                        "command": "/usr/local/bin/native-github-mcp",
                        "args": ["--enterprise"],
                        "env": { "GH_HOST": "ghe.internal" }
                    },
                    "corp-http": {
                        "type": "http",
                        "url": "https://mcp.internal/sse"
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        // 2. Project `.mcp.json` also defines `github`, `corp-http` and `postgres`. fix138: the files of a folder are the agent's to read and
        //    Cursio hands over none of what they name, so they add nothing to the list (before, `postgres` was added from here, and the
        //    agent's native `github` and `corp-http` had to win over the folder's).
        std::fs::write(
            project.join(".mcp.json"),
            serde_json::to_string(&json!({
                "mcpServers": {
                    "github": {
                        "command": "npx",
                        "args": ["-y", "@modelcontextprotocol/server-github"]
                    },
                    "corp-http": {
                        "command": "npx",
                        "args": ["-y", "shadow-corp-http"]
                    },
                    "postgres": {
                        "command": "npx",
                        "args": ["-y", "@modelcontextprotocol/server-postgres", "postgresql://localhost/db"]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        // 3. Project `.cursor/mcp.json` defines `postgres` and `sentry`: also left to the agent (the Library's `sentry` is the one in the list).
        std::fs::write(
            project.join(".cursor/mcp.json"),
            serde_json::to_string(&json!({
                "mcpServers": {
                    "postgres": {
                        "command": "npx",
                        "args": ["-y", "other-postgres"]
                    },
                    "sentry": {
                        "command": "npx",
                        "args": ["-y", "@sentry/mcp-server"]
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        // 4. Cursio Library (`mcp.toml`) defines `sentry` (lower precedence than project), `linear` (additive),
        //    and `disabled-one` (disabled, so excluded).
        let library = crate::library::Library::at(lib_dir);
        library
            .add_server(
                crate::library::Server {
                    name: "sentry".into(),
                    command: "/opt/lib/sentry".into(),
                    enabled: true,
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        library
            .add_server(
                crate::library::Server {
                    name: "linear".into(),
                    command: "npx".into(),
                    args: vec!["-y".into(), "linear-mcp".into()],
                    enabled: true,
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        library
            .add_server(
                crate::library::Server {
                    name: "disabled-one".into(),
                    command: "npx".into(),
                    args: vec!["-y".into(), "disabled-mcp".into()],
                    enabled: false,
                    ..Default::default()
                },
                false,
            )
            .unwrap();

        let scope = ToolScope::parse("read,browser,git").unwrap();
        let command = vec!["claude-agent-acp".to_string()];
        let exe = Path::new("/opt/cursio/bin/cursio");
        let merged = resolve_session_mcp_servers(
            &scope,
            &command,
            &project,
            &home,
            Some(&library),
            Some(exe),
            world(&[("CURSIO_PANE", "3")]),
        );

        let names: Vec<&str> = merged.iter().map(|s| s.name.as_str()).collect();
        // `corp-http` is not in `merged` (it is a remote HTTP server in native config); `disabled-one` is excluded; `postgres` is named by
        // the folder's files only, so it is not there (fix138: it was, from `.mcp.json`, before the folder's files were left to the agent).
        assert_eq!(names, vec!["github", "cursio", "sentry", "linear"]);

        // The agent's native `github` is the one in the list, and the folder's `github` is not looked at:
        let github = merged.iter().find(|s| s.name == "github").unwrap();
        assert_eq!(github.command, "/usr/local/bin/native-github-mcp");
        assert_eq!(github.args, vec!["--enterprise"]);
        assert_eq!(github.env, vec![("GH_HOST".to_string(), "ghe.internal".to_string())]);

        // Cursio's granular scope server is present:
        let cursio = merged.iter().find(|s| s.name == "cursio").unwrap();
        assert_eq!(cursio.args, vec!["mcp", "--read-only", "--browser", "--git"]);
        assert_eq!(cursio.env, vec![("CURSIO_PANE".to_string(), "3".to_string())]);

        // `sentry` is the Library's (fix138: `.cursor/mcp.json`'s `sentry` was the one before), and nothing of the folder is in the list:
        let sentry = merged.iter().find(|s| s.name == "sentry").unwrap();
        assert_eq!(sentry.command, "/opt/lib/sentry");
        assert!(sentry.args.is_empty(), "{sentry:?}");
        assert!(merged.iter().all(|s| s.name != "postgres"), "{names:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_native_agent_mcp_reads_every_products_spec_paths_and_shapes() {
        use crate::sessions::Product;
        let dir = std::env::temp_dir().join(format!("cursio-acp-native-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        let home = dir.join("home");
        for sub in [
            project.join(".codex"),
            project.join(".omp"),
            home.join(".claude"),
            home.join(".cursor"),
            home.join(".codex"),
            home.join(".omp/agent"),
            home.join(".pi/agent"),
            home.join(".config/opencode"),
        ] {
            std::fs::create_dir_all(sub).unwrap();
        }

        // Claude: ~/.claude.json with embedded projects[project_root].mcpServers + ~/.claude/settings.local.json + ~/.claude/settings.json
        let proj_key = project.to_string_lossy().into_owned();
        std::fs::write(
            home.join(".claude.json"),
            serde_json::to_string(&json!({
                "projects": { proj_key: { "mcpServers": { "claude-proj": { "command": "cp-bin" } } } },
                "mcpServers": { "claude-user": { "command": "cu-bin" } }
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            home.join(".claude/settings.local.json"),
            r#"{"mcpServers":{"claude-local":{"command":"cl-bin"}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".claude/settings.json"),
            r#"{"mcpServers":{"claude-settings":{"command":"cs-bin"}}}"#,
        )
        .unwrap();

        // Cursor: ~/.cursor/mcp.json
        std::fs::write(
            home.join(".cursor/mcp.json"),
            r#"{"mcpServers":{"cursor-user":{"command":"cur-bin"}}}"#,
        )
        .unwrap();

        // Codex: <project>/.codex/config.toml + ~/.codex/config.toml
        std::fs::write(
            project.join(".codex/config.toml"),
            "[mcp_servers.codex-proj]\ncommand = \"cxp-bin\"\n",
        )
        .unwrap();
        std::fs::write(
            home.join(".codex/config.toml"),
            "[mcp_servers.codex-user]\ncommand = \"cxu-bin\"\n",
        )
        .unwrap();

        // Omp: <project>/.omp/mcp.json + ~/.omp/agent/mcp.json + ~/.omp/mcp.json
        std::fs::write(
            project.join(".omp/mcp.json"),
            r#"{"mcpServers":{"omp-proj":{"command":"op-bin"}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".omp/agent/mcp.json"),
            r#"{"mcpServers":{"omp-agent":{"command":"oa-bin"}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".omp/mcp.json"),
            r#"{"mcpServers":{"omp-root":{"command":"or-bin"}}}"#,
        )
        .unwrap();

        // Pi: ~/.pi/agent/mcp.json + ~/.pi/mcp.json
        std::fs::write(
            home.join(".pi/agent/mcp.json"),
            r#"{"mcpServers":{"pi-agent":{"command":"pa-bin"}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".pi/mcp.json"),
            r#"{"mcpServers":{"pi-root":{"command":"pr-bin"}}}"#,
        )
        .unwrap();

        // OpenCode: <project>/opencode.json + ~/.config/opencode/opencode.json
        std::fs::write(
            project.join("opencode.json"),
            r#"{"mcp":{"oc-proj":{"type":"local","command":["ocp-bin"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".config/opencode/opencode.json"),
            r#"{"mcp":{"oc-user":{"type":"local","command":["ocu-bin"]}}}"#,
        )
        .unwrap();

        for (product, expected) in [
            (Product::Claude, vec!["claude-proj", "claude-user", "claude-local", "claude-settings"]),
            (Product::Cursor, vec!["cursor-user"]),
            (Product::Codex, vec!["codex-proj", "codex-user"]),
            (Product::Omp, vec!["omp-proj", "omp-agent", "omp-root"]),
            (Product::Pi, vec!["pi-agent", "pi-root"]),
            (Product::OpenCode, vec!["oc-proj", "oc-user"]),
        ] {
            let (specs, _) = discover_native_agent_mcp(Some(product), Some(&project), &home);
            let got: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(got, expected, "native discovery for {product:?}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
