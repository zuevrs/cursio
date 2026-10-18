//! The sessions that agents had before, as a project can go back to them.
//!
//! Claude Code, Codex, omp and pi keep each session they had in a file of their own
//! (`~/.claude/projects/<folder>/<id>.jsonl`, `~/.codex/sessions/<day>/rollout-*.jsonl`,
//! `~/.omp/agent/sessions/<folder>/<time>_<id>.jsonl`, `~/.pi/agent/sessions/<folder>/<time>_<id>.jsonl`), and can be
//! told to start again from one: `claude --resume <id>`, `codex resume <id>`, `omp --resume <id>`, `pi --session <id>`.
//! This reads those files, and only reads: it lists the ones of a project, the
//! newest first, each with the first thing the user asked, so that one can be
//! picked from the list. What a file has in it is not understood any further, and
//! what is not as expected is skipped: the formats are the agents' to change.
//!
//! Cursor Agent and OpenCode are here too, for the commands only: they keep their sessions where only they read them, so
//! none is listed from a file (the ones they say they have come from `session/list`, see `asked`), but each can be told to
//! go back to one in its own screen (`cursor-agent --resume <id>`, `opencode --session <id>`), as well as as a chat.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod cli;
mod codex;
#[cfg(test)]
mod codex_fixture;
mod live;
// The window's side of going back to a session: a build with no window has no use for them.
#[cfg(feature = "gui")]
pub use live::{Back, back_to, has_content_here, live_here};
// The sessions of every folder, for the window's list of "All folders".
#[cfg(feature = "gui")]
mod everywhere;
#[cfg(feature = "gui")]
pub use everywhere::earlier_everywhere;

pub use cli::command;

/// The most of a file that is read to find what was asked first in it.
const HEAD: u64 = 384 * 1024;

/// The same for the one session that is looked up by its id (`Reach::one`): the thread that asks is not the one that draws, and
/// a first message that holds a file that was pasted whole is longer than `HEAD`.
const HEAD_OF_ONE: u64 = 16 << 20;

/// The most files of an agent that are looked into for the ones of a project.
const MOST_FILES: usize = 800;

/// The most files of each folder that are looked into for the session an agent is in right now (see `live`): that is asked on the
/// thread that draws, of the newest files, and a person has a few agents at a time.
const LIVE_FILES: usize = 20;

/// How far a listing of an agent's files reaches into a folder: at most `files` of them, the newest first, and none that was last
/// written before `since` (such a file is not opened: it is not what is asked for, and the head of one is up to `HEAD` bytes).
#[derive(Clone, Copy)]
struct Reach<'a> {
    files: usize,
    since: Option<SystemTime>,
    /// Only the session with this id, which is told by the name of its file (see `names`): it is wherever it is among the files,
    /// and not among the newest of them.
    only: Option<&'a str>,
}

impl Reach<'_> {
    /// Every file that the earlier sessions of a project may be in.
    const ALL: Reach<'static> = Reach { files: MOST_FILES, since: None, only: None };

    /// The one session `id`, however old and however many files its folder has.
    fn one(id: &str) -> Reach<'_> {
        Reach { files: usize::MAX, since: None, only: Some(id) }
    }

    /// Whether a file last written at `at` is within reach.
    fn takes(self, at: SystemTime) -> bool {
        self.since.is_none_or(|since| at >= since)
    }

    /// Whether a file named `stem` (without its extension) can be the session that is wanted: any can, where no one is named.
    /// The id ends the name; the agents that put a time before it put one of `joiners` between.
    fn names(self, stem: &str, joiners: &[char]) -> bool {
        self.only.is_none_or(|id| stem == id || stem.strip_suffix(id).is_some_and(|before| before.ends_with(joiners)))
    }

    /// How much of a file is read to find what was asked first in it.
    fn head(self) -> u64 {
        if self.only.is_some() { HEAD_OF_ONE } else { HEAD }
    }
}

/// How long a title is, in characters.
const TITLE: usize = 90;

/// A file of Codex, omp or pi that was written to this recently belongs to a session
/// that is going on: it is not an earlier one.
const LIVE: Duration = Duration::from_secs(30);

/// A built-in agent action that Cursio can route to each product's native slash command or CLI/ACP invocation.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeAction {
    Compact,
    Review,
    PrComments,
    Doctor,
    Memory,
    Cost,
    McpStatus,
}

#[allow(dead_code)]
impl NativeAction {
    pub const ALL: [NativeAction; 7] = [
        NativeAction::Compact,
        NativeAction::Review,
        NativeAction::PrComments,
        NativeAction::Doctor,
        NativeAction::Memory,
        NativeAction::Cost,
        NativeAction::McpStatus,
    ];

    pub fn word(self) -> &'static str {
        match self {
            NativeAction::Compact => "compact",
            NativeAction::Review => "review",
            NativeAction::PrComments => "pr-comments",
            NativeAction::Doctor => "doctor",
            NativeAction::Memory => "memory",
            NativeAction::Cost => "cost",
            NativeAction::McpStatus => "mcp-status",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            NativeAction::Compact => "Compact Context",
            NativeAction::Review => "Review Changes",
            NativeAction::PrComments => "PR Comments",
            NativeAction::Doctor => "Agent Doctor",
            NativeAction::Memory => "Project Memory",
            NativeAction::Cost => "Session Cost",
            NativeAction::McpStatus => "MCP Status",
        }
    }

    pub fn parse(word: &str) -> Option<NativeAction> {
        match word.trim().trim_start_matches('/').to_ascii_lowercase().as_str() {
            "compact" => Some(NativeAction::Compact),
            "review" => Some(NativeAction::Review),
            "pr-comments" | "pr_comments" | "prcomments" => Some(NativeAction::PrComments),
            "doctor" => Some(NativeAction::Doctor),
            "memory" => Some(NativeAction::Memory),
            "cost" => Some(NativeAction::Cost),
            "mcp" | "mcp-status" | "mcp_status" => Some(NativeAction::McpStatus),
            _ => None,
        }
    }
}

/// Whether `id` is a safe session identifier that can be passed on a command line.
pub fn valid_session_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Quotes a command-line word for a POSIX shell only when it contains characters outside `[A-Za-z0-9_./:=@-]`.
fn shell_word(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '=' | '@'))
    {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The agents that keep sessions that can be gone back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    Claude,
    Codex,
    Omp,
    /// pi, the agent that omp is a fork of. Its files were not seen when this was written (pi is not installed
    /// where it was): they are taken to be omp's, as omp's own files show them to have been made, but for the
    /// title line that omp adds before the header (see `omp_head` for what else is assumed).
    Pi,
    /// Cursor Agent. It keeps its sessions where only it can read them, so none is listed from a file: the ones it says it
    /// has (ACP `session/list`, see `asked`) are gone back to here, in its own screen (`cursor-agent --resume`) or as a chat.
    Cursor,
    /// OpenCode: the same as Cursor Agent, for its own screen goes back to a session by its id (`opencode --session`).
    OpenCode,
}

impl From<Product> for crate::vendors::VendorId {
    fn from(product: Product) -> Self {
        match product {
            Product::Claude => crate::vendors::VendorId::Claude,
            Product::Codex => crate::vendors::VendorId::Codex,
            Product::Omp => crate::vendors::VendorId::Omp,
            Product::Pi => crate::vendors::VendorId::Pi,
            Product::Cursor => crate::vendors::VendorId::Cursor,
            Product::OpenCode => crate::vendors::VendorId::OpenCode,
        }
    }
}

impl TryFrom<crate::vendors::VendorId> for Product {
    type Error = ();

    fn try_from(vendor: crate::vendors::VendorId) -> Result<Self, Self::Error> {
        match vendor {
            crate::vendors::VendorId::Claude => Ok(Product::Claude),
            crate::vendors::VendorId::Codex => Ok(Product::Codex),
            crate::vendors::VendorId::Omp => Ok(Product::Omp),
            crate::vendors::VendorId::Pi => Ok(Product::Pi),
            crate::vendors::VendorId::Cursor => Ok(Product::Cursor),
            crate::vendors::VendorId::OpenCode => Ok(Product::OpenCode),
            crate::vendors::VendorId::Gemini
            | crate::vendors::VendorId::Grok
            | crate::vendors::VendorId::Dsh => Err(()),
        }
    }
}

impl Product {
    pub const ALL: [Product; 6] = [
        Product::Claude,
        Product::Codex,
        Product::Omp,
        Product::Pi,
        Product::Cursor,
        Product::OpenCode,
    ];

    /// The vendor specification for this product.
    pub const fn spec(self) -> &'static crate::vendors::VendorSpec {
        match self {
            Product::Claude => &crate::vendors::claude::SPEC,
            Product::Codex => &crate::vendors::codex::SPEC,
            Product::Omp => &crate::vendors::omp::SPEC,
            Product::Pi => &crate::vendors::pi::SPEC,
            Product::Cursor => &crate::vendors::cursor::SPEC,
            Product::OpenCode => &crate::vendors::opencode::SPEC,
        }
    }

    /// What the agent is called, as the rail calls it.
    pub fn name(self) -> &'static str {
        self.spec().display_name
    }

    /// What the agent is called in what is kept of the user's choices: also the program that runs it in its own screen.
    pub fn key(self) -> &'static str {
        self.spec().tui_binary
    }

    /// The binary that runs the agent in its own screen (`claude`, `codex`, `omp`, `pi`, `cursor-agent`, `opencode`).
    pub fn binary(self) -> &'static str {
        self.spec().tui_binary
    }

    /// Whether the agent keeps each session in a file of its own that `earlier` reads. Cursor Agent and OpenCode do not:
    /// what they had is what they say when asked, which is how their sessions come to be listed.
    pub fn keeps_files(self) -> bool {
        self.spec().keeps_local_session_files
    }

    /// What is typed in a shell to go back to a session. An id is only ever
    /// what the agent wrote as one; anything else is not typed.
    pub fn resume(self, id: &str) -> Option<String> {
        // Not one that begins with a dash either: typed after `--resume`, `-p` or `--dangerously-skip-permissions` is an option of
        // the agent and not an id (a session file or a far end can say anything for one).
        if !valid_session_id(id) {
            return None;
        }
        Some(match self {
            Product::Claude => format!("claude --resume {id}"),
            Product::Codex => format!("codex resume {id}"),
            Product::Omp => format!("omp --resume {id}"),
            // pi's flag for going back to the session that has this id (not tried on a real pi).
            Product::Pi => format!("pi --session {id}"),
            // Cursor Agent's `--resume` takes the id of the chat, which is the session its ACP server lists.
            Product::Cursor => format!("cursor-agent --resume {id}"),
            // OpenCode's screen takes `--session` for the id of the session to go on with (it is in its help).
            Product::OpenCode => format!("opencode --session {id}"),
        })
    }

    /// Maps a built-in `NativeAction` to this product's native slash command or CLI/ACP invocation, or `None` when
    /// the product has no native equivalent.
    #[allow(dead_code)]
    pub fn native_command(self, action: NativeAction) -> Option<&'static str> {
        match (self, action) {
            (
                Product::Claude | Product::Codex | Product::Cursor | Product::Omp | Product::Pi | Product::OpenCode,
                NativeAction::Compact,
            ) => Some("/compact"),
            (
                Product::Claude | Product::Codex | Product::Cursor | Product::Omp | Product::Pi | Product::OpenCode,
                NativeAction::Review,
            ) => Some("/review"),
            (Product::Claude | Product::Omp, NativeAction::PrComments) => Some("/pr-comments"),
            (Product::Codex | Product::Cursor | Product::Pi | Product::OpenCode, NativeAction::PrComments) => None,
            (Product::Claude | Product::Omp, NativeAction::Doctor) => Some("/doctor"),
            (Product::Codex, NativeAction::Doctor) => Some("/status"),
            (Product::Cursor, NativeAction::Doctor) => Some("cursor-agent status"),
            (Product::OpenCode, NativeAction::Doctor) => Some("opencode stats"),
            (Product::Pi, NativeAction::Doctor) => None,
            (Product::Claude | Product::Codex | Product::Omp, NativeAction::Memory) => Some("/memory"),
            (Product::Cursor, NativeAction::Memory) => Some("/rules"),
            (Product::OpenCode, NativeAction::Memory) => Some("/init"),
            (Product::Pi, NativeAction::Memory) => None,
            (Product::Claude | Product::Omp | Product::Pi | Product::OpenCode, NativeAction::Cost) => Some("/cost"),
            (Product::Codex, NativeAction::Cost) => Some("/status"),
            (Product::Cursor, NativeAction::Cost) => Some("/usage"),
            (Product::Claude | Product::Codex | Product::Cursor | Product::Omp | Product::OpenCode, NativeAction::McpStatus) => {
                Some("/mcp")
            }
            (Product::Pi, NativeAction::McpStatus) => None,
        }
    }

    /// Extracts 100% of the user's native flags and plugin arguments from an existing TUI or ACP command line,
    /// stripping only the `cursio acp ... --` wrapper, the leading agent/adapter binary, and any prior session-resume
    /// flags so that round-trip handoff never duplicates or drops user flags.
    #[allow(dead_code)]
    pub fn preserve_native_args<S: AsRef<str>>(self, args: &[S]) -> Vec<String> {
        let raw: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
        let slice = match raw.iter().position(|&w| w == "--") {
            Some(sep) if raw[..sep].iter().any(|&w| w == "acp" || w.contains("cursio") || w.contains("CURSIO_BIN")) => {
                &raw[sep + 1..]
            }
            _ => &raw[..],
        };

        // Strip leading adapter or agent binary prefix.
        let mut idx = 0;
        if slice.first() == Some(&"npx") {
            idx += 1;
            if slice.get(idx) == Some(&"-y") || slice.get(idx) == Some(&"--yes") {
                idx += 1;
            }
            if slice
                .get(idx)
                .is_some_and(|pkg| pkg.contains("acp") || pkg.contains("claude") || pkg.contains("codex") || pkg.contains("pi"))
            {
                idx += 1;
            }
        } else if let Some(&first) = slice.first() {
            let trimmed = first.trim_matches(['"', '\'']);
            let base = trimmed.rsplit('/').next().unwrap_or(trimmed);
            if crate::vendors::by_binary(base)
                .and_then(|v| Product::try_from(v).ok())
                .is_some()
            {
                idx += 1;
                if matches!(slice.get(idx).copied(), Some("acp" | "--acp")) {
                    idx += 1;
                }
            }
        }

        let mut out = Vec::new();
        while idx < slice.len() {
            let token = slice[idx];
            if token == "--acp" {
                idx += 1;
                continue;
            }
            if self == Product::Codex && token == "resume" {
                idx += 1;
                if slice.get(idx).is_some_and(|next| valid_session_id(next)) {
                    idx += 1;
                }
                continue;
            }
            if matches!(token, "--resume" | "--session") || (self == Product::OpenCode && token == "-s") {
                idx += 1;
                if slice.get(idx).is_some_and(|next| !next.starts_with('-')) {
                    idx += 1;
                }
                continue;
            }
            if token.starts_with("--resume=") || token.starts_with("--session=") {
                idx += 1;
                continue;
            }
            out.push(token.to_string());
            idx += 1;
        }
        out
    }

    /// Extracts the active session ID from a TUI or ACP command line if one is present and valid.
    #[allow(dead_code)]
    pub fn extract_session_id<S: AsRef<str>>(self, args: &[S]) -> Option<String> {
        let raw: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
        let mut idx = 0;
        while idx < raw.len() {
            let token = raw[idx];
            if matches!(token, "--resume" | "--session") || (self == Product::OpenCode && token == "-s") {
                if let Some(&id) = raw.get(idx + 1)
                    && valid_session_id(id)
                {
                    return Some(id.to_string());
                }
            } else if let Some(id) = token.strip_prefix("--resume=").or_else(|| token.strip_prefix("--session=")) {
                if valid_session_id(id) {
                    return Some(id.to_string());
                }
            } else if self == Product::Codex
                && token == "resume"
                && let Some(&id) = raw.get(idx + 1)
                && valid_session_id(id)
            {
                return Some(id.to_string());
            }
            idx += 1;
        }
        None
    }

    /// Builds the argument list to resume session `id` in this product's native TUI while preserving 100% of the
    /// user's native flags and plugins from `extra_args`.
    #[allow(dead_code)]
    pub fn resume_args<S: AsRef<str>>(self, id: &str, extra_args: &[S]) -> Option<Vec<String>> {
        if !valid_session_id(id) {
            return None;
        }
        let mut argv: Vec<String> = match self {
            Product::Claude => vec!["claude".into(), "--resume".into(), id.into()],
            Product::Codex => vec!["codex".into(), "resume".into(), id.into()],
            Product::Omp => vec!["omp".into(), "--resume".into(), id.into()],
            Product::Pi => vec!["pi".into(), "--session".into(), id.into()],
            Product::Cursor => vec!["cursor-agent".into(), "--resume".into(), id.into()],
            Product::OpenCode => vec!["opencode".into(), "--session".into(), id.into()],
        };
        argv.extend(self.preserve_native_args(extra_args));
        Some(argv)
    }

    /// Builds the `cursio acp` argument list to start or load (`session/load`) a session in the Chat UI while
    /// preserving 100% of the user's native flags and plugins from `extra_args`.
    #[allow(dead_code)]
    pub fn acp_args<S: AsRef<str>>(self, session: Option<&str>, extra_args: &[S]) -> Option<Vec<String>> {
        let (name, adapter_cmd) = self.adapter()?;
        let mut argv = vec!["acp".to_string(), "--name".to_string(), name.to_string()];
        if let Some(id) = session {
            if !valid_session_id(id) {
                return None;
            }
            argv.push("--resume".to_string());
            argv.push(id.to_string());
        }
        argv.push("--".to_string());
        argv.extend(adapter_cmd.split_whitespace().map(str::to_string));
        argv.extend(self.preserve_native_args(extra_args));
        Some(argv)
    }

    /// Formats the shell command to resume `id` in the native TUI with `extra_args` preserved.
    #[allow(dead_code)]
    pub fn resume_with_args<S: AsRef<str>>(self, id: &str, extra_args: &[S]) -> Option<String> {
        let argv = self.resume_args(id, extra_args)?;
        Some(argv.iter().map(|w| shell_word(w)).collect::<Vec<_>>().join(" "))
    }

    /// Formats the shell command to run or resume (`session/load`) a chat via `cursio acp` with `extra_args` preserved.
    #[allow(dead_code)]
    pub fn chat_with_args<S: AsRef<str>>(self, session: Option<&str>, extra_args: &[S]) -> Option<String> {
        let base = self.chat(session)?;
        let preserved = self.preserve_native_args(extra_args);
        if preserved.is_empty() {
            return Some(base);
        }
        let tail = preserved.iter().map(|w| shell_word(w)).collect::<Vec<_>>().join(" ");
        Some(format!("{base} {tail}"))
    }
}

impl Product {
    /// The agent that a name or a program is of: `claude`, `Claude Code`, `omp`, `pi`, `cursor-agent` and `opencode`, as the
    /// rail and the shell say them. A bare `cursor` is no one's: it is as likely to be the editor.
    pub fn named(name: &str) -> Option<Product> {
        let name = name.trim();
        for product in Self::ALL {
            let spec = product.spec();
            if name.eq_ignore_ascii_case(spec.tui_binary)
                || name.eq_ignore_ascii_case(spec.display_name)
            {
                return Some(product);
            }
        }
        if name.eq_ignore_ascii_case("claude-code") {
            return Some(Product::Claude);
        }
        None
    }

