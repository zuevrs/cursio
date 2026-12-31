//! Cursio's own tools for the agent of a chat: `cursio mcp`, named in the requests that begin a session or go back to one.
//!
//! The protocol lets the client list tool servers in `session/new`, `session/load` and `session/resume`, and every agent has to
//! take the kind that is a program it starts and speaks to over its input and output (`mcpCapabilities` is for the others).
//! `cursio mcp` is such a program already, for the agents that are given it in a file of their own; here it is given through
//! the session itself, for this chat alone, so that nothing is written in any agent's files.

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::*;
use crate::config::ChatTools;
use crate::assistants::connectors::{self, Diagnostic, Source};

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
    /// The scope of one window and nothing else (`attended`): the tool of the window that the person lent to the Thread (`mcp::window`), and no group of tools, no tool of the person's library, no plugin
    /// tool and no tool that asks. It is a scope of its own and no level of the others, and it is given to the agent as a server that has nothing else to give (`cursio mcp --attended`).
    pub attended: bool,
    // Unlike workspace scope "none", this also forbids explicit assistant servers.
    block_all_servers: bool,
    legacy: Option<ChatTools>,
}

impl ToolScope {
    fn no_servers() -> Self {
        Self { block_all_servers: true, ..Self::none() }
    }

    /// No workspace tools (`none`).
    pub fn none() -> Self {
        Self::from_chat_tools(ChatTools::None)
    }

    /// The scope of one window and nothing else (`attended`, `cursio mcp --attended`): nothing is listed before the person lends a window to the Thread or after they take it back, and while one is
    /// lent the tool of that window is the only one. What the agent has besides (its own tools, which this scope does not reach) is the provider's and not this scope's.
    pub fn attended() -> Self {
        Self { attended: true, ..Self::default() }
    }

    /// Converts a legacy `ChatTools` level into a `ToolScope`.
    pub fn from_chat_tools(level: ChatTools) -> Self {
        match level {
            ChatTools::None => Self { read: false, all: false, groups: Vec::new(), attended: false, block_all_servers: false, legacy: Some(ChatTools::None) },
            ChatTools::Read => Self {
                read: true,
                all: false,
                groups: vec![ScopeGroup::Panes, ScopeGroup::Browser, ScopeGroup::Git],
                attended: false,
                block_all_servers: false,
                legacy: Some(ChatTools::Read),
            },
            ChatTools::Panes => Self {
                read: false,
                all: false,
                groups: vec![ScopeGroup::Panes, ScopeGroup::Browser, ScopeGroup::Git],
                attended: false,
                block_all_servers: false,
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
                attended: false,
                block_all_servers: false,
                legacy: Some(ChatTools::All),
            },
        }
    }

    /// The standalone `no-servers` ceiling also covers a bot's explicit connectors.
    /// Other scopes name workspace tools, including combinations like `read,browser,git`.
    pub fn parse(spec: &str) -> Result<Self, String> {
        Self::parse_on(spec, crate::win_help::here())
    }

