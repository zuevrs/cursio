//! What one run of an agent said of itself, kept as plain data.
//!
//! The engine reads the agent's answer to `initialize` once per start and keeps the words in booleans of its own; a window is told them one event at a time. A `Said` is the same
//! words in one piece, stamped with the start they belong to (`run`), so that a window, a spoken turn or an assistant reads ONE thing and can tell the start it belongs to. It holds what an
//! agent DECLARED and what it refused; what a card records of the agent and what Cursio does itself are added where the view is made (`SessionActions::of`), never here, so that a `Said`
//! is true of the run whatever the card says.
//!
//! Nothing in it is a secret: the agent's own name and version as it wrote them (cut short), the folder NAME of the account it runs on, and yes-or-no words.

use super::Action;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// How the agent is reached, which decides whose word its capabilities are: an agent speaking the protocol itself says them (`Acp`); a bridge that Cursio wrote
/// (`omp --mode rpc`, pi's own protocol) answers `initialize` in the agent's place from what Cursio audited of its surface, so its words are Cursio's and not the agent's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// The Agent Client Protocol, by the agent's own program or the adapter that stands in front of it (Claude Code's, Codex's).
    #[default]
    Acp,
    /// omp's own RPC mode, through the bridge of `acp::omp_rpc`.
    OmpRpc,
    /// Another agent's own protocol, through a bridge of Cursio's (pi, the SDK of dsh).
    Bridge,
}

/// How an agent says it forks a session (`wire::fork_method_of`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fork {
    /// It does not say that it forks.
    #[default]
    None,
    /// `session/fork`.
    Session,
    /// `unstable_forkSession`, where omp's ACP says it so.
    Unstable,
}

/// What an agent said of itself in ONE run (a start of its program).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// Which start of the agent this is, counted from 1 by the engine; a restart makes the next. It tells one start from another to a reader; it is no order across programs (a new
    /// program counts from 1 again), so what a window keeps is the last thing it was told, in the order it was told, and a restart says its `starting` at once.
    #[serde(default)]
    pub run: u32,
    /// The agent answered `initialize` in this run. Until it does nothing here is its word, and every fact below is false.
    #[serde(default)]
    pub spoke: bool,
    /// The key of the card that the agent's command has (`VendorSpec::key`), empty where no card names the program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// What the agent calls itself and the version it declares (`agentInfo`), cut short. An adapter's version is the adapter's, not the agent's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    #[serde(default)]
    pub route: Route,
    /// The NAME of the folder of the account the agent runs on, and never anything inside it; empty where there is none to tell apart.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// The engine looks at the store of accounts before each turn and begins the agent again, in a new session, when the account in use is another (`acp::engine::account`). Where it
    /// does not (the person set the account in the environment of their own, or the agent has none), a change of the store is nothing to this run.
    #[serde(default)]
    pub account_watched: bool,
    /// Only on a direct reply to the window. Neither the engine's replay nor the agent receives this check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) codex_thread: Option<(String, Option<crate::codex_bridge::ConfirmedThread>)>,
    /// `agentCapabilities.loadSession`.
    #[serde(default)]
    pub load: bool,
    /// `agentCapabilities.sessionCapabilities.resume`.
    #[serde(default)]
    pub resume: bool,
    #[serde(default)]
    pub fork: Fork,
    /// `promptCapabilities.image`: a picture in a message. Not a word about anything else.
    #[serde(default)]
    pub image: bool,
    /// `promptCapabilities.audio`: an audio block in a message. It says nothing of a call, and nothing here reads it as one (`voice.rs`).
    #[serde(default)]
    pub audio: bool,
    /// `promptCapabilities.embeddedContext`.
    #[serde(default)]
    pub embedded: bool,
    /// The agent drops the address of a link that it is given (omp's handler of the block keeps its name only), so a file goes along as its path in words (`dialect::link_keeps_address`).
    #[serde(default)]
    pub link_loses_address: bool,
    /// `_meta.steering.supported` at the top of the answer (Claude Code's adapter).
    #[serde(default)]
    pub steering: bool,
    /// The agent says, where its card points, that it takes a second prompt into the turn that runs (Droid, Devin).
    #[serde(default)]
    pub prompt_in_turn: bool,
    /// What the engine makes of the two words above: the agent takes the WHOLE message, files with it, into the turn that is at work (`Engine::takes_in_turn`). Codex's `turn/steer` and omp's
    /// follow-up carry words and nothing else, so neither is this.
    #[serde(default)]
    pub whole_in_turn: bool,
    /// What was asked of the agent in this run and refused as a method it does not have (`NO_SUCH_METHOD`): never asked for again in this run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<Action>,
    /// What this run was given of the folders that a Project keeps and that its Thread asked for, and what it was held back from and why (`project_folders::reach`): none until the session is up, and none
    /// for a Thread that asked for none. It is what the agent was TOLD, never a setting: a window says that a Thread has a folder only from this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders_told: Option<crate::project_folders::reach::Told>,
}