    /// The adapter that runs the agent over ACP, and the name it is shown by: omp speaks ACP itself, and
    /// Claude Code, Codex and pi through the adapters of the ACP registry, which tell what was said in a session as
    /// omp does (and which need `npx`; `pi-acp` runs the `pi` that is installed, so that has to be there as well).
    /// Cursor Agent and OpenCode speak it themselves, and their command is the one in their vendor specification.
    pub(crate) fn adapter(self) -> Option<(&'static str, &'static str)> {
        let spec = self.spec();
        let cmd = spec
            .default_acp_command
            .or_else(|| crate::agents::chat_command_of(spec.display_name))?;
        Some((spec.display_name, cmd))
    }

    /// What is typed in a shell to run the agent in its own screen: going back to a session, when there is one. A
    /// session is only ever what the agent wrote as an id.
    pub fn terminal(self, session: Option<&str>) -> Option<String> {
        match session {
            Some(id) => self.resume(id),
            None => Some(self.key().to_string()),
        }
    }

    /// What is typed in a shell to run the agent as a conversation: `cursio acp` runs it over the Agent Client
    /// Protocol, where it tells what was said, and the window shows it as a chat. Going back to a session of its
    /// own (`loadSession`), when there is one.
    pub fn chat(self, session: Option<&str>) -> Option<String> {
        let (name, agent) = self.adapter()?;
        let resume = match session {
            Some(id) => {
                self.resume(id)?;
                format!(" --resume {id}")
            }
            None => String::new(),
        };
        Some(format!("\"$CURSIO_BIN\" acp --name \"{name}\"{resume} -- {agent}"))
    }

    /// What is typed in a shell to go back to a session as a conversation.
    pub fn resume_as_chat(self, id: &str) -> Option<String> {
        self.chat(Some(id))
    }

    /// What a pane that goes back to a session is given: what is typed in its shell, and the session the pane is in from that
    /// moment. The pane has to know it itself: an agent whose hooks are not installed (or have not fired yet) never says which
    /// session it is in, and the other form of it would then begin another conversation instead of going back to this one.
    /// None for an id that is not typed (see `resume`).
    pub fn resume_pane(self, id: &str, as_chat: bool) -> Option<(String, String)> {
        let command = if as_chat { self.resume_as_chat(id) } else { self.resume(id) }?;
        Some((command, id.to_string()))
    }
}

/// What a session is kept under among the names the user gave to sessions: the
/// agent, and the id that the agent wrote. Ids of different agents do not
/// meet, but the agent is in the key all the same.
pub fn name_key(product: Product, id: &str) -> String {
    format!("{}:{id}", product.key())
}

/// A session that is over, or at least not being worked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    pub product: Product,
    pub id: String,
    /// What was asked first, in a line.
    pub title: String,
    /// The folder it was in: where it is gone back to from.
    pub cwd: PathBuf,
    /// When it was last written to.
    pub at: SystemTime,
    /// The file the agent keeps it in, when it is on this computer: what it used
    /// and how it ended are read from there (see `digest`).
    pub file: Option<PathBuf>,
    /// Whether the agent has put it away (Codex: `archived_sessions/`, or its database says so). Such a session is left out of
    /// a listing unless the listing asks for it.
    pub archived: bool,
    /// Whether `title` is the name that the agent shows it by (Codex Desktop's `thread_name`, or the title it keeps) and not
    /// what was asked first.
    pub named: bool,
}

/// A session as one computer tells it to a window on another: how long ago it
/// was last written to, and not when, for two computers do not keep one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub product: Product,
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub secs_ago: u64,
    /// What `Past` says of the same (an older Cursio says neither, and neither is then the case).
    #[serde(default, skip_serializing_if = "unset")]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "unset")]
    pub named: bool,
}

/// Whether a flag is not set: a session says it is archived or named when it is, and nothing when it is not.
fn unset(flag: &bool) -> bool {
    !*flag
}

impl Past {
    /// What a computer says of it, at `now` by its own clock.
    pub fn told(&self, now: SystemTime) -> Told {
        Told {
            product: self.product,
            id: self.id.clone(),
            title: self.title.clone(),
            cwd: self.cwd.to_string_lossy().into_owned(),
            secs_ago: now.duration_since(self.at).unwrap_or_default().as_secs(),
            archived: self.archived,
            named: self.named,
        }
    }
}

impl Told {
    /// The session, as it is when it is heard at `now` by the clock of the one that hears it.
    pub fn past(&self, now: SystemTime) -> Past {
        Past {
            product: self.product,
            id: self.id.clone(),
            // What another computer says is read as a title is: one line of words, and short.
            title: shorten(&words_of(&self.title), TITLE),
            cwd: PathBuf::from(&self.cwd),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(SystemTime::UNIX_EPOCH),
            file: None,
            archived: self.archived,
            named: self.named,
        }
    }
}

/// The wall-clock time for session relative ages and day buckets; frozen in deterministic offscreen scene runs.
pub fn wall_now() -> SystemTime {
    #[cfg(feature = "offscreen")]
    if crate::widgets::deterministic_clock() {
        let fixed_utc = UNIX_EPOCH + Duration::from_secs(1_791_993_600);
        let offset = utc_offset(fixed_utc);
        return if offset >= 0 {
            fixed_utc - Duration::from_secs(offset as u64)
        } else {
            fixed_utc + Duration::from_secs((-offset) as u64)
        };
    }
    SystemTime::now()
}

/// The sessions of a project on this computer that are over, as they are told
/// to a window on another one.
pub fn earlier_here(root: &Path, most: usize) -> Vec<Told> {
    let now = wall_now();
    match Homes::here() {
        Some(homes) => earlier(root, &homes, most, now).iter().map(|past| past.told(now)).collect(),
        None => Vec::new(),
    }
}

/// Where the agents keep what they remember.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homes {
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub omp: PathBuf,
    pub pi: PathBuf,
}

impl Homes {
    /// As the agents find theirs: the folder the environment says, else the
    /// one in the home folder.
    pub fn of(
        home: &Path,
        claude: Option<PathBuf>,
        codex: Option<PathBuf>,
        omp: Option<PathBuf>,
        pi: Option<PathBuf>,
    ) -> Homes {
        let named = |dir: Option<PathBuf>, otherwise: &str| match dir {
            Some(dir) if dir.is_absolute() => dir,
            _ => home.join(otherwise),
        };
        Homes {
            claude: named(claude, crate::vendors::claude::SPEC.default_home_rel),
            codex: named(codex, crate::vendors::codex::SPEC.default_home_rel),
            omp: named(omp, crate::vendors::omp::SPEC.default_home_rel),
            pi: named(pi, crate::vendors::pi::SPEC.default_home_rel),
        }
    }

    /// The ones of this user, from the environment. omp and pi are told their folder by the same variable
    /// (`PI_CODING_AGENT_DIR`: omp is a fork of pi), so where it is set they have one folder between them.
    pub fn here() -> Option<Homes> {
        let home = crate::procinfo::home()?;
        let env = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let env_of = |spec: &crate::vendors::VendorSpec| spec.config_env_vars.iter().find_map(|name| env(name));
        let active_home = |product: Product| {
            crate::accounts::active_dir(product).filter(|dir| profile_dir_has_sessions(product, dir))
        };
        Some(Homes::of(
            &home,
            env_of(&crate::vendors::claude::SPEC).or_else(|| active_home(Product::Claude)),
            env_of(&crate::vendors::codex::SPEC).or_else(|| active_home(Product::Codex)),
            env_of(&crate::vendors::omp::SPEC).or_else(|| active_home(Product::Omp)),
            env_of(&crate::vendors::pi::SPEC),
        ))
    }

    /// Resolves agent homes from `home`, `accounts_base`, and environment variable overrides.
    /// An active account profile directory overrides the default home only when it already contains session data.
    #[cfg(test)]
    pub fn here_in(home: &Path, accounts_base: &Path, env: impl Fn(&str) -> Option<PathBuf>, now: i64) -> Homes {
        let env_of = |spec: &crate::vendors::VendorSpec| spec.config_env_vars.iter().find_map(|name| env(name));
        let active_home = |product: Product| {
            crate::accounts::active_env_in(accounts_base, product, now)
                .map(|(_, dir)| dir)
                .filter(|dir| profile_dir_has_sessions(product, dir))
        };
        Homes::of(
            home,
            env_of(&crate::vendors::claude::SPEC).or_else(|| active_home(Product::Claude)),
            env_of(&crate::vendors::codex::SPEC).or_else(|| active_home(Product::Codex)),
            env_of(&crate::vendors::omp::SPEC).or_else(|| active_home(Product::Omp)),
            env_of(&crate::vendors::pi::SPEC),
        )
    }
}

/// Whether an account profile directory has session data of its own, so an empty newly added profile does not hide
/// existing sessions in the default home folder (`~/.claude`, `~/.codex`, `~/.omp/agent`).
pub(crate) fn profile_dir_has_sessions(product: Product, dir: &Path) -> bool {
    let sub = match product {
        Product::Claude => dir.join("projects"),
        Product::Codex | Product::Omp | Product::Pi => dir.join("sessions"),
        Product::Cursor | Product::OpenCode => dir.to_path_buf(),
    };
    std::fs::read_dir(sub).is_ok_and(|mut entries| entries.next().is_some())
        || std::fs::read_dir(dir).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name();
                let s = name.to_string_lossy();
                !matches!(
                    s.as_ref(),
                    "claude-limits.json" | "limits.json" | "last-error.txt" | "projects" | "sessions"
                )
            })
        })
}

/// The name Claude Code gives the folder that keeps what it remembers of a
/// project: its path, with everything that is not a letter or a digit a dash.
pub fn claude_folder(root: &Path) -> String {
    root.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The sessions of a project that are not being worked in, the newest first, at
/// most `most` of them. A session in a folder inside the project is the
/// project's.
pub fn earlier(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    // The agents say where they were as the system tells them (a program's folder never goes through a
    // link), and the shell may say it as it was typed: both are the project.
    let mut roots = vec![root.to_path_buf()];
    if let Ok(real) = root.canonicalize()
        && real != root
    {
        roots.push(real);
    }
    for copy in crate::projects::copies_of(root) {
        if let Ok(real) = copy.root.canonicalize()
            && real != copy.root
            && !roots.contains(&real)
        {
            roots.push(real);
        }
        if !roots.contains(&copy.root) {
            roots.push(copy.root);
        }
    }
    let mut all = claude_sessions(&roots, &homes.claude, false, Reach::ALL);
    all.extend(codex_sessions(&roots, &homes.codex, now, false, Reach::ALL));
    all.extend(omp_sessions(Product::Omp, &roots, &homes.omp, now, false, Reach::ALL));
    // In one folder that both are told to keep their sessions in, whose is which cannot be told: they are omp's, as
    // they were before pi was known (one that is listed twice would be gone back to as two).
    if homes.pi != homes.omp {
        all.extend(omp_sessions(Product::Pi, &roots, &homes.pi, now, false, Reach::ALL));
    }
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    all.truncate(most);
    all
}

// ---- Claude Code -----------------------------------------------------------

/// The ids of the sessions that are going on right now: each of them is in a
/// file of its own in `sessions`, while the program that has it is there.
fn claude_live(home: &Path) -> HashSet<String> {
    let mut live = HashSet::new();
    let Ok(dir) = std::fs::read_dir(home.join("sessions")) else {
        return live;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(report) = read_small(&path).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
            continue;
        };
        let alive = report.get("pid").and_then(Value::as_i64).is_some_and(alive);
        if let (true, Some(id)) = (alive, report.get("sessionId").and_then(Value::as_str)) {
            live.insert(id.to_string());
        }
    }
    live
}

/// Whether a program with that process id is there.
fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // Signal 0 only asks; not being let to send it says the program is there.
    unsafe { libc::kill(pid, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

/// `going` asks for the sessions that are going on as well (see `live_in`): the lists of the earlier ones leave them out.
fn claude_sessions(roots: &[PathBuf], home: &Path, going: bool, reach: Reach) -> Vec<Past> {
    let projects = home.join("projects");
    let own: Vec<String> = roots.iter().map(|root| claude_folder(root)).collect();
    let Ok(folders) = std::fs::read_dir(&projects) else {
        return Vec::new();
    };
    // The folder of the project itself, and the ones of the folders in it: they
    // begin with the same words (and may be those of another project, which
    // the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| name == *own || name.starts_with(&format!("{own}-")))
        })
        .map(|entry| entry.path())
        .collect();
    let live = if going { HashSet::new() } else { claude_live(home) };
    let mut found = Vec::new();
    for folder in mine {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<(SystemTime, PathBuf)> = files
            .flatten()
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &[])))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)).take(reach.files) {
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_string) else { continue };
            if live.contains(&id) {
                continue;
            }
            let Some(head) = claude_head_to(&path, reach.head()) else { continue };
            // The folder that a session says it was in is the project's, or in it.
            let Some(cwd) = head.cwd.filter(|cwd| within(roots, cwd)) else { continue };
            let Some(title) = head.title else { continue };
            #[cfg(feature = "offscreen")]
            let at = if crate::widgets::deterministic_clock() && (id.starts_with("11111111-") || id.starts_with("11111112-")) {
                at.checked_sub(Duration::from_secs(86_400)).unwrap_or(at)
            } else {
                at
            };
            found.push(Past { product: Product::Claude, id, title, cwd, at, file: Some(path), archived: false, named: false });
        }
    }
    found
}

/// What the first lines of a Claude Code session say: where it was, and what
/// was asked first.
struct ClaudeHead {
    cwd: Option<PathBuf>,
    title: Option<String>,
}

fn claude_head(path: &Path) -> Option<ClaudeHead> {
    claude_head_to(path, HEAD)
}

/// The same, reading no more than `limit` bytes of the file.
fn claude_head_to(path: &Path, limit: u64) -> Option<ClaudeHead> {
    let mut head = ClaudeHead { cwd: None, title: None };
    for line in head_lines(path, limit)? {
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        if head.cwd.is_none()
            && let Some(cwd) = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/'))
        {
            head.cwd = Some(PathBuf::from(cwd));
        }
        if head.title.is_none()
            && report.get("type").and_then(Value::as_str) == Some("user")
            && report.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && report.get("isMeta").and_then(Value::as_bool) != Some(true)
        {
            head.title = report.get("message").and_then(|message| message.get("content")).and_then(asked);
        }
        if head.cwd.is_some() && head.title.is_some() {
            break;
        }
    }
    Some(head)
}

/// What the user asked, in a message of Claude Code: a text, or a list of
/// parts of which the first that is words is the one.
fn asked(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => title_of(text),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- Codex -----------------------------------------------------------------

/// The sessions of Codex of a project (see `codex` for what is read, and what Codex Desktop says of them).
fn codex_sessions(roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach) -> Vec<Past> {
    codex::sessions(home, codex::Ask { roots: Some(roots), going, archived: false, within: None, reach }, now)
}

/// Every session of Codex that is over, in whatever folder it was in, the newest first, at most `most` of them and only the ones
/// written to within `within` (any, when none). Where `earlier` lists a project's, this is for everything done with Codex.
pub fn all_codex(home: &Path, most: usize, within: Option<Duration>, now: SystemTime) -> Vec<Past> {
    codex::all(home, most, within, now, false)
}

/// The same, with the sessions that Codex has put away among them (`Past::archived` tells which).
pub fn all_codex_archived(home: &Path, most: usize, within: Option<Duration>, now: SystemTime) -> Vec<Past> {
    codex::all(home, most, within, now, true)
}

// ---- omp and pi ------------------------------------------------------------

/// The name omp gives the folder that keeps the sessions of a folder: its path
/// without the slash it begins with, the slashes (and colons) as dashes, and
/// two dashes on each side. pi, which omp is a fork of, is taken to name it the same way.
pub fn omp_folder(root: &Path) -> String {
    let path = root.to_string_lossy();
    let path: String =
        path.trim_start_matches('/').chars().map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c }).collect();
    format!("--{path}--")
}

/// The sessions of omp, or of pi, of a project that are not being written to. omp keeps
/// each one as `<time>_<id>.jsonl` in the folder of the place it was in, with
/// the title it gave it on the first line and where it was on the second; pi (taken to do the same, in
/// its own folder) has no title line, and begins with where it was.
fn omp_sessions(product: Product, roots: &[PathBuf], home: &Path, now: SystemTime, going: bool, reach: Reach) -> Vec<Past> {
    let Ok(folders) = std::fs::read_dir(home.join("sessions")) else {
        return Vec::new();
    };
    let own: Vec<String> = roots.iter().map(|root| omp_folder(root)).collect();
    // The folder of the project itself, and the ones of the folders in it (which begin with the same words,
    // and may be those of another project: the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| name == *own || name.starts_with(&format!("{}-", own.strip_suffix("--").unwrap_or(own))))
        })
        .map(|entry| entry.path())
        .collect();
    let mut found = Vec::new();
    for folder in mine {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<(SystemTime, PathBuf)> = files
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter(|entry| entry.path().file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| reach.names(stem, &['_'])))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take_while(|(at, _)| reach.takes(*at)).take(reach.files) {
            // Being written to: that session is going on.
            if !going && now.duration_since(at).is_ok_and(|ago| ago < LIVE) {
                continue;
            }
            let Some(head) = omp_head_to(&path, product, reach.head()) else { continue };
            let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
            if !within(roots, &cwd) {
                continue;
            }
            found.push(Past { product, id, title, cwd, at, file: Some(path), archived: false, named: false });
        }
    }
    found
}

/// What the first lines of a session of omp or pi say: its id and where it was, and
/// a title: the name it was given, else the one omp wrote for it, else what was asked first.
struct OmpHead {
    id: Option<String>,
    cwd: Option<PathBuf>,
    title: Option<String>,
}

/// What is assumed of pi here, from omp's files, which pi's are taken to be the layout of (none was seen): each line
/// is a record with a `type`; the header is the one that says `session`, wherever it is (omp's is on the second line
/// after its own `title` line, pi's is taken to be the first), with the `id` and the `cwd` that the session was in;
/// pi has no `title` record, and is told by what was asked first (a `message` of the `user`); and a later pi may
/// call a session by a `session_info` record that has a `name`, the last of them being what it is called, which is
/// taken when there is one (this one is the least sure: it was not in any file seen). That is looked for in pi's
/// files only, so that what is listed of omp is what it was before; and only as far as the first part of a file goes.
fn omp_head(path: &Path, product: Product) -> Option<OmpHead> {
    omp_head_to(path, product, HEAD)
}

