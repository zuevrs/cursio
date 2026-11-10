//! The line that starts one of Cursio's own programs (`"$CURSIO_BIN" acp ...`), spelt for the shell that it is typed into (`with_bin_for`). The shells are named by
//! their paths, so these run on every system.

use super::*;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

fn spelt(shell: &str, line: &str) -> String {
    with_bin_for(Path::new(shell), line)
}

#[test]
fn the_line_that_starts_a_thread_is_spelt_as_each_shell_reads_it_and_a_posix_shell_has_it_as_it_was_written() {
    let line = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 --tools panes -- npx -y @agentclientprotocol/claude-agent-acp\r";
    let rest = " acp --name \"Claude Code\" --resume sess-1 --tools panes -- npx -y @agentclientprotocol/claude-agent-acp\r";
    for shell in [PWSH, POWERSHELL, "pwsh", "PowerShell.EXE"] {
        assert_eq!(spelt(shell, line), format!("& \"$env:CURSIO_BIN\"{rest}"), "{shell}");
    }
    for shell in [CMD, "cmd", "CMD.EXE"] {
        assert_eq!(spelt(shell, line), format!("\"%CURSIO_BIN%\"{rest}"), "{shell}");
    }
    for shell in [GIT_BASH, "/bin/zsh", "/bin/sh", "bash", "fish", ""] {
        assert_eq!(spelt(shell, line), line, "{shell}");
    }
}

#[test]
fn the_other_ways_that_a_line_names_the_program_are_spelt_the_same_and_a_longer_name_is_another_variable() {
    for written in ["$CURSIO_BIN acp -- dsh", "${CURSIO_BIN} acp -- dsh", "\"${CURSIO_BIN}\" acp -- dsh", "\"$CURSIO_BIN\" acp -- dsh"] {
        assert_eq!(spelt(PWSH, written), "& \"$env:CURSIO_BIN\" acp -- dsh", "{written}");
        assert_eq!(spelt(CMD, written), "\"%CURSIO_BIN%\" acp -- dsh", "{written}");
        assert_eq!(spelt(GIT_BASH, written), written, "{written}");
    }
    for other in ["$CURSIO_BIN_DIR/x $CURSIO_BINARY", "${CURSIO_BIN_DIR}", "$CURSIO_BI $CURSIO", "cursio acp -- dsh", "claude --resume abc", ""] {
        for shell in [PWSH, CMD, GIT_BASH] {
            assert_eq!(spelt(shell, other), other, "{shell}: {other}");
        }
    }
}

#[test]
fn a_line_that_goes_into_a_folder_first_names_the_program_in_its_own_second_command() {
    assert_eq!(spelt(PWSH, "cd 'a b'; \"$CURSIO_BIN\" acp -- x\r"), "cd 'a b'; & \"$env:CURSIO_BIN\" acp -- x\r");
    assert_eq!(spelt(CMD, "cd /d \"a b\" && \"$CURSIO_BIN\" acp -- x\r"), "cd /d \"a b\" && \"%CURSIO_BIN%\" acp -- x\r");
}

#[test]
fn the_words_of_a_person_in_a_quote_stay_as_they_are_and_only_the_name_of_the_program_is_spelt() {
    for kept in ["claude 'what is $CURSIO_BIN'", "claude \"what is $CURSIO_BIN \\\" here\"", "claude \"an open quote $CURSIO_BIN", "claude 'an open quote $CURSIO_BIN"] {
        for shell in [PWSH, CMD, GIT_BASH] {
            assert_eq!(spelt(shell, kept), kept, "{shell}: {kept}");
        }
    }
    assert_eq!(
        spelt(PWSH, "\"$CURSIO_BIN\" acp --name \"\u{410}\u{433}\u{435}\u{43d}\u{442} $CURSIO_BIN\" -- x"),
        "& \"$env:CURSIO_BIN\" acp --name \"\u{410}\u{433}\u{435}\u{43d}\u{442} $CURSIO_BIN\" -- x"
    );
}

#[test]
fn the_words_of_a_quote_run_to_its_closing_quote_and_a_backslash_keeps_a_double_quote_inside() {
    assert_eq!(quoted_len("'a b' c"), 5);
    assert_eq!(quoted_len(r#""a \" b" c"#), 8);
    assert_eq!(quoted_len("\"\""), 2);
    assert_eq!(quoted_len("'open"), 5, "without a closing quote it is all that is left");
    assert_eq!(quoted_len("'\u{436}' x"), 4, "a letter of two bytes is one thing in it");
}