/// The longest name or version that is kept, in letters: an agent writes them, and an event that carries a hostile one must stay small.
const MOST_WORDS: usize = 64;

impl Said {
    /// What a run is before its agent has spoken: the start, and nothing of the agent's own.
    pub fn starting(run: u32, agent: &str, route: Route) -> Said {
        Said { run, agent: agent.to_string(), route, ..Said::default() }
    }

    /// The account folder's name alone. Never let a shared prefix stand for two different logins.
    pub fn account_name(folder: &Path) -> String {
        use sha2::{Digest as _, Sha256};

        let Some(name) = folder.file_name() else { return String::new() };
        let name = name.to_string_lossy();
        if name.len() < MOST_WORDS || !name.is_ascii() {
            return crate::graphemes::head(&name, MOST_WORDS).to_string();
        }
        // Managed names are ASCII and never contain '~'. At the old cutoff use a bounded, distinct label.
        // Its full length keeps both new and old readers from treating the label as a path component.
        let digest = Sha256::digest(name.as_bytes());
        let mark: String = digest[..16].iter().map(|byte| format!("{byte:02x}")).collect();
        format!("{}~{mark}", crate::graphemes::head(&name, MOST_WORDS - 1 - mark.len()))
    }

    /// A profile label at the cutoff could name two different folders. Never use it to choose a file to edit.
    pub(crate) fn full_account_name(name: &str) -> bool {
        name.is_ascii() && name.len() < MOST_WORDS
    }

    /// The account this run began on (none where it began on none) and whether the engine looks at the store of accounts for it.
    pub fn on_account(&mut self, folder: Option<&Path>, watched: bool) {
        self.account = folder.map(Said::account_name).unwrap_or_default();
        self.account_watched = watched;
    }

    /// Whether the account in use now (`now`: its name, none where the store has none) is no longer the one this run began on, so that the next turn begins the agent again in a new
    /// session. Where the store has no account in use the agent stays as it is, and where the engine does not look at the store a change in it is nothing to this run.
    pub fn account_moved_by(&self, now: Option<&str>) -> bool {
        self.account_watched && now.is_some_and(|now| now != self.account)
    }

    /// The agent's own name and version, cut short and with no line breaks.
    pub fn named(&mut self, name: &str, version: &str) {
        let clean = |text: &str| crate::graphemes::head(&text.split_whitespace().collect::<Vec<_>>().join(" "), MOST_WORDS).to_string();
        self.name = clean(name);
        self.version = clean(version);
    }

    /// Whose word the declared facts are: the agent's where it speaks the protocol itself, Cursio's table of its surface where a bridge answered for it.
    pub fn declared_by_agent(&self) -> bool {
        self.route == Route::Acp
    }

    /// The agent refused `action` in this run.
    pub fn refuses(&self, action: Action) -> bool {
        self.refused.contains(&action)
    }

    /// Notes that the agent refused `action` as a method it does not have. True the first time, so that it is said once.
    pub fn refuse(&mut self, action: Action) -> bool {
        if self.refuses(action) {
            return false;
        }
        self.refused.push(action);
        true
    }
}
