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
    // does not hide the real one that comes after it. A Unix names neither `cmd` nor `powershell` a shell (`procinfo::is_shell`), so there the quoted script is
    // one word of a program that is no agent's, and the line asks for nothing that is known. Mended to the NEW fact (b2690): it does name `pwsh` one (PowerShell 7 is
    // run on a Mac and a Linux too), so the lines of `pwsh` are read to the script everywhere.
    let wants = if cfg!(windows) { Level::Full } else { Level::Unknown };
    for line in [r#"pwsh -NoProfile -Command "claude --dangerously-skip-permissions""#, r#"pwsh -com "claude --dangerously-skip-permissions""#, r#"/usr/local/bin/pwsh -c "claude --dangerously-skip-permissions""#] {
        assert_eq!(asks(line), Level::Full, "{line}");
    }
    for line in [
        r#"cmd /c "claude --dangerously-skip-permissions""#,
        r#"cmd.exe /d /k "claude --dangerously-skip-permissions""#,
        r#"CMD /C "claude --dangerously-skip-permissions""#,
        r#"powershell -Command "claude --dangerously-skip-permissions""#,
        r#"powershell.exe -c "claude --dangerously-skip-permissions""#,
        r#"powershell.exe -ExecutionPolicy Bypass -Command "& { claude --dangerously-skip-permissions }""#,
    ] {
        assert_eq!(asks(line), wants, "{line}");
    }
    // A script that names no agent asks for nothing, whichever way the shell is given it.
    for line in [r#"cmd /c "echo hello""#, r#"powershell -Command "Get-ChildItem""#, r#"pwsh -ExecutionPolicy Bypass -Command "echo hello""#] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
}

#[test]
fn a_line_is_read_also_the_way_that_powershell_and_cmd_read_it_where_a_pane_may_hold_one_of_them() {
    // On Windows the shell of a pane is PowerShell or cmd. There a backslash is a part of a path and no escape (a Unix shell drops it and joins the
    // letters, so `C:\Users\me\claude.cmd` is the one word `C:Usersmeclaude.cmd`, which is no agent's), and a backtick (PowerShell) or a caret (cmd)
    // only quotes the letter after it (a Unix shell reads a backtick as the end of a command, and a caret as a letter), so a line is read both ways
    // and asks for what the higher reading says. A Unix reads the one way only, and these lines ask for nothing that is known there.
    let wants = if cfg!(windows) { Level::Full } else { Level::Unknown };
    for line in [
        r"C:\Users\me\AppData\Roaming\npm\claude.cmd --dangerously-skip-permissions",
        r"C:\Users\me\AppData\Roaming\npm\codex.cmd --dangerously-bypass-approvals-and-sandbox",
        r".\claude.cmd --dangerously-skip-permissions",
        "cla`ude --dangerously-skip-permissions",
        "cla^ude --dangerously-skip-permissions",
        r#"cmd /c "C:\Users\me\bin\cla^ude.exe --dangerously-skip-permissions""#,
    ] {
        assert_eq!(asks(line), wants, "{line}");
    }
    // What was read before is read still: a plain start everywhere, and a path in quotes, which keeps its backslashes and is a path to the agent
    // only where a backslash separates (a Unix reads the name that stands after the last slash, and there is none).
    assert_eq!(asks(r#"& "C:\Users\me\AppData\Roaming\npm\claude.cmd" --dangerously-skip-permissions"#), wants);
    assert_eq!(asks("claude --dangerously-skip-permissions"), Level::Full);
    // A line that names a path and no agent asks for nothing.
    assert_eq!(asks(r"notepad C:\notes\claude.txt"), Level::Unknown);
}
