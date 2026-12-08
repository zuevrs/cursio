//! The names that a session of an agent leaves in the environment of what it runs, which a pane or an agent of Cursio must not carry on (b856, I05).
//!
//! A person who starts Cursio, or the server that holds its panes, from the shell of a Claude Code session hands it a dozen names that say
//! "this runs inside session X": the session's id, the key and the socket that messages it, the program it was started as. Every pane and every agent
//! that Cursio then starts inherits them, and a Claude Code that starts under them takes itself for a session that the outer one began (its own memory
//! page says that the switch of auto memory cannot be turned on in a session that another one started), which is what a person sees as an agent that
//! behaves differently inside Cursio than in the terminal they came from. The names are a fact of the agent, so each card lists its own
//! (`VendorSpec::outer_session_env`); a pane's program (`pty::spawn_shell`) and the child of an agent's adapter (`acp::cli`) both ask this one place.
//! Gemini CLI has the same fault with one name: its shell tool sets `GEMINI_CLI_IN_SHELL=1` for the commands it runs, and a Gemini CLI that starts with it set
//! ends (from 0.69.0) with "Starting a nested interactive Gemini CLI session inside Gemini CLI Shell Mode is not supported".
//!
//! What is NOT cleared, and a pin says so: the folder an agent reads for itself (`config_env_vars` of every card: `CLAUDE_CONFIG_DIR`, `CODEX_HOME` ...),
//! any `ANTHROPIC_*` (a person's own provider and key), and any name that looks like one of these but is not on a card's list. A name is cleared by its
//! whole spelling, never by a prefix: a `CLAUDE_CODE_` name of a later version, or one that a person set for Claude Code's own settings, is theirs.

use std::ffi::OsString;
use std::process::Command;

/// Whether `name` is one that a session of an agent leaves, and that nothing reads for itself. Exact spelling only.
pub fn is_left_by_an_outer_session(name: &str) -> bool {
    // A folder an agent reads for itself, and a person's own provider settings, are never taken out, whatever a card lists.
    let theirs = name.starts_with("ANTHROPIC_")
        || crate::vendors::all().iter().any(|vendor| vendor.spec().config_env_vars.contains(&name));
    !theirs && crate::vendors::all().iter().any(|vendor| vendor.spec().outer_session_env.contains(&name))
}

/// Takes out of the environment that `command` will be started with every name that an outer session of an agent left in this process's.
pub fn forget(command: &mut Command) {
    forget_from(command, std::env::vars_os().map(|(name, _)| name));
}

/// `forget`, for the names that it is given (a test names them, and never changes the environment of the process that runs it).
pub fn forget_from(command: &mut Command, names: impl IntoIterator<Item = OsString>) {
    for name in names {
        if name.to_str().is_some_and(is_left_by_an_outer_session) {
            command.env_remove(&name);
        }
    }
}
