//! The own screen of Claude Code is given tool search turned on by the environment of the pane that Cursio starts it in (`pane_chat_and_env`, from `forced_effort::tool_search_for_pane`, b5366), as the
//! adapter of a Thread is. Only a pane that starts Claude Code is given it, and what the person has set is theirs and is left as it is. No pane is made and nothing runs: the environment that a pane would be
//! given is read, and what this process inherits is never looked at (`pin_environment_in_test`).

use super::*;
use crate::vendors::forced_effort::pin_environment_in_test;

const NAME: &str = "ENABLE_TOOL_SEARCH";

/// A pane that is started with `input` typed into its shell, or with `program` in its place.
fn spawn_of(input: Option<&str>, program: Option<Vec<String>>) -> Spawn {
    Spawn {
        pane: 4330,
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
        program,
    }
}

/// The value of the tool search switch in the environment that the pane is given, where it is given one.
fn given(spec: &Spawn) -> Option<String> {
    let (_, extra) = pane_chat_and_env(spec, false);
    extra.into_iter().find(|(name, _)| *name == NAME).map(|(_, value)| value)
}

#[test]
fn a_pane_that_starts_claude_code_is_given_tool_search_turned_on() {
    let _environment = pin_environment_in_test(&[]);
    for line in ["claude\r", "claude --resume 3f2a9c\r", "FOO=1 claude --continue\r", "cd work && claude\r", "/opt/homebrew/bin/claude --model sonnet\r"] {
        assert_eq!(given(&spawn_of(Some(line), None)).as_deref(), Some("true"), "{line:?}");
    }
    // A program that the pane runs in place of its shell: a path from the root to Claude Code's own program.
    let program = vec![std::env::temp_dir().join("claude").to_string_lossy().into_owned(), "--continue".to_string()];
    assert_eq!(given(&spawn_of(None, Some(program))).as_deref(), Some("true"));
}

#[test]
fn a_pane_that_starts_nothing_of_claude_codes_is_given_nothing() {
    let _environment = pin_environment_in_test(&[]);
    // The shell that the person types `claude` into by hand, and the panes of other programs and of other agents.
    for input in [None, Some("codex\r"), Some("gemini --resume\r"), Some("cargo test\r"), Some("claude-notes\r")] {
        assert_eq!(given(&spawn_of(input, None)), None, "{input:?}");
    }
    // The pane of a Thread: its engine gives its own adapter the word, and the pane's environment is not touched, the adapter being the one that is named behind the `--`.
    assert_eq!(given(&spawn_of(Some("cursio acp -- npx -y @agentclientprotocol/claude-agent-acp\r"), None)), None);
}

#[test]
fn what_the_person_set_is_theirs_and_is_never_overwritten() {
    // A value of any kind, and an empty one, are the person's own: the pane is given nothing, so that the shell and Claude Code have the word as the person gave it.
    for word in ["false", "auto:5", "true", ""] {
        let _environment = pin_environment_in_test(&[(NAME, word)]);
        assert_eq!(given(&spawn_of(Some("claude\r"), None)), None, "{word:?}");
    }
    // Another variable of theirs is none of this one's business.
    let _environment = pin_environment_in_test(&[("CLAUDE_CODE_EFFORT_LEVEL", "max")]);
    assert_eq!(given(&spawn_of(Some("claude\r"), None)).as_deref(), Some("true"));
}