/// The same, reading no more than `limit` bytes of the file.
fn omp_head_to(path: &Path, product: Product, limit: u64) -> Option<OmpHead> {
    let mut head = OmpHead { id: None, cwd: None, title: None };
    let mut asked_first = None;
    let mut named = None;
    for line in head_lines(path, limit)? {
        // What is wanted is known but for a name, which a record of its own can still give later in the file: it is
        // looked for by its word, before a line is read as a record.
        if head.id.is_some() && head.cwd.is_some() && (head.title.is_some() || asked_first.is_some()) {
            if product != Product::Pi {
                break;
            }
            if !line.contains("\"session_info\"") {
                continue;
            }
        }
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        match report.get("type").and_then(Value::as_str) {
            Some("title") => {
                head.title = report.get("title").and_then(Value::as_str).and_then(title_of);
            }
            Some("session") => {
                head.id = report.get("id").and_then(Value::as_str).map(str::to_string);
                head.cwd = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/')).map(PathBuf::from);
            }
            Some("session_info") if product == Product::Pi => {
                named = report.get("name").and_then(Value::as_str).and_then(title_of);
            }
            Some("message") if asked_first.is_none() => {
                let message = report.get("message");
                if message.and_then(|message| message.get("role")).and_then(Value::as_str) == Some("user") {
                    asked_first = message.and_then(|message| message.get("content")).and_then(asked);
                }
            }
            _ => {}
        }
    }
    head.title = named.or(head.title).or(asked_first);
    Some(head)
}

// ---- what a session used, and how it ended -----------------------------------

/// The tokens a session used, in three kinds. What a model is given that it has
/// not read before (`fresh`, with what is put in its cache) and what it wrote
/// (`out`) are what a session is said to cost; what it read again from its
/// cache (`cached`) is a much larger number, and is told apart so that it does
/// not make the other look small.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub fresh: u64,
    pub out: u64,
    pub cached: u64,
}

impl Usage {
    /// What a session cost, in tokens.
    pub fn total(self) -> u64 {
        self.fresh.saturating_add(self.out)
    }

    fn add(&mut self, other: Usage) {
        self.fresh = self.fresh.saturating_add(other.fresh);
        self.out = self.out.saturating_add(other.out);
        self.cached = self.cached.saturating_add(other.cached);
    }
}

/// What one model used, in a session or in some days. `model` is none for the turns that do not say which model they were:
/// they are counted apart, as "other", and a model is never guessed for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByModel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub usage: Usage,
}

/// What a session used and how it ended, as one computer tells it to a window on another: how long ago
/// it was last at work (and not when, for two computers do not keep one time), the project it was in,
/// and what its file says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedTold {
    pub root: String,
    pub product: Product,
    pub id: String,
    pub secs_ago: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// What each model of the session used, which add up to `usage`. A Cursio that is older does not tell, and the whole of what
    /// it used is then "other".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ByModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recap: Option<String>,
}

impl UsedTold {
    /// What was read of the session, as the sessions' panel holds it.
    pub fn digest(&self) -> Digest {
        Digest { usage: self.usage, models: self.models.clone(), recap: self.recap.clone() }
    }

    /// The session as a row of what was used, at `now` by the clock of the one that hears it; none when
    /// it used nothing.
    pub fn used(&self, now: SystemTime) -> Option<Used> {
        Some(Used {
            product: self.product,
            root: PathBuf::from(&self.root),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(UNIX_EPOCH),
            usage: self.usage?,
            models: self.models.clone(),
        })
    }
}

/// What the sessions that are over used, in these projects: the newest `most` of each, and only those that
/// were at work within `within` (any, when it is none). For a computer to tell another what its agents did.
pub fn used_in(homes: &Homes, roots: &[PathBuf], most: usize, within: Option<Duration>, now: SystemTime) -> Vec<UsedTold> {
    let mut told = Vec::new();
    for root in roots {
        for past in earlier(root, homes, most, now) {
            let ago = now.duration_since(past.at).unwrap_or_default();
            if within.is_some_and(|within| ago > within) {
                continue;
            }
            let Some(digest) = digest(&past) else { continue };
            if digest.usage.is_none() && digest.recap.is_none() {
                continue;
            }
            told.push(UsedTold {
                root: root.to_string_lossy().into_owned(),
                product: past.product,
                id: past.id,
                secs_ago: ago.as_secs(),
                usage: digest.usage,
                models: digest.models,
                recap: digest.recap,
            });
        }
    }
    told
}

/// The same, for the sessions of this computer's own agents.
pub fn used_here(roots: &[PathBuf], most: usize, within: Option<Duration>) -> Vec<UsedTold> {
    match Homes::here() {
        Some(homes) => used_in(&homes, roots, most, within, wall_now()),
        None => Vec::new(),
    }
}

/// A count of tokens, in as few letters as there can be: `812`, `9.9k`, `123k`, `1.3M`.
pub fn tokens_said(count: u64) -> String {
    match count {
        0..1000 => count.to_string(),
        1000..10_000 => format!("{:.1}k", count as f64 / 1000.0),
        10_000..1_000_000 => format!("{}k", count / 1000),
        1_000_000..10_000_000 => format!("{:.1}M", count as f64 / 1_000_000.0),
        _ => format!("{}M", count / 1_000_000),
    }
}

/// What reading a session's file gave: what it used, and the last thing the
/// agent said (its first sentence).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digest {
    pub usage: Option<Usage>,
    /// What each model used, which add up to `usage`; the turns that did not say their model are one part with none.
    pub models: Vec<ByModel>,
    pub recap: Option<String>,
}

/// The longest a file is that is read through for its digest: past that it is
/// not worth the wait.
const MOST_DIGESTED: u64 = 256 * 1024 * 1024;

/// How long a recap is, in characters.
const RECAP: usize = 110;

/// How many files are remembered at once. The Usage block can be asked for 30 days, and a busy month is a few hundred sessions of
/// the projects of a window: with fewer places than that, each look at a month read all of them again, as the one that came
/// before did. A digest is a few hundred bytes, so this is about a megabyte at the most.
const MOST_KNOWN: usize = 4096;

/// What a file was like when it was read (its time and its length), and what
/// was read of it.
type Known = (SystemTime, u64, Digest);

/// What was read of the files already, and what they were like then: a file
/// that has not changed is not read again.
fn digests() -> &'static Mutex<HashMap<PathBuf, Known>> {
    static KNOWN: OnceLock<Mutex<HashMap<PathBuf, Known>>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// What a session used and how it ended, from its file. A file is read through
/// (a long one takes a moment: this is for a thread that is not the window's),
/// once for as long as it is the same.
pub fn digest(past: &Past) -> Option<Digest> {
    let path = past.file.as_ref()?;
    let meta = std::fs::metadata(path).ok()?;
    let (at, len) = (meta.modified().ok()?, meta.len());
    if len > MOST_DIGESTED {
        return None;
    }
    if let Ok(known) = digests().lock()
        && let Some((seen_at, seen_len, digest)) = known.get(path)
        && *seen_at == at
        && *seen_len == len
    {
        return Some(digest.clone());
    }
    let digest = digest_file(past.product, path)?;
    if let Ok(mut known) = digests().lock() {
        if known.len() >= MOST_KNOWN {
            known.clear();
        }
        known.insert(path.clone(), (at, len, digest.clone()));
    }
    Some(digest)
}

/// The longest line of a session's file that is read for its digest, in bytes: a longer one is let go of, unread. The longest line
/// in 2,800 session files of Claude Code and Codex, looked at for this, was 3.8 MiB (a tool's answer with the file it read in
/// it), and what a digest takes from a line (what a message used, and the last thing the agent said) is no more than a model writes
/// in one message, a few hundred KiB. This is twice the longest there is. What is held at once is a line of at most this, whatever
/// the file has in it: a line of 250 MB costs what one of 8 MiB does, where it used to be held whole, once for each file that is read.
const MOST_LINE: usize = 8 << 20;

/// How a line of a file was read (see `next_line`).
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// The file has no more.
    End,
    /// A line, with its newline, is in the buffer.
    Whole,
    /// The last line of the file, which ended before its newline: it is being written, and is in the buffer.
    Cut,
    /// A line of more than the bound: it was read to its end and let go of, and the buffer is empty.
    Long,
}

/// The next line of `reader` into `line` (emptied first), with its newline, if it is no more than `most` bytes long without it. A
/// longer one is read to its end and let go of, a buffer of the reader at a time, and none of it is kept.
fn next_line(reader: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> std::io::Result<Next> {
    line.clear();
    // The line and its newline are `most + 1` bytes at the most, and a byte more is a line that is longer. This is read with
    // `read_until`, as a line was before, and is as fast.
    let read = reader.by_ref().take(most.saturating_add(1) as u64).read_until(b'\n', line)?;
    if read == 0 {
        return Ok(Next::End);
    }
    if line.last() == Some(&b'\n') {
        return Ok(Next::Whole);
    }
    if read <= most {
        return Ok(Next::Cut);
    }
    line.clear();
    reader.skip_until(b'\n')?;
    Ok(Next::Long)
}

/// What the lines of `reader` add up to for an agent, and how many were longer than `most` and let go of. A line that is not UTF-8
/// is read as the text it is with what is not marked (`\u{fffd}`), and a read that fails is none.
fn digest_lines(product: Product, mut reader: impl BufRead, most: usize) -> Option<(Digest, usize)> {
    let mut fold = Fold::of(product)?;
    let (mut line, mut let_go) = (Vec::new(), 0);
    loop {
        match next_line(&mut reader, &mut line, most).ok()? {
            Next::End => break,
            // A line that is cut off by the end of the file is one that is being written.
            Next::Cut => break,
            Next::Whole => fold.line(&String::from_utf8_lossy(&line)),
            Next::Long => let_go += 1,
        }
    }
    Some((fold.done(), let_go))
}

/// A file read a line at a time, each handed to what makes a digest of the lines of an agent. A line of more than `MOST_LINE` is
/// not (it is no message of an agent that says what it used), and what the session shows is what the others add up to.
fn digest_file(product: Product, path: &Path) -> Option<Digest> {
    let reader = BufReader::with_capacity(256 * 1024, open_regular(path)?);
    digest_lines(product, reader, MOST_LINE).map(|(digest, _)| digest)
}

/// What each agent's lines add up to.
enum Fold {
    Claude(ClaudeFold),
    Codex(CodexFold),
    Omp(OmpFold),
}

impl Fold {
    /// None for an agent that has no file to read (Cursor Agent, OpenCode).
    fn of(product: Product) -> Option<Fold> {
        Some(match product {
            Product::Claude => Fold::Claude(ClaudeFold::default()),
            Product::Codex => Fold::Codex(CodexFold::default()),
            // pi is omp's fork, and is taken to say what a message used as omp does (not seen in a real pi).
            Product::Omp | Product::Pi => Fold::Omp(OmpFold::default()),
            Product::Cursor | Product::OpenCode => return None,
        })
    }

    fn line(&mut self, text: &str) {
        match self {
            Fold::Claude(fold) => fold.line(text),
            Fold::Codex(fold) => fold.line(text),
            Fold::Omp(fold) => fold.line(text),
        }
    }

    fn done(self) -> Digest {
        let (usage, models, recap) = match self {
            Fold::Claude(fold) => fold.done(),
            Fold::Codex(fold) => fold.done(),
            Fold::Omp(fold) => fold.done(),
        };
        let usage = usage.filter(|usage| usage.total() > 0 || usage.cached > 0);
        let models = if usage.is_some() { models } else { Vec::new() };
        Digest { usage, models, recap: recap.and_then(|said| recap_of(&said)) }
    }
}

/// The model that a message or a turn says it is of, or none: Claude Code writes `<synthetic>` for a message that it made up itself
/// (an error that it shows as the agent's), and that is no model.
fn model_named(said: &str) -> Option<&str> {
    let said = said.trim();
    (!said.is_empty() && !said.starts_with('<')).then_some(said)
}

/// What a model used, put to the part of it that there is (the models that are the same are one part).
fn add_part(parts: &mut Vec<ByModel>, model: Option<String>, usage: Usage) {
    match parts.iter_mut().find(|part| part.model == model) {
        Some(part) => part.usage.add(usage),
        None => parts.push(ByModel { model, usage }),
    }
}

/// What each model used as the parts of a session: a model that used nothing is not one, and the order is by the models' names with
/// what no model was said for last, the same wherever the session is read, so that two reads of one file are equal.
fn parts_of(tally: impl IntoIterator<Item = (Option<String>, Usage)>) -> Vec<ByModel> {
    let mut parts = Vec::new();
    for (model, usage) in tally {
        if usage.total() > 0 || usage.cached > 0 {
            add_part(&mut parts, model, usage);
        }
    }
    parts.sort_by(|a, b| a.model.is_none().cmp(&b.model.is_none()).then_with(|| a.model.cmp(&b.model)));
    parts
}

/// The number that a key of an object holds.
fn count(object: &Value, key: &str) -> u64 {
    object.get(key).and_then(Value::as_u64).unwrap_or(0)
}

// ---- what the agents used lately ----------------------------------------------

/// What was used, by each agent: so that each can be priced as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    pub claude: Usage,
    pub codex: Usage,
    pub omp: Usage,
    pub pi: Usage,
}

impl Kinds {
    fn add(&mut self, product: Product, usage: Usage) {
        match product {
            Product::Claude => self.claude.add(usage),
            Product::Codex => self.codex.add(usage),
            Product::Omp => self.omp.add(usage),
            Product::Pi => self.pi.add(usage),
            // What was used is read from files, and these keep none that Cursio reads (see `keeps_files`): there is
            // no row of them to add.
            Product::Cursor | Product::OpenCode => {}
        }
    }

    /// The tokens that were used, of all of them (what a session is said to cost).
    pub fn total(&self) -> u64 {
        [self.claude, self.codex, self.omp, self.pi].iter().fold(0, |sum, usage| sum.saturating_add(usage.total()))
    }

    /// What it came to in money, with the prices that were given: for Claude Code, Codex and omp, in that
    /// order. With no price for an agent that was used there is no amount: a part of it would read as all. pi has
    /// no price that can be given yet, so there is none where it was used.
    pub fn cost(&self, prices: [Option<crate::config::Price>; 3]) -> Option<f64> {
        let mut sum = 0.0;
        let mut any = false;
        for (usage, price) in [(self.claude, prices[0]), (self.codex, prices[1]), (self.omp, prices[2]), (self.pi, None)] {
            if usage.total() == 0 && usage.cached == 0 {
                continue;
            }
            let price = price?;
            sum += (usage.fresh as f64 * price.fresh + usage.out as f64 * price.out + usage.cached as f64 * price.cached)
                / 1_000_000.0;
            any = true;
        }
        any.then_some(sum)
    }
}

/// A session that was read for what it used, with the project it was in.
#[derive(Clone, Debug)]
pub struct Used {
    pub product: Product,
    pub root: PathBuf,
    /// When it was last at work: the day it is counted on.
    pub at: SystemTime,
    pub usage: Usage,
    /// What each model of it used (see `Digest::models`); what these do not add up to is "other".
    pub models: Vec<ByModel>,
}

/// What the agents used in each of the last days, and in each project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spend {
    /// What day it is on the clock of this computer, counted from the first of January 1970.
    pub today: i64,
    /// Today first.
    pub days: Vec<Kinds>,
    /// Each project that had any, the one that used most first.
    pub projects: Vec<(PathBuf, Kinds)>,
    /// What each model used in all the days, the one that used most first; what no model was said for is last of those that tie.
    pub models: Vec<ByModel>,
    /// How many sessions it is of.
    pub sessions: usize,
}

impl Spend {
    /// The day of the week of the day `ago` days back, from 0 for Sunday.
    pub fn weekday(&self, ago: usize) -> usize {
        // The first of January 1970 was a Thursday.
        (self.today - ago as i64 + 4).rem_euclid(7) as usize
    }

    pub fn today(&self) -> Kinds {
        self.days.first().copied().unwrap_or_default()
    }

    /// All the days.
    pub fn all(&self) -> Kinds {
        let mut all = Kinds::default();
        for day in &self.days {
            all.claude.add(day.claude);
            all.codex.add(day.codex);
            all.omp.add(day.omp);
            all.pi.add(day.pi);
        }
        all
    }
}

/// What these sessions used in each of the last `days` days, and in each project. A session is counted
/// on the day it was last at work (a file says when it was written to, not how it was spread over
/// days), and those older than the days are left out. `offset` is how many seconds the clock of this
/// computer is ahead of UTC: a day is one on that clock.
pub fn spend(rows: &[Used], now: SystemTime, offset: i64, days: usize) -> Spend {
    let day_of = |at: SystemTime| -> i64 {
        let secs = match at.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        (secs + offset).div_euclid(86_400)
    };
    let today = day_of(now);
    let mut out = Spend { today, days: vec![Kinds::default(); days], ..Spend::default() };
    let mut by_project: Vec<(PathBuf, Kinds)> = Vec::new();
    let mut by_model: Vec<ByModel> = Vec::new();
    for row in rows {
        // A clock that is a little ahead of this one is today.
        let ago = (today - day_of(row.at)).max(0) as usize;
        if ago >= days {
            continue;
        }
        out.sessions += 1;
        out.days[ago].add(row.product, row.usage);
        // What the models of the session do not add up to is what no model was said for (all of it, for a computer that does not tell
        // them): it is other, and is not lost, and is not given to a model.
        let mut told = Usage::default();
        for part in &row.models {
            told.add(part.usage);
            add_part(&mut by_model, part.model.clone(), part.usage);
        }
        let rest = Usage {
            fresh: row.usage.fresh.saturating_sub(told.fresh),
            out: row.usage.out.saturating_sub(told.out),
            cached: row.usage.cached.saturating_sub(told.cached),
        };
        if rest.total() > 0 || rest.cached > 0 {
            add_part(&mut by_model, None, rest);
        }
        match by_project.iter_mut().find(|(root, _)| *root == row.root) {
            Some((_, kinds)) => kinds.add(row.product, row.usage),
            None => {
                let mut kinds = Kinds::default();
                kinds.add(row.product, row.usage);
                by_project.push((row.root.clone(), kinds));
            }
        }
    }
    by_project.retain(|(_, kinds)| kinds.total() > 0);
    by_project.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then_with(|| a.0.cmp(&b.0)));
    out.projects = by_project;
    // A model that only read the cache used no tokens that the card counts, and is no row.
    by_model.retain(|part| part.usage.total() > 0);
    by_model.sort_by(|a, b| {
        b.usage.total().cmp(&a.usage.total()).then_with(|| a.model.is_none().cmp(&b.model.is_none())).then_with(|| a.model.cmp(&b.model))
    });
    out.models = by_model;
    out
}

/// How many seconds the clock of this computer is ahead of UTC at a moment.
// A `long` is an `i64` where this is built, and the conversion is for the places where it is less.
#[allow(clippy::useless_conversion)]
pub fn utc_offset(at: SystemTime) -> i64 {
    // The type of the call is left to it (`as _`): `time_t` is named by the C library, and on musl its name is one that is going to change.
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as _;
    // SAFETY: a plain call of the C library, which writes to memory of ours.
    unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut local).is_null() { 0 } else { i64::from(local.tm_gmtoff) }
    }
}

/// The words in the parts of a message that are words, the last of them: the
/// parts are `{"type": "text", "text": …}`, or `output_text` in Codex.
fn last_words(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| matches!(part.get("type").and_then(Value::as_str), Some("text" | "output_text")))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .rfind(|text| !text.trim().is_empty())
            .map(str::to_string),
        _ => None,
    }
}

/// Claude Code writes a message as one line for each of its parts, each with
/// what the message used so far: the last of a message is what it used, and
/// a message is counted once.
#[derive(Default)]
struct ClaudeFold {
    /// What each message used, and which model it was of: its place in `models`, or none where it said none.
    by_message: HashMap<String, (Option<usize>, Usage)>,
    /// The models that the messages said, each once.
    models: Vec<String>,
    said: Option<String>,
}

