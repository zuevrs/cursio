//! What the cap on a helper's power reads of a line on Windows, where the shell of a pane is PowerShell or cmd and not a Unix shell (`power.rs`:
//! `is_script_flag`, `commands_of`, `commands_in`): the script that those two are given, a path written with backslashes, and the escapes that they
//! have. Pure: no pane and no process. A Unix reads the same lines as it did, and each test says what it reads there; the Unix way is read by
//! `power_tests.rs`.

use super::power::*;

/// What a start line asks for.
fn asks(line: &str) -> Level {
    asked_by(line)
}

#[test]
fn the_script_that_a_windows_shell_is_given_is_read_as_the_script_that_a_unix_shell_is_given() {
    // cmd takes its script after /c or /k, and PowerShell after -Command or the part of it that tells it from the other options (-c, -com), in any case
    // and with `.exe` after the name of the shell; a word that only looks like such an option (`-ExecutionPolicy`) is not the one that is read, and
    // does not hide the real one that comes after it. A Unix names none of the three a shell (`procinfo::is_shell`), so there the quoted script is
    // one word of a program that is no agent's, and the line asks for nothing that is known.
    let wants = if cfg!(windows) { Level::Full } else { Level::Unknown };
    for line in [
        r#"cmd /c "claude --dangerously-skip-permissions""#,
        r#"cmd.exe /d /k "claude --dangerously-skip-permissions""#,
        r#"CMD /C "claude --dangerously-skip-permissions""#,
        r#"powershell -Command "claude --dangerously-skip-permissions""#,
        r#"powershell.exe -c "claude --dangerously-skip-permissions""#,
        r#"pwsh -NoProfile -Command "claude --dangerously-skip-permissions""#,
        r#"pwsh -com "claude --dangerously-skip-permissions""#,
        r#"powershell.exe -ExecutionPolicy Bypass -Command "& { claude --dangerously-skip-permissions }""#,
    ] {
        assert_eq!(asks(line), wants, "{line}");
    }
    // A script that names no agent asks for nothing, whichever way the shell is given it.
    for line in [r#"cmd /c "echo hello""#, r#"powershell -Command "Get-ChildItem""#, r#"pwsh -ExecutionPolicy Bypass -Command "echo hello""#] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
}
