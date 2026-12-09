//! The line that Cursio types into a pane's shell to start an agent's Thread is in the shell's own history file, as anything typed is, and is no command that the person ran: the list of
//! what was run and the suggestions leave it out (`worth_looking_for`, `is_own_launch`).

use super::*;

#[test]
fn the_line_that_the_window_typed_to_start_a_thread_is_no_command_that_was_run() {
    for line in [
        r#""$CURSIO_BIN" acp --name "Claude Code" -- npx -y @agentclientprotocol/claude-agent-acp"#,
        r#""$CURSIO_BIN" acp --name "Codex" --resume 019e4 --tools panes -- codex-acp"#,
        r#"$CURSIO_BIN acp --name "omp" -- omp acp"#,
        r#"  "$CURSIO_BIN" acp -- pi"#,
    ] {
        assert!(is_own_launch(line), "{line}");
        assert!(!worth_looking_for(line.trim()), "{line}");
    }
    // What a person types that looks a little like it is theirs: another program, another variable, the variable itself.
    for line in ["cursio acp --help", "echo \"$CURSIO_BIN\"", "echo $CURSIO_BIN", "$CURSIO_BINARY run", "export CURSIO_BIN=/tmp/cursio", "ls -la"] {
        assert!(!is_own_launch(line), "{line}");
        assert!(worth_looking_for(line), "{line}");
    }
}

#[test]
fn a_shells_file_lists_the_commands_that_were_run_and_not_the_lines_that_started_threads() {
    let zsh = b": 1700000001:0;ls -la\n: 1700000002:0;\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx claude\n: 1700000003:0;git status\n";
    assert_eq!(parse(Kind::Zsh, zsh), ["ls -la", "git status"]);
    let bash = b"ls\n\"$CURSIO_BIN\" acp --name \"Codex\" -- codex-acp\ncd /tmp\n";
    assert_eq!(parse(Kind::Bash, bash), ["ls", "cd /tmp"]);
}
