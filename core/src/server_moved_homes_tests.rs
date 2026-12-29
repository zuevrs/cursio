//! The pane of a Thread is given the folders that the person moved their agents' files to (`pane_chat_and_env`, `moved_homes`): its program has what a terminal's shell would have given it, where this
//! process (a server that a window opened from the Dock began) has none of the variables. No pane is made and nothing runs: the environment that a pane would be given is read, and the shell's word
//! is the test's own (`pin_in_test`).

use super::*;
use crate::moved_homes::{HOMES, pin_in_test};

/// A pane that is started with `input` typed into its shell.
fn spawn_of(input: Option<&str>) -> Spawn {
    Spawn {
        pane: 4331,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        cwd: Some("/tmp".into()),
        input: input.map(str::to_string),
        scrollback: 100,
        history_at_once: true,
        shell_integration: true,
        tsp: false,
        revive: None,
        parent_pane: None,
        program: None,
    }
}

/// The value of the variable `name` in the environment that the pane is given, where it is given one.
fn given(spec: &Spawn, name: &str) -> Option<String> {
    let (_, extra) = pane_chat_and_env(spec, false);
    extra.into_iter().find(|(key, _)| *key == name).map(|(_, value)| value)
}

#[test]
fn the_pane_of_a_thread_is_given_the_moved_folders_that_the_shell_exports_and_no_other_pane_is() {
    if HOMES.iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let thread = spawn_of(Some("cursio acp -- npx -y @agentclientprotocol/claude-agent-acp\r"));
    assert_eq!(given(&thread, "CLAUDE_CONFIG_DIR"), None, "the shell said nothing");
    let _shell = pin_in_test(&[("CLAUDE_CONFIG_DIR", "/moved/claude"), ("CODEX_HOME", "/moved/codex")]);
    assert_eq!(given(&thread, "CLAUDE_CONFIG_DIR").as_deref(), Some("/moved/claude"));
    assert_eq!(given(&thread, "CODEX_HOME").as_deref(), Some("/moved/codex"));
    assert_eq!(given(&thread, "PI_CODING_AGENT_DIR"), None, "what the shell does not export is not made up");
    // The shell of any other pane reads the person's startup files itself.
    for input in [None, Some("claude\r"), Some("cargo test\r")] {
        assert_eq!(given(&spawn_of(input), "CLAUDE_CONFIG_DIR"), None, "{input:?}");
    }
}