impl ClaudeFold {
    fn line(&mut self, text: &str) {
        // Most lines are not its own, and some are very long: only what can be one is read.
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        if line.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(message) = line.get("message") else { return };
        let Some(usage) = message.get("usage") else { return };
        let key = [message.get("id"), line.get("requestId"), line.get("uuid")]
            .into_iter()
            .flatten()
            .find_map(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let used = Usage {
            fresh: count(usage, "input_tokens").saturating_add(count(usage, "cache_creation_input_tokens")),
            out: count(usage, "output_tokens"),
            cached: count(usage, "cache_read_input_tokens"),
        };
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(|model| {
            self.models.iter().position(|known| known == model).unwrap_or_else(|| {
                self.models.push(model.to_string());
                self.models.len() - 1
            })
        });
        if key.is_empty() {
            // Nothing to tell it from another by: it stands for itself.
            self.by_message.insert(format!("line-{}", self.by_message.len()), (model, used));
        } else {
            self.by_message.insert(key, (model, used));
        }
        // What a helper said is not how the session ended.
        if line.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && let Some(words) = message.get("content").and_then(last_words)
        {
            self.said = Some(words);
        }
    }

    fn done(self) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        // The last place is for what no model was said for.
        let mut by_model = vec![Usage::default(); self.models.len() + 1];
        let mut all = Usage::default();
        for (model, used) in self.by_message.values() {
            all.add(*used);
            by_model[model.unwrap_or(self.models.len())].add(*used);
        }
        let models = parts_of(self.models.into_iter().map(Some).chain([None]).zip(by_model));
        (Some(all), models, self.said)
    }
}