    /// `parse` for the system that `windows` says: the scope `screen`, said by name, is refused where the screen's tools are not served (`mcp::screen_served`), as `cursio mcp install` refuses `--screen`: a chat that was
    /// begun with it would be told of tools that its list does not have. `all` is every tool that the system has (`cursio mcp --all`).
    pub fn parse_on(spec: &str, windows: bool) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.eq_ignore_ascii_case("no-servers") {
            return Ok(Self::no_servers());
        }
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
        let mut saw_attended = false;
        let mut chosen = BTreeSet::new();
        for part in trimmed.split(',') {
            let word = part.trim().to_ascii_lowercase();
            match word.as_str() {
                "none" | "off" => saw_none = true,
                "attended" => saw_attended = true,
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
        if saw_attended {
            if saw_none || read || all || !chosen.is_empty() || trimmed.contains(',') {
                return Err("`attended` cannot be combined with other tool scopes".to_string());
            }
            if !crate::mcp::window_served(windows) {
                return Err(crate::mcp::WINDOW_NOT_SERVED.to_string());
            }
            return Ok(Self::attended());
        }
        if saw_none {
            if read || all || !chosen.is_empty() {
                return Err("`none` cannot be combined with other tool scopes".to_string());
            }
            return Ok(Self::none());
        }
        if chosen.contains(&ScopeGroup::Screen) && !crate::mcp::screen_served(windows) {
            return Err(format!("{}: leave `screen` out of the scope (`all` gives every tool that Windows has)", crate::mcp::SCREEN_NOT_SERVED));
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
        Ok(Self { read, all, groups, attended: false, block_all_servers: false, legacy: None })
    }

    /// Whether this scope disables `cursio mcp` injection (`none`).
    pub fn is_none(&self) -> bool {
        if self.attended {
            return false;
        }
        if let Some(level) = self.legacy {
            return level == ChatTools::None;
        }
        !self.read && !self.all && self.groups.is_empty()
    }

    /// Maps this scope to the closest `ChatTools` level for backwards compatibility.
    pub fn to_chat_tools(&self) -> ChatTools {
        if self.attended {
            // None of the levels: the agent has none of Cursio's tools but the window's, which is said of it apart (`briefing::Fact::Window`), so what the other levels say of what it can do is not said.
            return ChatTools::None;
        }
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
        if self.attended {
            return Some(vec!["mcp".to_string(), "--attended".to_string()]);
        }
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
pub fn scope_reads_threads(spec: &str) -> bool {
    let Some(args) = ToolScope::parse(spec).ok().and_then(|scope| scope.serve_args()) else {
        return false;
    };
    // The first word is `mcp`; the rest is what `cursio mcp` takes.
    args.get(1..).and_then(|flags| crate::mcp::Options::parse(flags).ok()).is_some_and(|options| options.groups.contains(&crate::mcp::Group::Project))
}

/// Whether the agent of a chat that is begun with `--tools SPEC` is given any tool of Cursio's: false for a scope of none and for one that cannot be read, since the Thread is not
/// begun with that. The window asks it of the line of a Thread that goes to its agent's own screen, which is a program of its own that has no tool but the ones on the agent's own list.
pub fn scope_gives_tools(spec: &str) -> bool {
    ToolScope::parse(spec).ok().and_then(|scope| scope.serve_args()).is_some()
}

/// A restored Thread cannot inherit wider Project defaults. Rebuild only from
/// parsed groups, never from a saved fragment of the shell command.
pub fn restored_scope(spec: &str, limit: ChatTools) -> String {
    use ChatTools::{All, None as Off, Panes, Read};
    let Ok(saved) = ToolScope::parse(spec) else { return "none".into() };
    if saved.block_all_servers { return "no-servers".into() }
    if limit == Off || saved.is_none() { return "none".into() }
    if saved.attended {
        return if matches!(limit, Panes | All) { "attended" } else { "none" }.into();
    }
    if let Some(level) = saved.legacy {
        return match (level, limit) {
            (Off, _) | (_, Off) => "none",
            (Read, _) | (_, Read) => "read",
            (Panes, _) | (_, Panes) => "panes",
            (All, All) => "all",
        }.into();
    }
    let ceiling = ToolScope::from_chat_tools(limit);
    let mut groups: Vec<_> = saved.groups.iter().filter(|group| ceiling.groups.contains(group))
        .map(|group| group.flag().trim_start_matches("--")).collect();
    if groups.is_empty() { return "none".into() }
    // A standalone "panes" is a legacy level and also includes Browser and Git.
    if groups == ["panes"] { groups.push("panes"); }
    if saved.read || ceiling.read { groups.insert(0, "read"); }
    groups.join(",")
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

/// ACP server. A resolved program has a filesystem path, an address has an HTTP scheme.
/// Keep the stdio fields for existing callers and adapt both transports at the wire boundary.
#[derive(Clone, PartialEq, Eq)]
pub struct McpServerSpec {
    pub name: String,
    /// The whole program path or a validated endpoint.
    pub command: String,
    pub args: Vec<String>,
    /// Launch variables for a program, or named request headers for an address.
    pub env: Vec<(String, String)>,
}

impl std::fmt::Debug for McpServerSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpServerSpec").field("name", &self.name).finish_non_exhaustive()
    }
}

impl McpServerSpec {
    pub(super) fn http_url(&self) -> Option<&str> {
        (self.command.starts_with("https://") || self.command.starts_with("http://")).then_some(&self.command)
    }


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
        let pairs = env.iter().map(|(name, value)| json!({"name": name, "value": value})).collect::<Vec<_>>();
        if let Some(url) = self.http_url() {
            return json!({"type": "http", "name": self.name, "url": url, "headers": pairs});
        }
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": pairs,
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
#[cfg(any(test, test_support))]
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
    // The scope of one window gives the agent that server and no other: not one of the person's library, which are programs that the agent starts and that Cursio does not look into.
    if scope.attended {
        return (vec![cursio], Vec::new());
    }
    let mut servers = vec![cursio];
    let mut notes = Vec::new();
    let mut seen = BTreeSet::from([crate::mcp_setup::NAME.to_owned()]);
    let path = env("PATH");
    for spec in discover_library_mcp(library) {
        if seen.insert(spec.name.to_ascii_lowercase()) {
            add_program(spec, path.as_deref(), &mut servers, &mut notes);
        } else {
            let winner = if spec.name.eq_ignore_ascii_case(crate::mcp_setup::NAME) { Source::BuiltIn } else { Source::Host };
            notes.push(Diagnostic::Collision(winner).skip_note(&spec.name));
        }
    }
    (servers, notes)
}

fn add_program(mut spec: McpServerSpec, path: Option<&str>, servers: &mut Vec<McpServerSpec>, notes: &mut Vec<String>) {
    match command_can_start(&spec.command, path) {
        Ok(()) => {
            spec.command = whole_command(&spec.command, path);
            servers.push(spec);
        }
        Err(why) => notes.push(format!("MCP server {} could not start ({why}) and was left out.", spec.name)),
    }
}

/// A running Thread may wake with a stricter policy than its original command.
fn assistant_scope(scope: ToolScope, root: &Path, id: &str) -> ToolScope {
    if scope.block_all_servers { return scope }
    match connectors::read_blocks(root, id) {
        Err(()) => ToolScope::no_servers(),
        Ok((keys, _)) if keys.contains(connectors::NO_SERVERS) => ToolScope::no_servers(),
        Ok((keys, _)) if keys.contains(connectors::NO_LAUNCH_TOOLS) => {
            if scope.attended { ToolScope::no_servers() } else { ToolScope::none() }
        }
        _ => scope,
    }
}

/// A bot's Library permissions are independent of its access to Cursio's workspace tools.
/// Missing or damaged settings must never turn a bot into an ordinary unrestricted Thread.
pub fn servers_for_assistant(
    scope: &ToolScope,
    exe: &Path,
    library: &crate::library::Library,
    assistant_id: &str,
    store: &crate::assistants::store::Store,
    env: impl Fn(&str) -> Option<String>,
) -> (Vec<McpServerSpec>, Vec<String>) {
    use crate::assistants::{connectors::{Connectors, Transport}, id::AssistantId, opening};
    if scope.block_all_servers { return (Vec::new(), Vec::new()) }
    let mut servers: Vec<_> = server_for_scope(scope, exe, &env).into_iter().collect();
    let mut notes = Vec::new();
    if scope.attended { return (servers, notes) }
    let snapshot = store.inspect();
    let settings = AssistantId::parse(assistant_id)
        .and_then(|id| snapshot.get(&id))
        .filter(|one| opening::readable(&snapshot) && one.is_active() && one.host.is_empty())
        .and_then(|one| Connectors::for_launch(one, &mut notes));
    let Some(config) = settings else {
        notes.push("The assistant’s tool servers are unavailable.".into());
        return (servers, notes);
    };
    let path = env("PATH");
    let program = |mut spec: McpServerSpec, servers: &mut Vec<McpServerSpec>, notes: &mut Vec<String>| {
        if command_can_start(&spec.command, path.as_deref()).is_err() {
            notes.push(Diagnostic::LaunchFailed.skip_note(&spec.name));
        } else {
            spec.command = whole_command(&spec.command, path.as_deref());
            servers.push(spec);
        }
    };
    if config.inherit_host_mcp_servers && !config.host_mcp_allowlist.is_empty() {
        let mut host = discover_library_mcp(library);
        for name in &config.host_mcp_allowlist {
            if let Some(issue) = config.collision(name, Source::Host) {
                notes.push(issue.skip_note(name));
                continue;
            }
            let Some(at) = host.iter().position(|spec| spec.name == *name) else {
                notes.push(Diagnostic::LaunchFailed.skip_note(name));
                continue;
            };
            program(host.remove(at), &mut servers, &mut notes);
        }
    }
    for server in config.servers.iter().filter(|s| s.enabled) {
        let name = &server.name;
        if let Some(issue) = config.collision(name, Source::Bot) {
            notes.push(issue.skip_note(name));
            continue;
        }
        let variables = match server.resolve(&env) {
            Ok(values) => values,
            Err(issue) => {
                notes.push(issue.skip_note(name));
                continue;
            }
        };
        match &server.transport {
            Transport::Stdio { command, args } => {
                let spec = McpServerSpec { name: name.clone(), command: command.clone(), args: args.clone(), env: variables };
                program(spec, &mut servers, &mut notes);
            }
            Transport::StreamableHttp { url } => servers.push(McpServerSpec {
                name: name.clone(), command: url.clone(), args: Vec::new(), env: variables,
            }),
        }
    }
    (servers, notes)
}

/// The tool servers of a chat that is run here: Cursio's own for the level that was asked (this program, with this chat's world),
/// followed by the enabled Library MCP servers (`library.rs`). The files of the folder the chat works in are the agent's own to read
/// and are not looked at. Where this program cannot find where it is, there are none, and it is said.
pub(super) fn servers_here(level: ChatTools) -> Vec<McpServerSpec> {
    servers_here_for(level, None)
}

pub(super) fn servers_here_for(level: ChatTools, assistant: Option<&str>) -> Vec<McpServerSpec> {
    remember_skipped_mcp_notes(Vec::new());
    let scope = active_scope_for(level);
    let scope = match assistant {
        Some(id) => assistant_scope(scope, &crate::config::data_dir().join("assistant-toolbox"), id),
        None => scope,
    };
    remember_thread_tools_env(scope.to_chat_tools(), &scope);
    if scope.block_all_servers || (scope.is_none() && assistant.is_none()) {
        return Vec::new();
    }
    match std::env::current_exe() {
        Ok(exe) => {
            let library = crate::library::Library::current();
            let env = |name: &str| std::env::var(name).ok();
            let (servers, notes) = match assistant {
                Some(id) => servers_for_assistant(&scope, &exe, &library, id, &crate::assistants::store::Store::here(), env),
                None => servers_for_session(&scope, &exe, &library, env),
            };
            remember_skipped_mcp_notes(notes);
            servers
        }
        Err(error) => {
            eprintln!("cursio: acp: no tools for this chat: where is cursio? {}", crate::io_words::why(&error));
            Vec::new()
        }
    }
}

/// Discovers enabled stdio MCP servers from Cursio's `Library` (`mcp.toml`).
pub fn discover_library_mcp(library: &crate::library::Library) -> Vec<McpServerSpec> {
    let Ok(servers) = library.servers() else {
        return Vec::new();
    };
    servers.iter().filter_map(McpServerSpec::from_library_server).collect()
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
    fn the_scope_screen_is_refused_where_the_screen_is_not_served_and_all_is_what_the_system_has() {
        // Windows: `screen`, said by name alone or among others, is told no with the reason, and no scope is made of it; the other systems take it as they did.
        for spec in ["screen", "SCREEN", "read,screen", "panes, screen", "all,screen"] {
            let refused = ToolScope::parse_on(spec, true).err().unwrap_or_else(|| panic!("`{spec}` is taken on Windows"));
            assert!(refused.contains("not available on Windows") && refused.contains("leave `screen` out"), "{spec}: {refused}");
            assert!(ToolScope::parse_on(spec, false).is_ok(), "`{spec}` is taken where the screen is served");
        }
        // What does not name it is the same scope on both, and `all` is `cursio mcp --all`, which Windows reads as the tools that it has.
        for spec in ["none", "read", "panes", "browser", "git", "all", "read,browser,git", "panes,git", "plugins,publish"] {
            let (windows, elsewhere) = (ToolScope::parse_on(spec, true).expect(spec), ToolScope::parse_on(spec, false).expect(spec));
            assert_eq!(windows.serve_args(), elsewhere.serve_args(), "{spec}");
            if let Some(args) = windows.serve_args() {
                let options = crate::mcp::Options::parse_on(&args[1..], true).expect(spec);
                assert!(!options.asks_for_unserved_on(true), "{spec} asks for what Windows lacks: {args:?}");
            }
        }
        // The words that are wrongly said are told alike on both systems.
        for spec in ["", "  ", "none,screen", "everything", "read,,screen"] {
            assert_eq!(ToolScope::parse_on(spec, true).err(), ToolScope::parse_on(spec, false).err(), "`{spec}`");
        }
        // What the window and the briefing ask (`scope_gives_tools`, `scope_reads_threads`) is read as a test is run, as a Mac is.
        assert!(scope_gives_tools("screen") && !scope_gives_tools("none") && ToolScope::parse("screen").is_ok());
    }
}

#[cfg(test)]
#[path = "tools_bot_tests.rs"]
mod tools_bot_tests;
