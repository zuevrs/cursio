//! What the process of Claude Code's adapter is given besides what it inherits (`cli::agent_command`, from `forced_effort::tool_search_in`, b5366): tool search turned on, so that the 45 tools of Cursio's own
//! list are sent by name and a definition is looked up when the model needs one. Only the adapter of Claude Code is given it, and what the person has set is theirs and is left as it is. Nothing runs: the
//! command is built and read, so no real agent is started, and what is read is what was set ON the command, never what this process inherits.

use super::*;
use crate::testkit::small::strings as words;
use std::ffi::OsStr;

const NAME: &str = "ENABLE_TOOL_SEARCH";

/// The value that `agent_command` sets for the tool search switch on the command that starts `command`, where the person has set the names in `set` in their own environment; none where it sets nothing.
fn set_on_command(command: &[String], omp_rpc: bool, set: &[&str]) -> Option<String> {
    let cwd = std::env::temp_dir();
    let accounts = crate::testkit::scratch::fresh("claude-launch-env-accounts");
    let own = |name: &str| set.contains(&name);
    let start = cli::Start { command, cwd: &cwd, omp_rpc, accounts: &accounts, own: &own, direct: false };
    let built = cli::agent_command(&start);
    let value = built.cmd.get_envs().find(|(name, _)| *name == OsStr::new(NAME)).and_then(|(_, value)| value)?;
    Some(value.to_string_lossy().into_owned())
}

/// The ways a Thread of Claude Code is started: the line that its card pins (whatever version that is), the program on the PATH, a path to it, and the older name of the adapter.
fn claude_adapters() -> Vec<Vec<String>> {
    let pinned = crate::vendors::VendorId::Claude.spec().default_acp_command.expect("Claude's card pins the line of its adapter");
    vec![pinned.split_whitespace().map(str::to_string).collect(), words(&["claude-agent-acp"]), words(&["/usr/local/bin/claude-agent-acp"]), words(&["claude-code-acp"])]
}

#[test]
fn the_adapter_of_claude_code_is_started_with_tool_search_turned_on() {
    for command in claude_adapters() {
        assert_eq!(set_on_command(&command, false, &[]).as_deref(), Some("true"), "{command:?}");
    }
}

#[test]
fn what_the_person_set_is_theirs_and_is_never_overwritten() {
    for command in claude_adapters() {
        // The command carries nothing of the name, so the process that is started has the person's own word as it was given, a value or an empty one.
        assert_eq!(set_on_command(&command, false, &[NAME]), None, "{command:?}");
        // Another variable of theirs is none of this one's business.
        assert_eq!(set_on_command(&command, false, &["CLAUDE_CODE_EFFORT_LEVEL"]).as_deref(), Some("true"), "{command:?}");
    }
}

#[test]
fn no_other_agent_is_given_tool_search() {
    for (command, omp_rpc) in [
        (words(&["codex-acp"]), false),
        (words(&["gemini", "--experimental-acp"]), false),
        (words(&["cursor-agent", "acp"]), false),
        (words(&["opencode", "acp"]), false),
        (words(&["npx", "-y", "pi-acp"]), false),
        (words(&["droid", "exec", "--output-format", "acp-daemon"]), false),
        (words(&["omp", "--mode", "rpc-ui"]), true),
        // A program that no card knows, and one that only has the name in it.
        (words(&["my-agent", "--acp"]), false),
        (words(&["claude-notes"]), false),
    ] {
        assert_eq!(set_on_command(&command, omp_rpc, &[]), None, "{command:?}");
    }
}