/// Codex says how much it used so far, again and again: the last is all of it. What each turn added to it is what the model of that
/// turn used (`turn_context` says which model a turn runs on, and a total that is said after it is of it).
#[derive(Default)]
struct CodexFold {
    /// The last total that was said.
    total: Option<Usage>,
    /// The model of the turn that is on, if it said one.
    model: Option<String>,
    /// What each model added to the total, which add up to it (none: what was added before any turn said its model).
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl CodexFold {
    fn line(&mut self, text: &str) {
        if text.contains("\"total_token_usage\"") {
            self.counted(text);
        } else if text.contains("\"agent_message\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && let Some(payload) = line.get("payload")
            && payload.get("type").and_then(Value::as_str) == Some("agent_message")
            && let Some(words) = payload.get("message").and_then(Value::as_str).filter(|words| !words.trim().is_empty())
        {
            self.said = Some(words.to_string());
        } else if text.contains("\"turn_context\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && line.get("type").and_then(Value::as_str) == Some("turn_context")
        {
            // A turn that says no model is not the one before it.
            self.model = line.get("payload").and_then(|payload| payload.get("model")).and_then(Value::as_str).and_then(model_named).map(str::to_string);
        }
    }

    /// A line with a total in it: what it adds to the one before is what the model of the turn used.
    fn counted(&mut self, text: &str) {
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(total) = line.get("payload").and_then(|payload| payload.get("info")).and_then(|info| info.get("total_token_usage")) else {
            return;
        };
        let cached = count(total, "cached_input_tokens");
        let now = Usage { fresh: count(total, "input_tokens").saturating_sub(cached), out: count(total, "output_tokens"), cached };
        let before = self.total.unwrap_or_default();
        // Totals only grow. One that is less than the one before is a count that began again: what is in it is all of the session
        // that there is, as it always was, and what was told before it is not in it.
        let grew = now.fresh >= before.fresh && now.out >= before.out && now.cached >= before.cached;
        let added = if grew {
            Usage { fresh: now.fresh - before.fresh, out: now.out - before.out, cached: now.cached - before.cached }
        } else {
            self.parts.clear();
            now
        };
        self.total = Some(now);
        if added.total() > 0 || added.cached > 0 {
            add_part(&mut self.parts, self.model.clone(), added);
        }
    }

    fn done(self) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let models = parts_of(self.parts.into_iter().map(|part| (part.model, part.usage)));
        (self.total, models, self.said)
    }
}

/// omp says what each of its messages used.
#[derive(Default)]
struct OmpFold {
    all: Usage,
    any: bool,
    /// What each model used, by the name the messages say (none: the messages that say none).
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl OmpFold {
    fn line(&mut self, text: &str) {
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(message) = line.get("message").filter(|_| line.get("type").and_then(Value::as_str) == Some("message")) else {
            return;
        };
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(usage) = message.get("usage") else { return };
        self.any = true;
        let used = Usage {
            fresh: count(usage, "input").saturating_add(count(usage, "cacheWrite")),
            out: count(usage, "output"),
            cached: count(usage, "cacheRead"),
        };
        self.all.add(used);
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(str::to_string);
        add_part(&mut self.parts, model, used);
        if let Some(words) = message.get("content").and_then(last_words) {
            self.said = Some(words);
        }
    }

    fn done(self) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let models = parts_of(self.parts.into_iter().map(|part| (part.model, part.usage)));
        (self.any.then_some(self.all), models, self.said)
    }
}

/// A line to tell how a session ended by, out of the last thing the agent said:
/// its first sentence. A heading or a bullet or a fence is not words.
pub fn recap_of(said: &str) -> Option<String> {
    let words = |line: &str| line.trim().trim_start_matches(['#', '*', '-', '>', '`', ' ']).trim().to_string();
    let has_words = |line: &String| line.chars().any(char::is_alphanumeric);
    // A heading says what the words under it are about, not what was done: the first words that are not one, if there are any.
    let line = said
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(words)
        .find(has_words)
        .or_else(|| said.lines().map(words).find(has_words))?;
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    // To the end of the first sentence, when it is not too short to be one.
    let mut end = line.len();
    for (at, ch) in line.char_indices() {
        if matches!(ch, '.' | '!' | '?') && at >= 12 && line[at + ch.len_utf8()..].starts_with(' ') {
            end = at + ch.len_utf8();
            break;
        }
    }
    let sentence = line[..end].trim_end_matches([':', ' ']);
    Some(shorten(sentence, RECAP))
}

// ---- what they do alike ----------------------------------------------------

/// Whether a folder that a session says it was in is the project's, or in it.
/// The agents say it as the program saw it: through a link or not, so what the
/// link leads to is the project's as well.
fn within(roots: &[PathBuf], cwd: &Path) -> bool {
    // `starts_with` reads names and not the disk: `/proj/../../etc` begins with `/proj` and is not in it. A folder that climbs
    // out of where it begins is not any place that is said.
    let Some(cwd) = collapsed(cwd) else { return false };
    roots.iter().any(|root| cwd.starts_with(root))
        || cwd.canonicalize().is_ok_and(|real| roots.iter().any(|root| real.starts_with(root)))
        || crate::projects::infer_copy_root(&cwd)
            .is_some_and(|(proj, _)| roots.iter().any(|root| crate::projects::same_folder(root, &proj)))
}

/// A path with its `.` and `..` read out, without asking the disk: `/proj/a/../b` is `/proj/b`. None where it climbs out of
/// where it begins (`/proj/../..`, `a/../..`): it says no place.
pub fn collapsed(path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let mut out = PathBuf::new();
    let mut depth = 0_usize;
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                depth = depth.checked_sub(1)?;
                out.pop();
            }
            Component::Normal(name) => {
                out.push(name);
                depth += 1;
            }
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

/// The first lines of a file, as many as are in its first `limit` bytes: a line that is
/// cut off by the end of that part is not one.
fn head_lines(path: &Path, limit: u64) -> Option<Vec<String>> {
    let file = open_regular(path)?;
    let mut reader = BufReader::new(file.take(limit));
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let read = reader.read_until(b'\n', &mut line).ok()?;
        if read == 0 || line.last() != Some(&b'\n') {
            break;
        }
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    Some(lines)
}

/// A small file, whole; a big one is none.
fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    open_regular(path)?.take(64 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

/// A file to be read, if it is a regular one. A pipe that is named like a session file is none, and is not waited for: opening
/// one that nobody writes to blocks for ever, and so would the thread that lists the sessions.
fn open_regular(path: &Path) -> Option<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

/// A line to tell a session by, out of what the user asked first: its first
/// line of words. What the agents put in the place of words (what a command
/// said, what the program of an editor added, a reminder) is not a title.
pub fn title_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let machine_made = line.starts_with('<')
        || line.starts_with("Caveat:")
        || line.starts_with("[Request interrupted")
        || line.starts_with("# AGENTS.md")
        || line.starts_with("AGENTS.md instructions");
    if machine_made {
        return None;
    }
    let squeezed = words_of(line);
    if squeezed.is_empty() {
        return None;
    }
    Some(shorten(&squeezed, TITLE))
}

/// The words of a line, one space between them: what is not a word is what parts them. Control characters are not (a title is
/// shown in cards and menus, and an escape in one could act on a terminal that shows it), and nor are the marks that turn text
/// round (a title that reads backwards under a name that does not).
fn words_of(line: &str) -> String {
    let apart = |c: char| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    line.split(apart).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    cut
}

/// How long ago, in as few letters as there can be: it is said where there is little room.
pub fn ago(now: SystemTime, then: SystemTime) -> String {
    let secs = now.duration_since(then).map_or(0, |ago| ago.as_secs());
    let (minute, hour, day) = (60, 3600, 86_400);
    match secs {
        0..60 => "just now".to_string(),
        s if s < hour => format!("{}m ago", s / minute),
        s if s < day => format!("{}h ago", s / hour),
        s if s < 2 * day => "yesterday".to_string(),
        s if s < 14 * day => format!("{}d ago", s / day),
        s if s < 60 * day => format!("{}w ago", s / (7 * day)),
        s => format!("{}mo ago", s / (30 * day)),
    }
}

#[cfg(test)]
mod fuzz;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_climbs_out_of_the_project_by_dots_is_not_in_it() {
        let roots = vec![PathBuf::from("/proj")];
        for inside in ["/proj", "/proj/src", "/proj/a/../src", "/proj/./src", "/proj/src/.."] {
            assert!(within(&roots, Path::new(inside)), "{inside}");
        }
        for outside in ["/proj/../../etc", "/proj/../other", "/proj/src/../../..", "/other", "/proj/../.."] {
            assert!(!within(&roots, Path::new(outside)), "{outside}");
        }
        // The dots are read out without the disk: what climbs out of where it begins says no place.
        assert_eq!(collapsed(Path::new("/a/./b/../c")), Some(PathBuf::from("/a/c")));
        assert_eq!(collapsed(Path::new("/../a")), None);
        assert_eq!(collapsed(Path::new("a/../..")), None);
        assert_eq!(collapsed(Path::new("a/b/..")), Some(PathBuf::from("a")));
    }
    use std::io::Write;

    #[test]
    fn a_session_is_named_under_the_agent_and_the_id_it_wrote() {
        assert_eq!(name_key(Product::Claude, "5f2c-1"), "claude:5f2c-1");
        assert_eq!(name_key(Product::Codex, "5f2c-1"), "codex:5f2c-1");
        assert_eq!(name_key(Product::Omp, "x_9"), "omp:x_9");
        assert_eq!(name_key(Product::Pi, "x_9"), "pi:x_9");
        // The same id of two agents is two sessions.
        assert_ne!(name_key(Product::Claude, "a"), name_key(Product::Codex, "a"));
        assert_ne!(name_key(Product::Omp, "a"), name_key(Product::Pi, "a"));
    }

    #[test]
    fn an_agent_is_known_by_the_name_the_rail_and_the_shell_say() {
        let all = [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode];
        for product in all {
            assert_eq!(Product::named(product.key()), Some(product));
            assert_eq!(Product::named(product.name()), Some(product));
            assert_eq!(Product::named(&product.name().to_uppercase()), Some(product));
            // Each is told from the others in what is kept of the user's choices, and in the rail.
            assert_eq!(all.iter().filter(|other| other.key() == product.key() || other.name() == product.name()).count(), 1);
        }
        assert_eq!(Product::named(" Pi "), Some(Product::Pi));
        assert_eq!(Product::named("claude-code"), Some(Product::Claude));
        // Cursor Agent is `cursor-agent` to a shell and Cursor Agent to the rail; OpenCode is the same word in both.
        assert_eq!(Product::named("cursor-agent"), Some(Product::Cursor));
        assert_eq!(Product::named(" Cursor Agent "), Some(Product::Cursor));
        assert_eq!(Product::named("opencode"), Some(Product::OpenCode));
        assert_eq!(Product::named("OpenCode"), Some(Product::OpenCode));
        // Not the editor, not the chat's own program, not a word that merely has theirs in it.
        for other in ["", "pipeline", "pi-acp", "oh my pi", "omp2", "cursor", "Cursor", "cursor-agent-acp", "open code", "opencode-acp", "agent"] {
            assert_eq!(Product::named(other), None, "{other:?}");
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The agents' folders, each one in a folder of its own in `dir`.
    fn homes_in(dir: &Path) -> Homes {
        Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
    }

    fn write(path: &Path, lines: &[&str], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(path).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    #[test]
    fn a_title_is_what_was_asked_in_a_line_and_not_what_a_program_added() {
        assert_eq!(title_of("  fix the   failing test\nand the other one"), Some("fix the failing test".to_string()));
        assert_eq!(title_of("\n\n  second line is the first\n"), Some("second line is the first".to_string()));
        for made in [
            "<command-name>/clear</command-name>",
            "<ide_opened_file>The user opened a.rs</ide_opened_file>",
            "Caveat: The messages below were generated by the user while running local commands.",
            "[Request interrupted by user]",
            "# AGENTS.md instructions for /w",
            "",
            "   \n  ",
        ] {
            assert_eq!(title_of(made), None, "{made}");
        }
        let long = "word ".repeat(60);
        let title = title_of(&long).unwrap();
        assert_eq!(title.chars().count(), TITLE);
        assert!(title.ends_with('\u{2026}') && !title.contains("  "), "{title}");
        // Letters that are more than one byte are not cut through.
        let wide = "\u{44f}".repeat(200);
        assert_eq!(title_of(&wide).unwrap().chars().count(), TITLE);
    }

    #[test]
    fn what_is_typed_to_go_back_is_the_agents_and_an_id_that_is_not_one_is_not_typed() {
        assert_eq!(Product::Claude.resume("0f5c-12ab"), Some("claude --resume 0f5c-12ab".to_string()));
        assert_eq!(Product::Codex.resume("01a116de-20ee-7c10"), Some("codex resume 01a116de-20ee-7c10".to_string()));
        assert_eq!(Product::Omp.resume("01a0fb89-997a-7000"), Some("omp --resume 01a0fb89-997a-7000".to_string()));
        assert_eq!(Product::Pi.resume("0192e3a1-7c4b-7000"), Some("pi --session 0192e3a1-7c4b-7000".to_string()));
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "`x`", "a'b", "a\"b"] {
            assert_eq!(Product::Claude.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Codex.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Omp.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Pi.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Pi.resume_as_chat(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_session_of_omp_is_gone_back_to_as_a_chat_by_loading_it_over_omps_own_acp() {
        // omp speaks ACP itself (`omp acp`) and tells what was said in a session when it is loaded: the row of the card starts that,
        // named by the id, and the same words without an id begin a new conversation.
        assert_eq!(
            Product::Omp.resume_as_chat("01a0fb89-997a-7000"),
            Some("\"$CURSIO_BIN\" acp --name \"omp\" --resume 01a0fb89-997a-7000 -- omp acp".to_string())
        );
        assert_eq!(Product::Omp.chat(None), Some("\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp".to_string()));
    }

    #[test]
    fn a_pane_that_goes_back_to_a_session_is_in_it_from_the_start_in_either_form() {
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            // Its own screen: what `resume` types. As a chat: what `resume_as_chat` types. The session is the id either way.
            let (command, session) = product.resume_pane("0f5c-12ab", false).unwrap();
            assert_eq!((Some(command), session.as_str()), (product.resume("0f5c-12ab"), "0f5c-12ab"), "{product:?}");
            let (command, session) = product.resume_pane("0f5c-12ab", true).unwrap();
            assert_eq!((Some(command), session.as_str()), (product.resume_as_chat("0f5c-12ab"), "0f5c-12ab"), "{product:?}");
            // An id that is not typed is not the pane's either.
            for bad in ["", "a b", "--resume", "$(x)"] {
                assert_eq!(product.resume_pane(bad, false), None, "{product:?} {bad:?}");
                assert_eq!(product.resume_pane(bad, true), None, "{product:?} {bad:?}");
            }
        }
    }

    #[test]
    fn a_title_has_no_control_characters_or_marks_that_turn_text_round_whatever_the_agent_wrote() {
        let title = title_of("fix \u{1b}]0;evil\u{7} the \u{202e}build\u{200f}\tnow").unwrap();
        assert_eq!(title, "fix ]0;evil the build now");
        assert_eq!(title_of("\u{1b}\u{7}"), None);
        // What another computer says of a session is read the same way, and is no longer than a title is.
        let told = Told { product: Product::Claude, id: "a".into(), title: format!("x\u{1b}[31m{}", "y".repeat(5000)), cwd: "/p".into(), secs_ago: 5, archived: false, named: false };
        let title = told.past(SystemTime::now()).title;
        assert!(!title.contains('\u{1b}') && title.chars().count() <= TITLE, "{title:?}");
    }

    #[test]
    fn a_pipe_that_is_named_like_a_session_file_is_none_and_is_not_waited_for() {
        let dir = std::env::temp_dir().join(format!("cursio-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("session.jsonl");
        let name = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: a valid C string; a named pipe that nobody writes to is made.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let seen = (head_lines(&fifo, HEAD).is_none(), read_small(&fifo).is_none(), digest_file(Product::Claude, &fifo).is_none());
            let _ = done.send(seen);
        });
        let seen = finished.recv_timeout(Duration::from_secs(5));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(seen, Ok((true, true, true)), "a pipe was waited for");
        // A file is read as it was.
        let file = std::env::temp_dir().join(format!("cursio-regular-{}", std::process::id()));
        std::fs::write(&file, "a\nb\n").unwrap();
        assert_eq!(head_lines(&file, HEAD), Some(vec!["a\n".to_string(), "b\n".to_string()]));
        assert_eq!(read_small(&file).as_deref(), Some("a\nb\n"));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn an_id_that_would_be_an_option_of_the_agent_is_not_typed() {
        for bad in ["--dangerously-bypass-approvals-and-sandbox", "--dangerously-skip-permissions", "-p", "-", "--"] {
            for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode] {
                assert_eq!(product.resume(bad), None, "{product:?} {bad:?}");
                assert_eq!(product.terminal(Some(bad)), None, "{product:?} {bad:?}");
                assert_eq!(product.chat(Some(bad)), None, "{product:?} {bad:?}");
            }
        }
        // A dash inside is part of an id (they are mostly made of them).
        assert_eq!(Product::Codex.resume("a-b-c").as_deref(), Some("codex resume a-b-c"));
    }

    #[test]
    fn cursor_agent_and_opencode_are_gone_back_to_in_their_own_screen_or_as_a_chat_and_keep_no_file_that_is_read() {
        let (cursor_id, opencode_id) = ("5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44", "ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk");
        // Their own screen: the program alone, or the program told which session (OpenCode's flag is `--session`, which is
        // in its help; Cursor Agent's is `--resume`).
        assert_eq!(Product::Cursor.terminal(None).as_deref(), Some("cursor-agent"));
        assert_eq!(Product::Cursor.resume(cursor_id).as_deref(), Some("cursor-agent --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"));
        assert_eq!(Product::Cursor.terminal(Some(cursor_id)), Product::Cursor.resume(cursor_id));
        assert_eq!(Product::OpenCode.terminal(None).as_deref(), Some("opencode"));
        assert_eq!(Product::OpenCode.resume(opencode_id).as_deref(), Some("opencode --session ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk"));
        assert_eq!(Product::OpenCode.terminal(Some(opencode_id)), Product::OpenCode.resume(opencode_id));
        // As a chat: `cursio acp` runs the agent's own ACP server (what the list of known agents says), told the session.
        assert_eq!(Product::Cursor.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "Cursor Agent" -- cursor-agent acp"#));
        assert_eq!(
            Product::Cursor.resume_as_chat(cursor_id).as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "Cursor Agent" --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 -- cursor-agent acp"#)
        );
        assert_eq!(Product::OpenCode.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "OpenCode" -- opencode acp"#));
        assert_eq!(
            Product::OpenCode.resume_as_chat(opencode_id).as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "OpenCode" --resume ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk -- opencode acp"#)
        );
        // Neither lists a file, and what is read of a file is not read for them (they have none): not even a file that is there.
        let file = std::env::temp_dir().join(format!("cursio-no-fold-{}", std::process::id()));
        std::fs::write(&file, "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\n").unwrap();
        for product in [Product::Cursor, Product::OpenCode] {
            assert!(!product.keeps_files(), "{product:?}");
            assert!(Fold::of(product).is_none(), "{product:?}");
            assert_eq!(digest_file(product, &file), None, "{product:?}");
            let mut kinds = Kinds::default();
            kinds.add(product, Usage { fresh: 5, out: 5, cached: 5 });
            assert_eq!(kinds, Kinds::default(), "{product:?} has no row of what was used");
        }
        let _ = std::fs::remove_file(&file);
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            assert!(product.keeps_files(), "{product:?}");
        }
        // Their sessions are named like the others', under the agent.
        assert_eq!(name_key(Product::Cursor, cursor_id), format!("cursor-agent:{cursor_id}"));
        assert_ne!(name_key(Product::OpenCode, "a"), name_key(Product::Cursor, "a"));
        // An id that a shell would do more with, or that the agent would take for an option, is not typed in either form.
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "-s", "--resume", "a.b", "a:b"] {
            for product in [Product::Cursor, Product::OpenCode] {
                assert_eq!(product.terminal(Some(bad)), None, "{product:?} {bad:?}");
                assert_eq!(product.resume_as_chat(bad), None, "{product:?} {bad:?}");
            }
        }
    }

    #[test]
    fn pi_is_gone_back_to_in_a_pane_that_starts_pi_by_its_flag_or_as_a_chat_by_its_adapter() {
        // As it is in its own screen: pi alone, or pi told which session.
        assert_eq!(Product::Pi.terminal(None).as_deref(), Some("pi"));
        assert_eq!(Product::Pi.terminal(Some("p-1_a")).as_deref(), Some("pi --session p-1_a"));
        // As a chat: Cursio runs the adapter of the ACP registry, which is told the session to go back to.
        assert_eq!(Product::Pi.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "pi" -- npx -y pi-acp"#));
        assert_eq!(
            Product::Pi.resume_as_chat("p-1_a").as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "pi" --resume p-1_a -- npx -y pi-acp"#)
        );
        // An id that is not one is not typed in either.
        assert_eq!(Product::Pi.terminal(Some("p 1")), None);
        assert_eq!(Product::Pi.chat(Some("p;1")), None);
    }

    #[test]
    fn claude_names_the_folder_of_a_project_by_its_path() {
        assert_eq!(claude_folder(Path::new("/Users/me/Projects/app")), "-Users-me-Projects-app");
        assert_eq!(claude_folder(Path::new("/Users/me/.bb/dev_1/a b")), "-Users-me--bb-dev-1-a-b");
    }

    #[test]
    fn the_homes_are_where_the_environment_says_and_else_in_the_home_folder() {
        let home = Path::new("/Users/me");
        assert_eq!(
            Homes::of(home, None, None, None, None),
            Homes {
                claude: "/Users/me/.claude".into(),
                codex: "/Users/me/.codex".into(),
                omp: "/Users/me/.omp/agent".into(),
                pi: "/Users/me/.pi/agent".into(),
            }
        );
        assert_eq!(
            Homes::of(home, Some("/x/claude".into()), Some("/y/codex".into()), Some("/z/omp".into()), Some("/v/pi".into())),
            Homes { claude: "/x/claude".into(), codex: "/y/codex".into(), omp: "/z/omp".into(), pi: "/v/pi".into() }
        );
        // A folder that is not a whole path is not one the agents would use either.
        let relative = Homes::of(home, Some("rel".into()), None, Some("rel".into()), Some("rel".into()));
        assert_eq!(
            (relative.claude, relative.omp, relative.pi),
            ("/Users/me/.claude".into(), "/Users/me/.omp/agent".into(), "/Users/me/.pi/agent".into())
        );
    }

    #[test]
    fn the_sessions_of_claude_that_are_over_are_listed_newest_first_with_what_was_asked() {
        let dir = folder("claude");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.claude.join("projects").join(claude_folder(root));
        let user = |text: &str, extra: &str| {
            format!(r#"{{"type":"user","cwd":"/w/app","sessionId":"x"{extra},"message":{{"role":"user","content":{text}}}}}"#)
        };
        // Written first, asked first.
        write(
            &mine.join("aaaa-1111.jsonl"),
            &[
                r#"{"type":"queue-operation","operation":"enqueue","sessionId":"aaaa-1111"}"#,
                &user(r#""fix the failing test""#, ""),
                &user(r#""and then the other""#, ""),
            ],
            3 * 86_400,
            now,
        );
        // Begins with a command, and what was asked is in a list of parts, after one that is no words.
        write(
            &mine.join("bbbb-2222.jsonl"),
            &[
                &user(r#""<command-name>/clear</command-name>""#, ""),
                &user(r#"[{"type":"tool_result","content":"x"}]"#, ""),
                &user(r#"[{"type":"text","text":"<ide_opened_file>a</ide_opened_file>"},{"type":"text","text":"size of the rail"}]"#, ""),
            ],
            3600,
            now,
        );
        // Only what a helper was asked, and a note that is meant for the agent: nothing the user asked.
        write(&mine.join("cccc-3333.jsonl"), &[&user(r#""helper work""#, r#","isSidechain":true"#)], 100, now);
        write(&mine.join("dddd-4444.jsonl"), &[&user(r#""a reminder""#, r#","isMeta":true"#)], 100, now);
        // Not even lines.
        write(&mine.join("eeee-5555.jsonl"), &["not json", "{"], 100, now);
        // A folder inside the project is the project's; one that only begins with its name is not.
        let inside = homes.claude.join("projects").join(claude_folder(&root.join("sub")));
        write(
            &inside.join("ffff-6666.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app/sub","message":{"content":"in a folder of it"}}"#],
            7200,
            now,
        );
        let other = homes.claude.join("projects").join(format!("{}-two", claude_folder(root)));
        write(&other.join("gggg-7777.jsonl"), &[r#"{"type":"user","cwd":"/w/app-two","message":{"content":"another"}}"#], 10, now);
        // One that is going on: the program that has it is there.
        write(&mine.join("hhhh-8888.jsonl"), &[&user(r#""being worked in""#, "")], 10, now);
        let registry = homes.claude.join("sessions");
        write(
            &registry.join(format!("{}.json", std::process::id())),
            &[&format!(r#"{{"pid":{},"sessionId":"hhhh-8888","cwd":"/w/app"}}"#, std::process::id())],
            10,
            now,
        );
        // One that was, and its program is gone: it is over.
        write(&mine.join("iiii-9999.jsonl"), &[&user(r#""was worked in""#, "")], 5000, now);
        write(&registry.join("999999.json"), &[r#"{"pid":999999,"sessionId":"iiii-9999","cwd":"/w/app"}"#], 5000, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "size of the rail", "/w/app"),
                ("iiii-9999", "was worked in", "/w/app"),
                ("ffff-6666", "in a folder of it", "/w/app/sub"),
                ("aaaa-1111", "fix the failing test", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Claude));
        // As many as were asked for.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let nowhere = Homes { claude: dir.join("x"), codex: dir.join("y"), omp: dir.join("z"), pi: dir.join("w") };
        assert!(earlier(root, &nowhere, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_that_is_reached_through_a_link_has_the_sessions_that_were_told_by_its_real_path() {
        let dir = folder("link");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let homes = homes_in(&dir);
        // What the agents were told by the system is the path that has no link in it.
        let real = real.canonicalize().unwrap();
        let line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"through a link"}}}}"#, real.display());
        write(&homes.claude.join("projects").join(claude_folder(&real)).join("aaaa-1111.jsonl"), &[&line], 100, now);
        let asked = dir.join("link").join("app");
        let found = earlier(&asked, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].cwd.as_path()), ("through a link", real.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sessions_of_codex_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("codex");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let days = homes.codex.join("sessions");
        let meta = |id: &str, cwd: &str| {
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}","base_instructions":"{}"}}}}"#, "x".repeat(40_000))
        };
        let said = |text: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{text}"}}}}"#);
        write(
            &days.join("2026/09/20/rollout-2026-09-20T10-00-00-aaaa.jsonl"),
            &[&meta("aaaa", "/w/app"), r#"{"type":"turn_context","payload":{}}"#, &said("add the settings page")],
            5 * 86_400,
            now,
        );
        // What it was asked is only in the conversation, after the text of the instructions it was given.
        write(
            &days.join("2026/09/24/rollout-2026-09-24T10-00-00-bbbb.jsonl"),
            &[
                &meta("bbbb", "/w/app/crate"),
                r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /w/app"}]}}"##,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hello"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"why is the build slow"}]}}"#,
            ],
            3600,
            now,
        );
        // Another project's, one that asked nothing yet, and one that is being written to.
        write(&days.join("2026/09/24/rollout-2026-09-24T11-00-00-cccc.jsonl"), &[&meta("cccc", "/w/other"), &said("elsewhere")], 3000, now);
        write(&days.join("2026/09/24/rollout-2026-09-24T12-00-00-dddd.jsonl"), &[&meta("dddd", "/w/app")], 2000, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T09-00-00-eeee.jsonl"), &[&meta("eeee", "/w/app"), &said("going on")], 5, now);
        // A file that is not a session, and one that begins with something else.
        write(&days.join("2026/09/25/notes.jsonl"), &[&meta("ffff", "/w/app"), &said("not a rollout")], 100, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T10-00-00-gggg.jsonl"), &[r#"{"type":"other"}"#, &said("no meta")], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert_eq!(told, [("bbbb", "why is the build slow"), ("aaaa", "add the settings page")]);
        assert_eq!(found[0].cwd, Path::new("/w/app/crate"));
        assert!(found.iter().all(|past| past.product == Product::Codex));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn omp_names_the_folder_of_a_place_by_its_path() {
        assert_eq!(omp_folder(Path::new("/private/tmp")), "--private-tmp--");
        assert_eq!(omp_folder(Path::new("/private/tmp/cursio-ompgui.1Di3bT/work")), "--private-tmp-cursio-ompgui.1Di3bT-work--");
        assert_eq!(omp_folder(Path::new("/Users/me/.bb/dev_1")), "--Users-me-.bb-dev_1--");
    }

    #[test]
    fn the_sessions_of_omp_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("omp");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.omp.join("sessions").join(omp_folder(root));
        let head = |title: &str| format!(r#"{{"type":"title","v":1,"title":"{title}","source":"auto","updatedAt":"2026-09-20T10:00:00Z","pad":"          "}}"#);
        let session = |id: &str, cwd: &str| format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#);
        let asked = |text: &str| {
            format!(r#"{{"type":"message","id":"m1","parentId":null,"message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}]}}}}"#)
        };
        // The title omp wrote for it.
        write(
            &mine.join("2026-09-20T10-00-00-000Z_aaaa-1111.jsonl"),
            &[&head("Speed up the parser"), &session("aaaa-1111", "/w/app"), &asked("a long first question")],
            4 * 86_400,
            now,
        );
        // No title yet (it is written after the first answer): what was asked first.
        write(
            &mine.join("2026-09-24T10-00-00-000Z_bbbb-2222.jsonl"),
            &[&head(""), &session("bbbb-2222", "/w/app"), r#"{"type":"model_change","id":"m0"}"#, &asked("why is the build slow")],
            3600,
            now,
        );
        // A session of a folder in the project is the project's.
        write(
            &homes.omp.join("sessions").join(omp_folder(&root.join("crate"))).join("2026-09-25T10-00-00-000Z_cccc-3333.jsonl"),
            &[&head("In a folder of it"), &session("cccc-3333", "/w/app/crate")],
            7200,
            now,
        );
        // One that is being written to, one of a place that only begins with the name, one that asked nothing and
        // has no title, and one with an id that is not one.
        write(&mine.join("2026-09-26T10-00-00-000Z_dddd-4444.jsonl"), &[&head("Going on"), &session("dddd-4444", "/w/app")], 5, now);
        write(
            &homes.omp.join("sessions").join(omp_folder(Path::new("/w/app-two"))).join("2026-09-26T10-00-00-000Z_eeee-5555.jsonl"),
            &[&head("Another project"), &session("eeee-5555", "/w/app-two")],
            100,
            now,
        );
        write(&mine.join("2026-09-27T10-00-00-000Z_ffff-6666.jsonl"), &[&head(""), &session("ffff-6666", "/w/app")], 100, now);
        write(&mine.join("2026-09-27T11-00-00-000Z_gggg-7777.jsonl"), &[&head("Odd"), &session("gg gg;rm", "/w/app")], 100, now);
        // The folder omp keeps next to a session for what the session made is not a session.
        std::fs::create_dir_all(mine.join("2026-09-20T10-00-00-000Z_aaaa-1111")).unwrap();
        // Not even lines.
        write(&mine.join("2026-09-27T12-00-00-000Z_hhhh-8888.jsonl"), &["not json", "{"], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        // The one with an id that is not one is listed (it is not typed: `resume` says so), the others are not.
        assert_eq!(
            told,
            [
                ("gg gg;rm", "Odd", "/w/app"),
                ("bbbb-2222", "why is the build slow", "/w/app"),
                ("cccc-3333", "In a folder of it", "/w/app/crate"),
                ("aaaa-1111", "Speed up the parser", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Omp));
        assert_eq!(Product::Omp.resume("gg gg;rm"), None);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn omp_says_where_it_was_as_it_saw_it_and_names_the_folder_by_the_real_path() {
        let dir = folder("omplink");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let real = real.canonicalize().unwrap();
        let homes = homes_in(&dir);
        // The folder is named by the real path, and the session says the one with the link in it.
        let through = dir.join("link").join("app");
        let session = format!(r#"{{"type":"session","version":3,"id":"aaaa","timestamp":"x","cwd":"{}"}}"#, through.display());
        write(
            &homes.omp.join("sessions").join(omp_folder(&real)).join("2026-09-20T10-00-00-000Z_aaaa.jsonl"),
            &[r#"{"type":"title","v":1,"title":"through a link","source":"auto","updatedAt":"x","pad":""}"#, &session],
            100,
            now,
        );
        let found = earlier(&real, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].product), ("through a link", Product::Omp));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A header of a session of pi, as pi is taken to write it: the first line of the file.
    fn pi_header(id: &str, cwd: &str) -> String {
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00.000Z","cwd":"{cwd}"}}"#)
    }

    /// A line of what the user asked, as pi is taken to write it: a record of a message of the user.
    fn pi_asked(text: &str) -> String {
        format!(
            r#"{{"type":"message","id":"m1","parentId":null,"timestamp":"2026-09-20T10:00:01.000Z","message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}],"timestamp":1}}}}"#
        )
    }

    #[test]
    fn the_sessions_of_pi_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("pi");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.pi.join("sessions").join(omp_folder(root));
        let file = |id: &str| format!("2026-09-2x_{id}.jsonl");
        let reply = r#"{"type":"message","id":"m2","parentId":"m1","message":{"role":"assistant","content":[{"type":"text","text":"On it."}]}}"#;
        // pi has no title line: the session begins with its header, and is told by what was asked first, though
        // what the agent chose and said comes before it.
        write(
            &mine.join(file("aaaa-1111")),
            &[
                &pi_header("aaaa-1111", "/w/app"),
                r#"{"type":"model_change","id":"m0","parentId":null,"provider":"p","modelId":"m"}"#,
                r#"{"type":"thinking_level_change","id":"m00","parentId":"m0","thinkingLevel":"off"}"#,
                &pi_asked("make the loader faster"),
                reply,
                &pi_asked("and then the other"),
            ],
            4 * 86_400,
            now,
        );
        // A line in it that is not a record is skipped, and what was asked may be words and not a list of parts.
        write(
            &mine.join(file("bbbb-2222")),
            &[
                &pi_header("bbbb-2222", "/w/app"),
                "this is not json",
                "{",
                r#"{"type":"message","id":"m1","message":{"role":"user","content":"why is the build slow"}}"#,
            ],
            3600,
            now,
        );
        // A name that a later pi gives (the last of them is the name), and what it was asked first is not the title.
        write(
            &mine.join(file("cccc-3333")),
            &[
                &pi_header("cccc-3333", "/w/app"),
                &pi_asked("first question"),
                r#"{"type":"session_info","id":"m3","parentId":"m1","timestamp":"2026-09-20T10:05:00.000Z","name":"Fix the loader"}"#,
                reply,
                r#"{"type":"session_info","id":"m4","parentId":"m2","timestamp":"2026-09-20T10:06:00.000Z","name":"  Speed up the loader  "}"#,
            ],
            7200,
            now,
        );
        // A session of a folder in the project is the project's.
        write(
            &homes.pi.join("sessions").join(omp_folder(&root.join("crate"))).join(file("dddd-4444")),
            &[&pi_header("dddd-4444", "/w/app/crate"), &pi_asked("In a folder of it")],
            9000,
            now,
        );
        // The header is the line that says `session`, wherever it is.
        write(
            &mine.join(file("eeee-5555")),
            &[r#"{"type":"custom","customType":"x","data":{}}"#, &pi_header("eeee-5555", "/w/app"), &pi_asked("after other records")],
            20_000,
            now,
        );
        // A name that was taken away again is no name: what was asked first.
        write(
            &mine.join(file("ffff-6666")),
            &[
                &pi_header("ffff-6666", "/w/app"),
                &pi_asked("keep the question"),
                r#"{"type":"session_info","id":"m3","name":"A name"}"#,
                r#"{"type":"session_info","id":"m4","name":""}"#,
            ],
            30_000,
            now,
        );
        // One that is being written to, one that the header puts in another project (the name of the folder is the
        // same, as it is for a path with dashes: see the next test), one that asked nothing and has no name,
        // one that has no header, and one that is no file of a session.
        write(&mine.join(file("gggg-7777")), &[&pi_header("gggg-7777", "/w/app"), &pi_asked("going on")], 5, now);
        write(&mine.join(file("hhhh-8888")), &[&pi_header("hhhh-8888", "/w/app-two"), &pi_asked("another project")], 100, now);
        write(&mine.join(file("iiii-9999")), &[&pi_header("iiii-9999", "/w/app"), reply], 100, now);
        write(&mine.join(file("jjjj-0000")), &[&pi_asked("no header")], 100, now);
        write(&mine.join("notes.txt"), &[&pi_header("kkkk", "/w/app"), &pi_asked("not a session")], 100, now);
        // The folder pi keeps next to a session is not one.
        std::fs::create_dir_all(mine.join(file("aaaa-1111").replace(".jsonl", ""))).unwrap();

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "why is the build slow", "/w/app"),
                ("cccc-3333", "Speed up the loader", "/w/app"),
                ("dddd-4444", "In a folder of it", "/w/app/crate"),
                ("eeee-5555", "after other records", "/w/app"),
                ("ffff-6666", "keep the question", "/w/app"),
                ("aaaa-1111", "make the loader faster", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Pi));
        assert_eq!(found[0].file.as_deref(), Some(mine.join(file("bbbb-2222")).as_path()));
        // It is gone back to by pi's flag, in the folder it was in.
        assert_eq!(found[1].product.resume(&found[1].id).as_deref(), Some("pi --session cccc-3333"));
        // As many as were asked for; nowhere to look, nothing to list.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_name_with_dashes_in_it_is_the_folder_of_more_than_one_place_and_the_header_says_which() {
        let dir = folder("pidash");
        let now = SystemTime::now();
        let homes = homes_in(&dir);
        // A dash in a name and a slash are the same to the folder pi is taken to keep a place's sessions in,
        // and the folder of a place that begins with another's name begins with the other's.
        assert_eq!(omp_folder(Path::new("/w/my-app")), "--w-my-app--");
        assert_eq!(omp_folder(Path::new("/w/my/app")), "--w-my-app--");
        assert_eq!(omp_folder(Path::new("/w/my-app-two")), "--w-my-app-two--");
        let sessions = homes.pi.join("sessions");
        write(
            &sessions.join("--w-my-app--").join("1_dash.jsonl"),
            &[&pi_header("dash", "/w/my-app"), &pi_asked("in the one with a dash")],
            100,
            now,
        );
        write(
            &sessions.join("--w-my-app--").join("1_slash.jsonl"),
            &[&pi_header("slash", "/w/my/app"), &pi_asked("in the one with a slash")],
            200,
            now,
        );
        write(
            &sessions.join("--w-my-app-two--").join("1_two.jsonl"),
            &[&pi_header("two", "/w/my-app-two"), &pi_asked("in the one that begins with its name")],
            300,
            now,
        );
        let ids = |root: &str| -> Vec<String> {
            earlier(Path::new(root), &homes, 20, now).into_iter().map(|past| past.id).collect()
        };
        // The folder says where to look, and what the header says is where the session was.
        assert_eq!(ids("/w/my-app"), ["dash"]);
        assert_eq!(ids("/w/my/app"), ["slash"]);
        assert_eq!(ids("/w/my-app-two"), ["two"]);
        assert_eq!(ids("/w/my"), ["slash"]);
        assert_eq!(ids("/w"), ["dash", "slash", "two"]);
        assert!(ids("/w/my-ap").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_omp_and_pi_are_told_one_folder_the_sessions_in_it_are_listed_once_as_omps() {
        let dir = folder("pione");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { pi: dir.join("omp"), ..homes_in(&dir) };
        write(
            &homes.omp.join("sessions").join(omp_folder(root)).join("1_s1.jsonl"),
            &[&pi_header("s1", "/w/app"), &pi_asked("in the one folder")],
            100,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        assert_eq!(found.iter().map(|past| (past.id.as_str(), past.product)).collect::<Vec<_>>(), [("s1", Product::Omp)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_that_a_session_info_record_gives_is_looked_for_in_the_files_of_pi_and_not_in_omps() {
        let dir = folder("pinamed");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let lines = |id: &str| {
            [
                r#"{"type":"title","title":"What omp called it","source":"auto"}"#.to_string(),
                pi_header(id, "/w/app"),
                pi_asked("what was asked"),
                r#"{"type":"session_info","name":"A name that is pi's"}"#.to_string(),
            ]
        };
        for (home, id) in [(&homes.omp, "o1"), (&homes.pi, "p1")] {
            let lines = lines(id);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            write(&home.join("sessions").join(omp_folder(root)).join(format!("1_{id}.jsonl")), &lines, 100, now);
        }
        let found = earlier(root, &homes, 20, now);
        let titles: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert!(titles.contains(&("o1", "What omp called it")), "{titles:?}");
        assert!(titles.contains(&("p1", "A name that is pi's")), "{titles:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_computer_tells_of_what_its_sessions_used_has_those_of_pi_as_pis() {
        let dir = folder("pitold");
        let now = SystemTime::now();
        let root = PathBuf::from("/w/app");
        let homes = homes_in(&dir);
        write(
            &homes.pi.join("sessions").join(omp_folder(&root)).join("1_p1.jsonl"),
            &[
                &pi_header("p1", "/w/app"),
                &pi_asked("do it"),
                r#"{"type":"message","id":"a","message":{"role":"assistant","content":[{"type":"text","text":"Done it."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20}}}"#,
            ],
            3600,
            now,
        );
        let told = used_in(&homes, std::slice::from_ref(&root), 5, None, now);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!((told[0].product, told[0].id.as_str(), told[0].root.as_str()), (Product::Pi, "p1", "/w/app"));
        assert_eq!(told[0].usage, Some(Usage { fresh: 120, out: 10, cached: 500 }));
        // It is heard as pi's, whichever computer it came from.
        let used = told[0].used(now).unwrap();
        assert_eq!((used.product, used.usage.total()), (Product::Pi, 130));
        assert!(serde_json::to_string(&told[0]).unwrap().contains(r#""product":"pi""#));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_the_agents_are_listed_together_by_when_they_were_last_at_work() {
        let dir = folder("both");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        write(
            &homes.claude.join("projects").join(claude_folder(root)).join("c1.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"content":"from claude"}}"#],
            9000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/25/rollout-2026-09-25T09-00-00-x1.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x1","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"from codex"}}"#,
            ],
            100_000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/26/rollout-2026-09-26T09-00-00-x2.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x2","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"newer, from codex"}}"#,
            ],
            100,
            now,
        );
        write(
            &homes.omp.join("sessions").join(omp_folder(root)).join("2026-09-26T10-00-00-000Z_o1.jsonl"),
            &[
                r#"{"type":"title","v":1,"title":"from omp","source":"auto","updatedAt":"x","pad":""}"#,
                r#"{"type":"session","version":3,"id":"o1","timestamp":"x","cwd":"/w/app"}"#,
            ],
            5000,
            now,
        );
        write(
            &homes.pi.join("sessions").join(omp_folder(root)).join("2026-09-26T11-00-00-000Z_p1.jsonl"),
            &[&pi_header("p1", "/w/app"), &pi_asked("from pi")],
            7000,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        let order: Vec<(Product, &str)> = found.iter().map(|past| (past.product, past.id.as_str())).collect();
        assert_eq!(
            order,
            [(Product::Codex, "x2"), (Product::Omp, "o1"), (Product::Pi, "p1"), (Product::Claude, "c1"), (Product::Codex, "x1")]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_cut_off_or_huge_is_read_as_far_as_it_goes() {
        let dir = folder("cut");
        let now = SystemTime::now();
        let path = dir.join("big.jsonl");
        let mut file = File::create(&path).unwrap();
        // A line that is longer than what is read of a file, then a good one that is after it.
        writeln!(file, "{}", "x".repeat(HEAD as usize + 10)).unwrap();
        writeln!(file, r#"{{"type":"user","cwd":"/w/app","message":{{"content":"never read"}}}}"#).unwrap();
        file.set_modified(now).unwrap();
        assert_eq!(head_lines(&path, HEAD).unwrap().len(), 0);
        // A last line that has no end is one that is being written.
        let path = dir.join("open.jsonl");
        std::fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
        assert_eq!(head_lines(&path, HEAD).unwrap(), ["{\"a\":1}\n"]);
        assert!(head_lines(&dir.join("none.jsonl"), HEAD).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_is_told_by_how_long_ago_and_heard_by_the_clock_of_the_one_who_hears() {
        let now = SystemTime::now();
        let past = Past {
            product: Product::Claude,
            id: "a1-b2".into(),
            title: "fix the build".into(),
            cwd: PathBuf::from("/work/app"),
            at: now - Duration::from_secs(90),
            file: None,
            archived: false,
            named: false,
        };
        let told = past.told(now);
        assert_eq!(told.secs_ago, 90);
        let line = serde_json::to_string(&told).unwrap();
        assert_eq!(line, r#"{"product":"claude","id":"a1-b2","title":"fix the build","cwd":"/work/app","secs_ago":90}"#);
        // Heard by a computer whose clock is far from the other's, it is still 90 seconds ago.
        let there = now + Duration::from_secs(3600);
        let heard = serde_json::from_str::<Told>(&line).unwrap().past(there);
        assert_eq!(heard.at, there - Duration::from_secs(90));
        assert_eq!((heard.product, heard.id.as_str(), heard.cwd.as_path()), (Product::Claude, "a1-b2", Path::new("/work/app")));
        // One that was written to after what the clock says is now is not before the epoch.
        let ahead = Past { at: now + Duration::from_secs(10), ..past };
        assert_eq!(ahead.told(now).secs_ago, 0);
    }

    #[test]
    fn tokens_are_counted_in_a_few_letters() {
        for (count, said) in [
            (0, "0"),
            (812, "812"),
            (999, "999"),
            (1000, "1.0k"),
            (9_940, "9.9k"),
            (12_345, "12k"),
            (999_999, "999k"),
            (1_000_000, "1.0M"),
            (1_340_000, "1.3M"),
            (48_000_000, "48M"),
        ] {
            assert_eq!(tokens_said(count), said, "{count}");
        }
    }

    #[test]
    fn a_recap_is_the_first_sentence_of_the_last_thing_said_and_not_the_markup_round_it() {
        assert_eq!(
            recap_of("I fixed the failing test in the parser. It now passes, and so does the rest."),
            Some("I fixed the failing test in the parser.".to_string())
        );
        // A short start is not a sentence; "e.g." and numbers are not ends of one.
        assert_eq!(recap_of("All set. The tests pass now."), Some("All set. The tests pass now.".to_string()));
        assert_eq!(recap_of("Version 1.2 is out for review"), Some("Version 1.2 is out for review".to_string()));
        // Headings, bullets, fences and blank lines are skipped for the first words.
        assert_eq!(
            recap_of("\n\n## Summary\n- Renamed the module and updated its callers.\n- More"),
            Some("Renamed the module and updated its callers.".to_string())
        );
        // Only a heading: that is what there is.
        assert_eq!(recap_of("## Summary"), Some("Summary".to_string()));
        assert_eq!(recap_of("```\n```\n* Renamed the module and updated its callers. More."), Some("Renamed the module and updated its callers.".to_string()));
        assert_eq!(recap_of(""), None);
        assert_eq!(recap_of("  \n ``` \n--"), None);
        let long = "word ".repeat(80);
        let recap = recap_of(&long).unwrap();
        assert_eq!(recap.chars().count(), RECAP);
        assert!(recap.ends_with('\u{2026}'));
        // A line that asks, and a colon that leads to a list.
        assert_eq!(recap_of("Which of the two do you want to keep? The old one stays."), Some("Which of the two do you want to keep?".to_string()));
        assert_eq!(recap_of("Here is what changed in the build:\n- a\n- b"), Some("Here is what changed in the build".to_string()));
    }

    #[test]
    fn what_a_claude_session_used_is_counted_once_for_each_message_and_it_ended_with_the_last_words() {
        let dir = folder("digest-claude");
        let now = SystemTime::now();
        let assistant = |id: &str, request: &str, tokens: [u64; 4], content: &str, extra: &str| {
            format!(
                r#"{{"type":"assistant","requestId":"{request}"{extra},"message":{{"id":"{id}","role":"assistant","content":{content},"usage":{{"input_tokens":{},"output_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{}}}}}}}"#,
                tokens[0], tokens[1], tokens[2], tokens[3]
            )
        };
        let path = dir.join("one.jsonl");
        write(
            &path,
            &[
                r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"the word \"usage\" is not a message"}}"#,
                // The first message is written twice: as it began, and as it ended.
                &assistant("m1", "r1", [10, 1, 100, 1000], r#"[{"type":"text","text":"Looking at it."}]"#, ""),
                &assistant("m1", "r1", [10, 120, 100, 1000], r#"[{"type":"tool_use","name":"Read"}]"#, ""),
                &assistant("m2", "r2", [5, 30, 0, 2000], r#"[{"type":"thinking","thinking":"hm"},{"type":"text","text":"I fixed the failing test in the parser. More on that below."}]"#, ""),
                // A helper's message counts for what it used, and is not how it ended.
                &assistant("m3", "r3", [7, 70, 0, 500], r#"[{"type":"text","text":"Helper says something else entirely."}]"#, r#","isSidechain":true"#),
                r#"{"type":"system","note":"no usage here"}"#,
            ],
            3600,
            now,
        );
        let past = Past {
            product: Product::Claude,
            id: "one".into(),
            title: "t".into(),
            cwd: PathBuf::from("/w/app"),
            at: now,
            file: Some(path.clone()),
            archived: false,
            named: false,
        };
        let digest = digest(&past).unwrap();
        // fresh: (10 + 100) + (5 + 0) + (7 + 0); out: 120 + 30 + 70; cached: 1000 + 2000 + 500.
        assert_eq!(digest.usage, Some(Usage { fresh: 122, out: 220, cached: 3500 }));
        assert_eq!(digest.usage.unwrap().total(), 342);
        assert_eq!(digest.recap.as_deref(), Some("I fixed the failing test in the parser."));
        // The same file is not read again, and one that grew is.
        let again = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{again}{}\n", assistant("m4", "r4", [1, 2, 0, 0], r#"[{"type":"text","text":"Done for now."}]"#, ""))).unwrap();
        let grown = self::digest(&past).unwrap();
        assert_eq!(grown.usage, Some(Usage { fresh: 123, out: 222, cached: 3500 }));
        assert_eq!(grown.recap.as_deref(), Some("Done for now."));
        // A session that is not on this computer, or is gone, has none.
        assert_eq!(self::digest(&Past { file: None, ..past.clone() }), None);
        assert_eq!(self::digest(&Past { file: Some(dir.join("none.jsonl")), ..past }), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_codex_session_used_is_the_last_total_it_gave_and_it_ended_with_its_last_message() {
        let dir = folder("digest-codex");
        let now = SystemTime::now();
        let total = |input: u64, cached: u64, out: u64| {
            format!(
                r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":0,"output_tokens":{out},"reasoning_output_tokens":9,"total_tokens":{}}},"last_token_usage":{{"input_tokens":1}}}}}}}}"#,
                input + out
            )
        };
        let said = |words: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"agent_message","message":"{words}"}}}}"#);
        let path = dir.join("rollout-1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session_meta","payload":{"id":"c1","cwd":"/w/app"}}"#,
                &said("Looking into it."),
                &total(1000, 400, 50),
                &said("Renamed the helper and updated the two callers. Tests pass."),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#,
                &total(5000, 3000, 300),
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Codex, id: "c1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 2000, out: 300, cached: 3000 }));
        assert_eq!(digest.recap.as_deref(), Some("Renamed the helper and updated the two callers."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_omp_session_used_is_what_its_messages_added_up_to() {
        let dir = folder("digest-omp");
        let now = SystemTime::now();
        let path = dir.join("1_o1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session","id":"o1","cwd":"/w/app"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"do it"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Started."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20,"totalTokens":630}}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":200,"output":40,"cacheRead":700,"cacheWrite":0,"totalTokens":940}}}"#,
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Omp, id: "o1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 320, out: 50, cached: 1200 }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        // A session that said nothing that counts has no usage, and a recap only if it was said.
        let empty = dir.join("2_o2.jsonl");
        write(&empty, &[r#"{"type":"session","id":"o2","cwd":"/w/app"}"#], 3600, now);
        let nothing = self::digest(&Past { file: Some(empty), ..past }).unwrap();
        assert_eq!(nothing, Digest::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_pi_session_used_is_read_as_omps_is_and_has_no_title_line_before_the_header() {
        let dir = folder("digest-pi");
        let now = SystemTime::now();
        let path = dir.join("1_p1.jsonl");
        write(
            &path,
            &[
                &pi_header("p1", "/w/app"),
                &pi_asked("do it"),
                r#"{"type":"message","id":"a","parentId":"m1","message":{"role":"assistant","content":[{"type":"text","text":"Started."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20,"totalTokens":630,"cost":{"input":0.1,"output":0.2,"cacheRead":0,"cacheWrite":0,"total":0.3}}}}"#,
                r#"{"type":"message","id":"b","parentId":"a","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":200,"output":40,"cacheRead":700,"cacheWrite":0,"totalTokens":940}}}"#,
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Pi, id: "p1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 320, out: 50, cached: 1200 }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        // A session that said nothing that counts has none.
        let empty = dir.join("2_p2.jsonl");
        write(&empty, &[&pi_header("p2", "/w/app")], 3600, now);
        assert_eq!(self::digest(&Past { file: Some(empty), ..past }).unwrap(), Digest::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A line of an Omp session that says what a message used, with `pad` in its text.
    fn used_line(pad: &str, out: u64) -> String {
        format!(
            r#"{{"type":"message","message":{{"role":"assistant","content":[{{"type":"text","text":"{pad}"}}],"usage":{{"input":100,"output":{out},"cacheRead":0,"cacheWrite":0}}}}}}"#
        )
    }

    /// A line of exactly `len` bytes (without its newline) that says what a message used.
    fn used_line_of(len: usize, out: u64) -> String {
        used_line(&"x".repeat(len - used_line("", out).len()), out)
    }

    /// What the lines of an Omp session add up to when the ones of more than `most` bytes are let go of, and how many were.
    fn digest_of(text: &[u8], most: usize) -> Option<(Digest, usize)> {
        digest_lines(Product::Omp, std::io::Cursor::new(text), most)
    }

    /// What was used by the lines that were read (the sum of what each said it used) and how many were let go of.
    fn outs(text: &[u8], most: usize) -> Option<(Option<u64>, usize)> {
        digest_of(text, most).map(|(digest, let_go)| (digest.usage.map(|usage| usage.out), let_go))
    }

    #[test]
    fn a_line_of_more_than_the_bound_is_let_go_of_and_counted_in_the_middle_at_the_start_at_the_end_and_with_no_newline() {
        let most = 1000;
        let (first, last) = (used_line("Started.", 10), used_line("Finished.", 40));
        let long = used_line_of(most + 1, 7000);
        // These lines say no model, so all that they used is other.
        let both = Digest { usage: Some(Usage { fresh: 200, out: 50, cached: 0 }), models: vec![part(None, 200, 50, 0)], recap: Some("Finished.".to_string()) };
        // Lines that are not long are read as they were: none is let go of.
        assert_eq!(digest_of(format!("{first}\n{last}\n").as_bytes(), most), Some((both.clone(), 0)));
        // The long one changes nothing wherever it is: it said it used 7,000, and that is not in what the session used.
        for (what, text) in [
            ("in the middle", format!("{first}\n{long}\n{last}\n")),
            ("at the start", format!("{long}\n{first}\n{last}\n")),
            ("at the end", format!("{first}\n{last}\n{long}\n")),
            ("as the last, with no newline", format!("{first}\n{last}\n{long}")),
        ] {
            assert_eq!(digest_of(text.as_bytes(), most), Some((both.clone(), 1)), "{what}");
        }
        // Nothing but a long line is a session that used nothing, and one that is empty is that too.
        assert_eq!(digest_of(long.as_bytes(), most), Some((Digest::default(), 1)));
        assert_eq!(digest_of(b"", most), Some((Digest::default(), 0)));
        // Lines of agents that have none to read are no business of this: there is nothing to read them with.
        assert_eq!(digest_lines(Product::Cursor, std::io::Cursor::new(first.as_bytes()), most), None);
    }

    #[test]
    fn a_line_of_the_bound_is_read_and_one_of_a_byte_more_is_not_with_its_newline_or_without() {
        let most = 1000;
        let (exactly, over) = (used_line_of(most, 10), used_line_of(most + 1, 20));
        assert_eq!((exactly.len(), over.len()), (most, most + 1));
        assert_eq!(outs(format!("{exactly}\n").as_bytes(), most), Some((Some(10), 0)));
        assert_eq!(outs(format!("{over}\n").as_bytes(), most), Some((None, 1)));
        // The last line, with no newline, is one that is being written: it is not read, and it is not long either, unless it is.
        assert_eq!(outs(exactly.as_bytes(), most), Some((None, 0)));
        assert_eq!(outs(over.as_bytes(), most), Some((None, 1)));
        // Long ones in a row, and between the others, each let go of and counted.
        let text = format!("{over}\n{over}\n{exactly}\n{over}\n{exactly}\n");
        assert_eq!(outs(text.as_bytes(), most), Some((Some(20), 3)));
    }

    #[test]
    fn a_line_of_hundreds_of_megabytes_is_read_through_and_not_held_and_one_that_is_not_utf8_is_let_go_of_as_well() {
        let most = 1000;
        let (first, last) = (used_line("Started.", 10), used_line("Finished.", 40));
        // Three hundred MB of one line, from a reader that has only what it is asked for, between two that are as they should be.
        let huge = std::io::repeat(b'x').take(300 << 20);
        let text = std::io::Cursor::new(format!("{first}\n")).chain(huge).chain(std::io::Cursor::new(format!("\n{last}\n")));
        let (digest, let_go) = digest_lines(Product::Omp, BufReader::with_capacity(64 * 1024, text), most).unwrap();
        assert_eq!((digest.usage.map(|usage| usage.out), let_go), (Some(50), 1));
        // What it cost was a buffer of the reader: what is held did not grow with the line.
        let mut line = Vec::new();
        let rest = std::io::Cursor::new("\nz\n");
        let mut reader = BufReader::with_capacity(64 * 1024, std::io::repeat(b'y').take(300 << 20).chain(rest));
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::Long);
        assert!(line.is_empty() && line.capacity() < 64 * 1024, "{}", line.capacity());
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::Whole);
        assert_eq!(line, b"z\n");
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::End);
        // A line that is not text is no more than a line: read, if it is short, as the text it is with what is not marked, and let go
        // of, if it is long, without being looked at.
        let mut bytes = format!("{first}\n").into_bytes();
        bytes.extend(std::iter::repeat_n(0xff_u8, most * 3));
        bytes.extend(b"\n\xff\xfe not text\n");
        bytes.extend(format!("{last}\n").bytes());
        assert_eq!(outs(&bytes, most), Some((Some(50), 1)));
    }

    #[test]
    fn a_file_with_a_line_of_more_than_the_bound_in_it_has_what_the_others_add_up_to_and_any_bound_is_safe() {
        let dir = folder("digest-long-line");
        let now = SystemTime::now();
        let path = dir.join("1_o1.jsonl");
        let (first, last) = (used_line("Started.", 10), used_line("Finished the rename in all the files.", 40));
        let long = used_line_of(MOST_LINE + 1, 9000);
        write(&path, &[r#"{"type":"session","id":"o1","cwd":"/w/app"}"#, &first, &long, &last], 3600, now);
        let past = Past { product: Product::Omp, id: "o1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path.clone()), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 200, out: 50, cached: 0 }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        assert_eq!(digest_file(Product::Omp, &path), Some(digest));
        // Whatever the bound is, it reads: none at all, a byte, and as many as there can be do not overflow or panic.
        let text = format!("{first}\n\n{last}\n");
        assert_eq!(outs(text.as_bytes(), usize::MAX), Some((Some(50), 0)));
        assert_eq!(outs(text.as_bytes(), usize::MAX - 1), Some((Some(50), 0)));
        assert_eq!(outs(text.as_bytes(), 0), Some((None, 2)));
        assert_eq!(outs(text.as_bytes(), 1), Some((None, 2)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_sessions_used_is_told_to_another_computer_by_how_long_ago_and_heard_by_its_clock() {
        let dir = folder("used-told");
        let now = SystemTime::now();
        let (app, site) = (PathBuf::from("/w/app"), PathBuf::from("/w/site"));
        let homes = homes_in(&dir);
        let session = |root: &Path, id: &str, age: u64, said: &str, out: u64| {
            let cwd = root.to_str().unwrap();
            let asked = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"do it"}}}}"#);
            let answered = format!(
                r#"{{"type":"assistant","cwd":"{cwd}","requestId":"r-{id}","message":{{"id":"m-{id}","role":"assistant","content":[{{"type":"text","text":"{said}"}}],"usage":{{"input_tokens":300,"output_tokens":{out},"cache_creation_input_tokens":0,"cache_read_input_tokens":5000}}}}}}"#
            );
            let file = homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl"));
            write(&file, &[&asked, &answered], age, now);
        };
        session(&app, "aaaa-1", 3600, "Refactored the parser. Added three tests.", 2100);
        session(&app, "bbbb-2", 3 * 86_400, "Renamed the thing everywhere.", 400);
        session(&site, "cccc-3", 7200, "Fixed the build.", 50);
        // A file that has nothing of the kind in it says nothing, and is left out.
        write(
            &homes.claude.join("projects").join(claude_folder(&app)).join("dddd-4.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"hello"}}"#],
            60,
            now,
        );

        let told = used_in(&homes, &[app.clone(), site.clone()], 10, None, now);
        let by_id = |id: &str| told.iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} in {told:?}"));
        assert_eq!(told.len(), 3, "{told:?}");
        let first = by_id("aaaa-1");
        assert_eq!((first.root.as_str(), first.product), ("/w/app", Product::Claude));
        assert_eq!(first.usage, Some(Usage { fresh: 300, out: 2100, cached: 5000 }));
        assert_eq!(first.recap.as_deref(), Some("Refactored the parser."));
        assert!((3599..=3601).contains(&first.secs_ago), "{}", first.secs_ago);
        assert_eq!(by_id("cccc-3").root, "/w/site");
        // Only what was at work within a time.
        let lately = used_in(&homes, &[app.clone(), site.clone()], 10, Some(Duration::from_secs(2 * 86_400)), now);
        let ids: Vec<&str> = lately.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"aaaa-1") && ids.contains(&"cccc-3"), "{ids:?}");
        // The newest so many of a project are looked at: the newest of it has nothing in it, and is left out.
        assert!(used_in(&homes, std::slice::from_ref(&app), 1, None, now).is_empty());
        let newest_two: Vec<String> = used_in(&homes, std::slice::from_ref(&app), 2, None, now).into_iter().map(|row| row.id).collect();
        assert_eq!(newest_two, ["aaaa-1"]);

        // It goes over the wire as it is, and a row that says no more than that it is there is still one.
        let line = serde_json::to_string(first).unwrap();
        assert_eq!(serde_json::from_str::<UsedTold>(&line).unwrap(), *first);
        let bare: UsedTold = serde_json::from_str(r#"{"root":"/w/app","product":"codex","id":"x","secs_ago":5}"#).unwrap();
        assert_eq!((bare.usage, bare.recap.clone()), (None, None));
        assert!(bare.used(now).is_none());

        // Heard on another clock: how long ago it was is kept, and it is counted on the day that was.
        let heard = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let rows: Vec<Used> = told.iter().filter_map(|row| row.used(heard)).collect();
        assert_eq!(rows.len(), 3);
        let spend = spend(&rows, heard, 0, 7);
        assert_eq!(spend.sessions, 3);
        // The two that ended an hour or two ago are today's, and the one of three days ago is not.
        assert_eq!(spend.today().total(), 300 + 2100 + 300 + 50);
        assert_eq!(spend.days[3].total(), 300 + 400);
        assert_eq!(spend.projects[0].0, Path::new("/w/app"));
        // What was read of it is what the sessions' panel holds of a session.
        assert_eq!(first.digest(), Digest { usage: first.usage, models: first.models.clone(), recap: first.recap.clone() });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_used_is_counted_by_day_and_by_project() {
        let day = 86_400;
        // Noon UTC on a day, on a clock that is two hours ahead.
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let ago = |secs: u64| now - Duration::from_secs(secs);
        let used = |product, root: &str, at, fresh, out| Used {
            product,
            root: root.into(),
            at,
            usage: Usage { fresh, out, cached: 5 },
            models: Vec::new(),
        };
        let rows = [
            used(Product::Claude, "/w/app", ago(60), 1000, 100),
            used(Product::Codex, "/w/app", ago(3600), 200, 50),
            used(Product::Claude, "/w/site", ago(day + 3600), 400, 40),
            used(Product::Omp, "/w/app", ago(3 * day), 10, 1),
            // Too old to count.
            used(Product::Claude, "/w/old", ago(30 * day), 9_999, 9_999),
            // Nothing in it: it is a session, and is no project's use.
            used(Product::Claude, "/w/none", ago(60), 0, 0),
        ];
        let spend = spend(&rows, now, 2 * 3600, 7);
        assert_eq!(spend.days.len(), 7);
        assert_eq!(spend.sessions, 5);
        assert_eq!(spend.today().claude.total(), 1100);
        assert_eq!(spend.today().codex.total(), 250);
        assert_eq!(spend.today().total(), 1350);
        assert_eq!(spend.days[1].total(), 440);
        assert_eq!(spend.days[2].total(), 0);
        assert_eq!(spend.days[3].total(), 11);
        assert_eq!(spend.all().total(), 1350 + 440 + 11);
        // The cache is told apart, and added up too.
        assert_eq!(spend.today().claude.cached, 10);
        // The projects, the one that used most first; one that used nothing is not one.
        let names: Vec<&str> = spend.projects.iter().map(|(root, _)| root.to_str().unwrap()).collect();
        assert_eq!(names, ["/w/app", "/w/site"]);
        assert_eq!(spend.projects[0].1.total(), 1361);
        // A day is one on the clock of the computer: an hour before its midnight is still yesterday on a
        // clock that is behind, and is today on one that is ahead.
        let late = [used(Product::Claude, "/w/app", UNIX_EPOCH + Duration::from_secs(20_000 * day + 23 * 3600 + 1800), 7, 0)];
        let at_midnight_utc = UNIX_EPOCH + Duration::from_secs(20_001 * day + 600);
        assert_eq!(spend_of(&late, at_midnight_utc, 0).days[1].total(), 7);
        assert_eq!(spend_of(&late, at_midnight_utc, 2 * 3600).days[0].total(), 7);
        // A clock a little ahead of this one is today, not a day to come.
        let ahead = [used(Product::Claude, "/w/app", now + Duration::from_secs(600), 3, 0)];
        assert_eq!(spend_of(&ahead, now, 0).today().total(), 3);
        assert!(spend_of(&[], now, 0).projects.is_empty());
        // Day 20,000 was a Friday (4 October 2024), and the day before it a Thursday.
        assert_eq!(spend.weekday(0), 5);
        assert_eq!(spend.weekday(1), 4);
        assert_eq!(spend.weekday(6), 6);
        // The offset of this computer is a whole number of quarters of an hour, whatever it is.
        assert_eq!(utc_offset(SystemTime::now()) % 900, 0);
    }

    fn spend_of(rows: &[Used], now: SystemTime, offset: i64) -> Spend {
        spend(rows, now, offset, 7)
    }

    #[test]
    fn what_it_cost_is_said_only_with_every_price_it_needs() {
        use crate::config::Price;
        let claude = Price { fresh: 3.0, out: 15.0, cached: 0.3 };
        let codex = Price { fresh: 1.0, out: 10.0, cached: 0.1 };
        let mut kinds = Kinds::default();
        kinds.add(Product::Claude, Usage { fresh: 1_000_000, out: 100_000, cached: 2_000_000 });
        // 1M new at 3, 0.1M written at 15, 2M cached at 0.3.
        let cost = kinds.cost([Some(claude), None, None]).unwrap();
        assert!((cost - (3.0 + 1.5 + 0.6)).abs() < 1e-9, "{cost}");
        // Another agent was used, and has no price: no amount, rather than part of one.
        kinds.add(Product::Codex, Usage { fresh: 500_000, out: 0, cached: 0 });
        assert_eq!(kinds.cost([Some(claude), None, None]), None);
        let cost = kinds.cost([Some(claude), Some(codex), None]).unwrap();
        assert!((cost - (5.1 + 0.5)).abs() < 1e-9, "{cost}");
        // Nothing used, nothing to say; no price needed for an agent that was not used.
        assert_eq!(Kinds::default().cost([None, None, None]), None);
        assert_eq!(kinds.total(), 1_600_000);
    }

    #[test]
    fn what_pi_used_is_counted_with_the_rest_and_has_no_price_to_be_given_yet() {
        use crate::config::Price;
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let used = |product, root: &str, secs: u64, fresh, out| Used {
            product,
            root: root.into(),
            at: now - Duration::from_secs(secs),
            usage: Usage { fresh, out, cached: 5 },
            models: Vec::new(),
        };
        let rows = [used(Product::Pi, "/w/app", 60, 100, 20), used(Product::Omp, "/w/app", 120, 10, 1), used(Product::Pi, "/w/site", 90, 7, 3)];
        let spend = spend(&rows, now, 0, 7);
        assert_eq!(spend.sessions, 3);
        assert_eq!((spend.today().pi.total(), spend.today().omp.total()), (130, 11));
        assert_eq!(spend.today().total(), 141);
        assert_eq!(spend.all().pi, Usage { fresh: 107, out: 23, cached: 10 });
        let projects: Vec<(&str, u64)> = spend.projects.iter().map(|(root, kinds)| (root.to_str().unwrap(), kinds.pi.total())).collect();
        assert_eq!(projects, [("/w/app", 120), ("/w/site", 10)]);
        // An amount is said only with every price it needs, and there is none for pi: omp alone can be priced.
        let price = Price { fresh: 1.0, out: 1.0, cached: 0.0 };
        assert_eq!(spend.today().cost([Some(price), Some(price), Some(price)]), None);
        let mut omp_only = Kinds::default();
        omp_only.add(Product::Omp, Usage { fresh: 1_000_000, out: 0, cached: 0 });
        assert_eq!(omp_only.cost([None, None, Some(price)]), Some(1.0));
    }

    /// A line of Claude Code for an assistant message of `model` that used `tokens`: new input, output, written to the cache, read from it.
    fn claude_said(id: &str, model: Option<&str>, tokens: [u64; 4]) -> String {
        let model = model.map(|model| format!(r#""model":"{model}","#)).unwrap_or_default();
        format!(
            r#"{{"type":"assistant","requestId":"r-{id}","message":{{"id":"{id}",{model}"role":"assistant","content":[{{"type":"text","text":"ok"}}],"usage":{{"input_tokens":{},"output_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{}}}}}}}"#,
            tokens[0], tokens[1], tokens[2], tokens[3]
        )
    }

    /// A line of Codex that says how much the session used so far.
    fn codex_total(input: u64, cached: u64, out: u64) -> String {
        format!(
            r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"output_tokens":{out},"total_tokens":{}}}}}}}}}"#,
            input + out
        )
    }

    /// A line of Codex that begins a turn on `model`.
    fn codex_turn(model: &str) -> String {
        format!(r#"{{"type":"turn_context","payload":{{"cwd":"/w/app","model":"{model}","effort":"high"}}}}"#)
    }

    /// A line of an omp or pi session for an assistant message that used some tokens, by `model` when it says.
    fn omp_said(model: Option<&str>, input: u64, output: u64, cache_read: u64, cache_write: u64) -> String {
        let model = model.map(|model| format!(r#""model":"{model}","#)).unwrap_or_default();
        format!(
            r#"{{"type":"message","message":{{"role":"assistant",{model}"content":[{{"type":"text","text":"ok"}}],"usage":{{"input":{input},"output":{output},"cacheRead":{cache_read},"cacheWrite":{cache_write}}}}}}}"#
        )
    }

    /// What the lines of a session of an agent add up to.
    fn digest_text(product: Product, lines: &[String]) -> Digest {
        digest_lines(product, std::io::Cursor::new(lines.join("\n") + "\n"), MOST_LINE).unwrap().0
    }

    fn part(model: Option<&str>, fresh: u64, out: u64, cached: u64) -> ByModel {
        ByModel { model: model.map(str::to_string), usage: Usage { fresh, out, cached } }
    }

    #[test]
    fn a_claude_session_is_told_by_the_model_of_each_message_and_the_rest_is_other() {
        let digest = digest_text(
            Product::Claude,
            &[
                claude_said("m1", Some("claude-sonnet-5-5"), [10, 1, 100, 1000]),
                // The same message again, further on: it is one message, counted as it ended.
                claude_said("m1", Some("claude-sonnet-5-5"), [10, 120, 100, 1000]),
                claude_said("m2", Some("claude-opus-4-6"), [5, 30, 0, 2000]),
                claude_said("m3", Some("claude-haiku-5-5"), [7, 70, 0, 500]),
                // A message that says no model, and the one that Claude Code writes for itself when there was none: both are
                // other, and neither is given a model that it was not.
                claude_said("m4", None, [1, 2, 3, 4]),
                claude_said("m5", Some("<synthetic>"), [1, 1, 0, 0]),
                // One that used nothing is no part of the session's.
                claude_said("m6", Some("claude-fable-5"), [0, 0, 0, 0]),
            ],
        );
        // Sorted by name, and what no model was said for is last.
        assert_eq!(
            digest.models,
            [
                part(Some("claude-haiku-5-5"), 7, 70, 500),
                part(Some("claude-opus-4-6"), 5, 30, 2000),
                part(Some("claude-sonnet-5-5"), 110, 120, 1000),
                part(None, 5, 3, 4),
            ]
        );
        // And the parts are all of it.
        assert_eq!(digest.usage, Some(Usage { fresh: 127, out: 223, cached: 3504 }));
        // A session of one model, and one that says none at all.
        let one = digest_text(Product::Claude, &[claude_said("a", Some("claude-opus-4-6"), [3, 4, 5, 6])]);
        assert_eq!(one.models, [part(Some("claude-opus-4-6"), 8, 4, 6)]);
        let none = digest_text(Product::Claude, &[claude_said("a", None, [3, 4, 5, 6])]);
        assert_eq!(none.models, [part(None, 8, 4, 6)]);
        // A session that used nothing has no parts, as it has no usage.
        assert_eq!(digest_text(Product::Claude, &[]), Digest::default());
    }

    #[test]
    fn a_codex_session_is_told_by_the_model_each_turn_ran_on_from_what_it_added_to_the_totals() {
        let digest = digest_text(
            Product::Codex,
            &[
                r#"{"type":"session_meta","payload":{"id":"x","cwd":"/w/app"}}"#.to_string(),
                // Before any turn said its model: other.
                codex_total(1000, 400, 50),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#.to_string(),
                codex_turn("gpt-5-codex"),
                // 4000 more of input, of which 2600 were read from the cache, and 250 more written.
                codex_total(5000, 3000, 300),
                // The same total said again adds nothing.
                codex_total(5000, 3000, 300),
                codex_turn("gpt-5.1-codex-mini"),
                codex_total(6000, 3500, 400),
            ],
        );
        assert_eq!(
            digest.models,
            [part(Some("gpt-5-codex"), 1400, 250, 2600), part(Some("gpt-5.1-codex-mini"), 500, 100, 500), part(None, 600, 50, 400)]
        );
        // The last total is all of it, and the parts add up to it: 6000 - 3500 new, 400 written, 3500 read.
        assert_eq!(digest.usage, Some(Usage { fresh: 2500, out: 400, cached: 3500 }));
        // A turn that comes back to a model that was used before adds to it.
        let back = digest_text(
            Product::Codex,
            &[codex_turn("a-1"), codex_total(100, 0, 10), codex_turn("b-2"), codex_total(300, 100, 30), codex_turn("a-1"), codex_total(450, 100, 40)],
        );
        assert_eq!(back.models, [part(Some("a-1"), 250, 20, 0), part(Some("b-2"), 100, 20, 100)]);
        // Counters that start over (a total that is less than the one before) are what the session was from there on, and the
        // parts still add up to the last total.
        let over = digest_text(Product::Codex, &[codex_turn("gpt-5-codex"), codex_total(8000, 1000, 200), codex_total(300, 0, 10)]);
        assert_eq!(over.models, [part(Some("gpt-5-codex"), 300, 10, 0)]);
        assert_eq!(over.usage, Some(Usage { fresh: 300, out: 10, cached: 0 }));
        // A session of no turns that said a model is all other, and one with no totals has none.
        assert_eq!(digest_text(Product::Codex, &[codex_total(10, 2, 3)]).models, [part(None, 8, 3, 2)]);
        assert_eq!(digest_text(Product::Codex, &[codex_turn("gpt-5-codex")]), Digest::default());
    }

    #[test]
    fn an_omp_or_pi_session_is_told_by_the_model_of_each_message_when_it_says() {
        let lines = [
            omp_said(Some("claude-sonnet-4-5"), 100, 10, 500, 20),
            omp_said(Some("gpt-5.1-codex"), 200, 40, 700, 0),
            omp_said(Some("claude-sonnet-4-5"), 50, 5, 0, 0),
            omp_said(None, 7, 3, 0, 0),
        ];
        let want = [part(Some("claude-sonnet-4-5"), 170, 15, 500), part(Some("gpt-5.1-codex"), 200, 40, 700), part(None, 7, 3, 0)];
        for product in [Product::Omp, Product::Pi] {
            let digest = digest_text(product, &lines);
            assert_eq!(digest.models, want, "{product:?}");
            assert_eq!(digest.usage, Some(Usage { fresh: 377, out: 58, cached: 1200 }), "{product:?}");
        }
    }

    #[test]
    fn what_the_models_used_is_counted_for_seven_days_and_for_thirty() {
        let day = 86_400;
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let used = |root: &str, days_ago: u64, usage: (u64, u64, u64), models: Vec<ByModel>| Used {
            product: Product::Claude,
            root: root.into(),
            at: now - Duration::from_secs(days_ago * day + 60),
            usage: Usage { fresh: usage.0, out: usage.1, cached: usage.2 },
            models,
        };
        let rows = [
            used("/w/app", 2, (1000, 100, 50), vec![part(Some("sonnet"), 800, 80, 50), part(Some("opus"), 200, 20, 0)]),
            used("/w/app", 10, (500, 50, 0), vec![part(Some("sonnet"), 500, 50, 0)]),
            // What an older Cursio at the other end told: no models, so all of it is other.
            used("/w/site", 20, (300, 30, 5), Vec::new()),
            // A session whose models do not add up to what it used: the rest of it is other, and is never lost.
            used("/w/app", 1, (100, 10, 0), vec![part(Some("haiku"), 60, 6, 0)]),
            // Too old for either.
            used("/w/app", 40, (9_999, 9_999, 9_999), vec![part(Some("sonnet"), 9_999, 9_999, 9_999)]),
        ];
        let week = spend(&rows, now, 0, 7);
        assert_eq!(week.sessions, 2);
        assert_eq!(
            week.models,
            [part(Some("sonnet"), 800, 80, 50), part(Some("opus"), 200, 20, 0), part(Some("haiku"), 60, 6, 0), part(None, 40, 4, 0)]
        );
        let month = spend(&rows, now, 0, 30);
        assert_eq!((month.sessions, month.days.len()), (4, 30));
        // The one that used most first; where two used as much, the one that has a name first.
        assert_eq!(
            month.models,
            [part(Some("sonnet"), 1300, 130, 50), part(None, 340, 34, 5), part(Some("opus"), 200, 20, 0), part(Some("haiku"), 60, 6, 0)]
        );
        // Whatever the days are, the models add up to what the days do.
        for spent in [&week, &month] {
            let by_model = spent.models.iter().fold(Usage::default(), |mut sum, part| {
                sum.add(part.usage);
                sum
            });
            assert_eq!(by_model.total(), spent.all().total());
            assert_eq!(by_model.cached, spent.all().claude.cached);
        }
        // The seven days are the first seven of the thirty.
        assert_eq!(&month.days[..7], &week.days[..]);
        assert_eq!(month.days[10].total(), 550);
        assert_eq!(month.days[20].total(), 330);
        // Models that used the same are told by name, and what no model was said for comes last; a month of nothing has none.
        let tie = [used("/w/app", 0, (9, 0, 0), vec![part(Some("b"), 3, 0, 0), part(None, 3, 0, 0), part(Some("a"), 3, 0, 0)])];
        assert_eq!(spend(&tie, now, 0, 7).models, [part(Some("a"), 3, 0, 0), part(Some("b"), 3, 0, 0), part(None, 3, 0, 0)]);
        assert!(spend(&[], now, 0, 30).models.is_empty());
    }

    #[test]
    fn the_models_of_a_session_go_over_the_wire_and_an_older_cursio_says_none() {
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let told = UsedTold {
            root: "/w/app".into(),
            product: Product::Claude,
            id: "x".into(),
            secs_ago: 5,
            usage: Some(Usage { fresh: 8, out: 4, cached: 6 }),
            models: vec![part(Some("claude-opus-4-6"), 5, 3, 6), part(None, 3, 1, 0)],
            recap: None,
        };
        let line = serde_json::to_string(&told).unwrap();
        assert_eq!(serde_json::from_str::<UsedTold>(&line).unwrap(), told);
        // What it says of no model has no name in it, and what a session of none has no list.
        assert!(line.contains(r#"{"usage":{"fresh":3,"out":1,"cached":0}}"#), "{line}");
        let used = told.used(now).unwrap();
        assert_eq!(used.models, told.models);
        assert_eq!(told.digest().models, told.models);
        let bare = UsedTold { models: Vec::new(), ..told.clone() };
        assert!(!serde_json::to_string(&bare).unwrap().contains("models"));
        // A row from a Cursio that does not tell the models reads as one that has none.
        let old: UsedTold = serde_json::from_str(r#"{"root":"/w/app","product":"claude","id":"x","secs_ago":5,"usage":{"fresh":1,"out":2,"cached":3}}"#).unwrap();
        assert!(old.models.is_empty());
        assert!(old.used(now).unwrap().models.is_empty());
    }

    #[test]
    fn a_month_of_sessions_is_read_once_and_stays_known_so_that_thirty_days_cost_what_seven_do_again() {
        let dir = folder("digest-month");
        let now = SystemTime::now();
        let mut paths = Vec::new();
        for ix in 0..300 {
            let path = dir.join(format!("{ix}_o.jsonl"));
            write(&path, &[&omp_said(Some("claude-sonnet-4-5"), 10, 1, 0, 0)], 3600 + ix as u64, now);
            let past = Past { product: Product::Omp, id: format!("o{ix}"), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path.clone()), archived: false, named: false };
            assert_eq!(digest(&past).unwrap().models, [part(Some("claude-sonnet-4-5"), 10, 1, 0)]);
            paths.push(path);
        }
        // None of them was let go of to make room for the others: a second look does not read a file.
        let known = digests().lock().unwrap();
        let missing: Vec<&PathBuf> = paths.iter().filter(|path| !known.contains_key(*path)).collect();
        assert!(missing.is_empty(), "{} of 300 are not known any more", missing.len());
        drop(known);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn how_long_ago_is_said_in_a_few_letters() {
        let now = SystemTime::now();
        let at = |secs: u64| ago(now, now - Duration::from_secs(secs));
        assert_eq!(at(5), "just now");
        assert_eq!(at(90), "1m ago");
        assert_eq!(at(59 * 60), "59m ago");
        assert_eq!(at(3 * 3600), "3h ago");
        assert_eq!(at(30 * 3600), "yesterday");
        assert_eq!(at(3 * 86_400), "3d ago");
        assert_eq!(at(15 * 86_400), "2w ago");
        assert_eq!(at(75 * 86_400), "2mo ago");
        // A time to come is now.
        assert_eq!(ago(now, now + Duration::from_secs(500)), "just now");
    }

    #[test]
    fn empty_account_profile_does_not_hide_default_home_sessions() {
        let root = std::env::temp_dir().join(format!("cursio-homes-acct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let accounts = root.join("accounts");
        std::fs::create_dir_all(home.join(".claude").join("projects")).unwrap();
        std::fs::create_dir_all(home.join(".omp").join("agent").join("sessions")).unwrap();

        let now = 1_760_000_000;
        let claude_prof = crate::accounts::add_in(&accounts, Product::Claude, "work", now).unwrap();
        let omp_prof = crate::accounts::add_in(&accounts, Product::Omp, "work", now).unwrap();

        // While the profile directories are empty, Homes::here_in keeps the default home directories.
        let resolved = Homes::here_in(&home, &accounts, |_| None, now);
        assert_eq!(resolved.claude, home.join(".claude"));
        assert_eq!(resolved.omp, home.join(".omp/agent"));

        // Once the profile directories contain session subdirectories with files, Homes::here_in uses them.
        let proj = claude_prof.dir.join("projects").join("-tmp");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join("s1.jsonl"), "{}\n").unwrap();
        let omp_sess = omp_prof.dir.join("sessions").join("--tmp--");
        std::fs::create_dir_all(&omp_sess).unwrap();
        std::fs::write(omp_sess.join("2026_1.jsonl"), "{}\n").unwrap();

        let populated = Homes::here_in(&home, &accounts, |_| None, now);
        assert_eq!(populated.claude, claude_prof.dir);
        assert_eq!(populated.omp, omp_prof.dir);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn native_actions_map_each_product_to_its_native_slash_or_cli_invocation() {
        for action in NativeAction::ALL {
            assert_eq!(NativeAction::parse(action.word()), Some(action));
            assert!(!action.title().is_empty());
        }
        assert_eq!(Product::Claude.native_command(NativeAction::Compact), Some("/compact"));
        assert_eq!(Product::Claude.native_command(NativeAction::Review), Some("/review"));
        assert_eq!(Product::Claude.native_command(NativeAction::PrComments), Some("/pr-comments"));
        assert_eq!(Product::Claude.native_command(NativeAction::Doctor), Some("/doctor"));
        assert_eq!(Product::Claude.native_command(NativeAction::Memory), Some("/memory"));
        assert_eq!(Product::Claude.native_command(NativeAction::Cost), Some("/cost"));
        assert_eq!(Product::Claude.native_command(NativeAction::McpStatus), Some("/mcp"));

        assert_eq!(Product::Codex.native_command(NativeAction::Compact), Some("/compact"));
        assert_eq!(Product::Codex.native_command(NativeAction::Review), Some("/review"));
        assert_eq!(Product::Codex.native_command(NativeAction::PrComments), None);
        assert_eq!(Product::Codex.native_command(NativeAction::Doctor), Some("/status"));
        assert_eq!(Product::Codex.native_command(NativeAction::Memory), Some("/memory"));
        assert_eq!(Product::Codex.native_command(NativeAction::Cost), Some("/status"));
        assert_eq!(Product::Codex.native_command(NativeAction::McpStatus), Some("/mcp"));

        assert_eq!(Product::Cursor.native_command(NativeAction::Compact), Some("/compact"));
        assert_eq!(Product::Cursor.native_command(NativeAction::Review), Some("/review"));
        assert_eq!(Product::Cursor.native_command(NativeAction::Doctor), Some("cursor-agent status"));
        assert_eq!(Product::Cursor.native_command(NativeAction::Memory), Some("/rules"));
        assert_eq!(Product::Cursor.native_command(NativeAction::Cost), Some("/usage"));
        assert_eq!(Product::Cursor.native_command(NativeAction::McpStatus), Some("/mcp"));

        assert_eq!(Product::Omp.native_command(NativeAction::PrComments), Some("/pr-comments"));
        assert_eq!(Product::Pi.native_command(NativeAction::Compact), Some("/compact"));
        assert_eq!(Product::Pi.native_command(NativeAction::Cost), Some("/cost"));
        assert_eq!(Product::OpenCode.native_command(NativeAction::Memory), Some("/init"));
        assert_eq!(Product::OpenCode.native_command(NativeAction::Doctor), Some("opencode stats"));
    }

    #[test]
    fn resume_args_and_acp_args_preserve_all_native_flags_and_round_trip_between_chat_and_tui() {
        let flags = ["--dangerously-skip-permissions", "--plugin-dir", "/Users/me/.claude/plugins/custom", "--model", "claude-sonnet-4-5"];

        // Chat UI -> Native TUI handoff with active ACP session ID
        let acp_argv = Product::Claude.acp_args(Some("ses_abc_123"), &flags).unwrap();
        assert_eq!(
            acp_argv,
            [
                "acp",
                "--name",
                "Claude Code",
                "--resume",
                "ses_abc_123",
                "--",
                "npx",
                "-y",
                "@agentclientprotocol/claude-agent-acp",
                "--dangerously-skip-permissions",
                "--plugin-dir",
                "/Users/me/.claude/plugins/custom",
                "--model",
                "claude-sonnet-4-5",
            ]
        );
        assert_eq!(Product::Claude.extract_session_id(&acp_argv).as_deref(), Some("ses_abc_123"));

        // Handoff from that ACP invocation to Native TUI preserves 100% of native flags/plugins without duplicating --resume.
        let tui_argv = Product::Claude.resume_args("ses_abc_123", &acp_argv).unwrap();
        assert_eq!(
            tui_argv,
            [
                "claude",
                "--resume",
                "ses_abc_123",
                "--dangerously-skip-permissions",
                "--plugin-dir",
                "/Users/me/.claude/plugins/custom",
                "--model",
                "claude-sonnet-4-5",
            ]
        );
        assert_eq!(Product::Claude.extract_session_id(&tui_argv).as_deref(), Some("ses_abc_123"));

        // Handoff back from Native TUI -> Chat UI (`session/load` via `--resume`) produces the exact same ACP argv.
        let round_trip_acp = Product::Claude.acp_args(Some("ses_abc_123"), &tui_argv).unwrap();
        assert_eq!(round_trip_acp, acp_argv);

        // Verify all other products round-trip their native flags cleanly too.
        for (product, id, extra) in [
            (Product::Codex, "th_99", &["-m", "o3", "--full-auto"][..]),
            (Product::Omp, "omp_7", &["--thinking", "high", "--extension", "foo"][..]),
            (Product::Pi, "pi_3", &["--provider", "anthropic"][..]),
            (Product::Cursor, "cur_5", &["--model", "sonnet"][..]),
            (Product::OpenCode, "ses_8", &["--model", "anthropic/claude"][..]),
        ] {
            let tui = product.resume_args(id, extra).unwrap();
            let acp = product.acp_args(Some(id), &tui).unwrap();
            let tui_again = product.resume_args(id, &acp).unwrap();
            assert_eq!(tui_again, tui, "{product:?}");
            assert_eq!(product.extract_session_id(&tui).as_deref(), Some(id), "{product:?}");
            assert_eq!(product.extract_session_id(&acp).as_deref(), Some(id), "{product:?}");
            for flag in extra {
                assert!(tui.iter().any(|w| w == flag), "{product:?} missing {flag} in {tui:?}");
                assert!(acp.iter().any(|w| w == flag), "{product:?} missing {flag} in {acp:?}");
            }
        }

        // Unsafe session IDs are rejected in both resume_args and acp_args.
        assert!(Product::Claude.resume_args("--bad", &flags).is_none());
        assert!(Product::Claude.acp_args(Some("bad;rm"), &flags).is_none());

        // Codex uses `-s` for `--sandbox` (not `--session`): preserve `-s workspace-write` and do not mistake it for a session ID.
        let codex_argv = vec!["codex".to_string(), "-s".to_string(), "workspace-write".to_string(), "-m".to_string(), "o3".to_string()];
        assert_eq!(Product::Codex.extract_session_id(&codex_argv), None);
        assert_eq!(
            Product::Codex.preserve_native_args(&codex_argv),
            vec!["-s".to_string(), "workspace-write".to_string(), "-m".to_string(), "o3".to_string()]
        );
    }

    #[test]
    fn earlier_includes_live_and_archived_copies_of_a_project() {
        // The folders of a copy are told as the disk spells them (what an agent's own cwd is), and a temp folder on a Mac is under a link.
        let dir = folder("copies").canonicalize().unwrap();
        let now = SystemTime::now();
        let homes = homes_in(&dir);
        let repo = dir.join("app");
        let live_copy = dir.join("worktrees/app/feat-a");
        std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
        std::fs::create_dir_all(&live_copy).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/gitdir"), format!("{}\n", live_copy.join(".git").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();

        let archived_copy = dir.join("app-worktrees/old-task");
        let main_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in main"}}}}"#, repo.display());
        let live_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in live copy"}}}}"#, live_copy.display());
        let arch_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in archived copy"}}}}"#, archived_copy.display());

        write(
            &homes.claude.join("projects").join(claude_folder(&repo)).join("c-main.jsonl"),
            &[&main_line],
            3000,
            now,
        );
        write(
            &homes.claude.join("projects").join(claude_folder(&live_copy)).join("c-live.jsonl"),
            &[&live_line],
            2000,
            now,
        );
        write(
            &homes.claude.join("projects").join(claude_folder(&archived_copy)).join("c-arch.jsonl"),
            &[&arch_line],
            1000,
            now,
        );

        let found = earlier(&repo, &homes, 20, now);
        let ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
        assert_eq!(ids, ["c-arch", "c-live", "c-main"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
