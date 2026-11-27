//! The line that starts a program in a pane when it begins in quotes (`start_line_for`): a program that is named by a path with a space in it is typed so (`"C:\Program Files\x\agent.exe" --acp`,
//! which the catalogue writes for a path from a drive and a person writes for a program of their own), and PowerShell, the shell of a pane on Windows, reads such a line as a string and then
//! words that are no command (`Unexpected token '--acp' in expression or statement`). The call operator makes it the command it was written as. Every shell is tried on every system; the one
//! test that runs a line is Windows's own.

use super::*;
use std::path::PathBuf;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A computer where npm put Codex (a `.cmd` shim, with a `.ps1` beside it) and Claude Code's own installer made `claude.exe`: what `agents::find` says of a bare name.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "codex" => Some(PathBuf::from(r"C:\Users\a\AppData\Roaming\npm\codex.cmd")),
        "claude" => Some(PathBuf::from(r"C:\Users\a\.local\bin\claude.exe")),
        _ => None,
    }
}

#[test]
fn a_line_that_begins_in_quotes_is_given_the_call_operator_for_powershell() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let go = |line: &str| start_line_for(Path::new(shell), line, found);
        // The line of a program named by a path with a space in it, as the catalogue types it and as a person does, with either quote.
        assert_eq!(go(r#""C:\Program Files\Tools\agent.exe" --acp"#), r#"& "C:\Program Files\Tools\agent.exe" --acp"#, "{shell}");
        assert_eq!(go(r"'C:\Program Files\Tools\agent.exe' --acp"), r"& 'C:\Program Files\Tools\agent.exe' --acp", "{shell}");
        // What ends the line stays, and so does the exit that a schedule ends its pane with.
        assert_eq!(go("\"C:\\Program Files\\Tools\\agent.exe\" --acp\r"), "& \"C:\\Program Files\\Tools\\agent.exe\" --acp\r", "{shell}");
        let scheduled = with_exit_for(Path::new(shell), "\"C:\\Program Files\\Tools\\agent.exe\" --x; exit");
        assert!(scheduled.ends_with("; exit $LASTEXITCODE"), "{scheduled}");
        assert_eq!(go(&scheduled), format!("& {scheduled}"), "{shell}");
        // What was read for a shim of npm is read as it was: through `cmd`, and not a line that begins in quotes.
        assert_eq!(go("codex exec x"), "cmd /c codex exec x", "{shell}");
    }
}

#[test]
fn every_other_line_and_every_other_shell_reads_a_line_that_begins_in_quotes_as_it_was() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let go = |line: &str| start_line_for(Path::new(shell), line, found);
        // Cursio's own program is spelt with the operator already (`with_bin_for`), and a person's own operator is one.
        let own = with_bin_for(Path::new(shell), "\"$CURSIO_BIN\" acp --name \"A\" -- \"C:\\Program Files\\Tools\\agent.exe\" --acp");
        assert!(own.starts_with("& \"$env:CURSIO_BIN\" acp"), "{own}");
        assert_eq!(go(&own), own, "{shell}");
        for line in ["& \"C:\\Program Files\\x\\a.exe\" --a", "claude -p x", "C:\\Tools\\agent.exe --acp", "nothing-here --x", ""] {
            assert_eq!(go(line), line, "{shell}: {line:?}");
        }
    }
    // `cmd` reads a quote at the front as the name of a program, and a bash does too (a Git Bash also reads the bare name of a shim as it was).
    for shell in [CMD, GIT_BASH, "/bin/sh", "/bin/zsh", "bash"] {
        for line in ["\"C:\\Program Files\\Tools\\agent.exe\" --acp", "'C:\\Program Files\\Tools\\agent.exe' --acp"] {
            assert_eq!(start_line_for(Path::new(shell), line, found), line, "{shell}: {line:?}");
        }
    }
}

/// A program in a folder with spaces in its name (a `.cmd`, which is what a package manager installs and which the real Windows PowerShell runs by its path) started from the line that names
/// it in quotes: the line as it was written is a string to PowerShell, and the line that is typed for it starts the program with the words that follow.
#[cfg(windows)]
#[test]
fn on_windows_a_program_in_a_folder_with_a_space_is_started_by_powershell_from_the_line_that_names_it_in_quotes() {
    let folder = crate::testkit::scratch::Scratch::new("quoted start real");
    folder.create();
    let program = crate::testkit::stage_windows::batch(&folder.join("Program Files (x86)").join("My Agent"), "agent", "echo started %*");
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let run = |line: &str| {
        let mut command = crate::os_exec::command(&powershell);
        command.args(command_args(&powershell));
        push_line(&mut command, &powershell, line);
        command.output().expect("PowerShell starts")
    };
    let written = format!("\"{}\" --acp", program.display());
    let typed = start_line_for(&powershell, &written, |_| None);
    assert_eq!(typed, format!("& {written}"));
    let said = String::from_utf8_lossy(&run(&typed).stdout).to_string();
    assert!(said.contains("started --acp"), "the program of the line was started: {said:?}");
    assert!(!String::from_utf8_lossy(&run(&written).stdout).contains("started"), "the line as it was written starts nothing: {written}");
}
