//! The line that the scheduler types for a program that is to end its pane with it (`PROGRAM; exit`, which `with_exit_for` spells for the shell: `; exit $LASTEXITCODE` for
//! PowerShell), when the program is a shim of npm. A line that starts an agent has the program alone on it (`shim_tests`); the line of a schedule has the exit after it, and the
//! exit made it more than one command, so it went to PowerShell as it was, which takes the `.ps1` that npm leaves beside the shim, and a computer that has not allowed scripts (its
//! default) started nothing. The program before the exit is what is read now. Every shell is tried on every system; the one test that runs a line is Windows's own.

use super::*;
use std::path::PathBuf;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A computer where npm put Codex and pi (each a `.cmd` shim, with a `.ps1` beside it), Claude Code's own installer made `claude.exe`, and a person's wrapper is a batch file:
/// what `agents::find` says of a bare name.
fn found(name: &str) -> Option<PathBuf> {
    let npm = r"C:\Users\a\AppData\Roaming\npm";
    match name {
        "codex" | "pi" => Some(PathBuf::from(format!(r"{npm}\{name}.cmd"))),
        "claude" => Some(PathBuf::from(r"C:\Users\a\.local\bin\claude.exe")),
        "wrapper" => Some(PathBuf::from(r"C:\tools\wrapper.BAT")),
        _ => None,
    }
}

#[test]
fn a_scheduled_line_that_ends_its_pane_with_a_shim_of_npm_goes_through_cmd_in_powershell_and_keeps_its_exit() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let scheduled = |program_line: &str| with_exit_for(Path::new(shell), &format!("{program_line}; exit"));
        let go = |line: &str| through_cmd_for(Path::new(shell), line, found);
        let line = scheduled("codex exec 'fix the build; then ship'");
        assert!(line.ends_with("; exit $LASTEXITCODE"), "the exit that keeps the code of the program: {line}");
        assert_eq!(go(&line), format!("cmd /c {line}"), "{shell}: the program is what is read, and what follows it is the person's and the exit's");
        assert_eq!(go(&format!("{line}\r")), format!("cmd /c {line}\r"), "{shell}: with its Return");
        assert_eq!(go(&scheduled("wrapper --x")), format!("cmd /c {}", scheduled("wrapper --x")), "{shell}: a `.BAT` is a batch file as a `.cmd` is");
        // Commands that `&&` joins are each read, and the exit stays at the end.
        let chain = scheduled("cd src && codex test");
        assert_eq!(go(&chain), format!("{}; exit $LASTEXITCODE", PowerShell.and_then("cd src", "cmd /c codex test")), "{shell}");
        // As it was: a program that is an `.exe`, one that is not found, a way, a quote at the front, more than one command or a pipe before the exit, and an exit alone.
        for program_line in [
            "claude -p x",
            "nothing-here",
            "C:\\Users\\a\\AppData\\Roaming\\npm\\codex.cmd",
            "\"codex\" x",
            "cd src; codex",
            "codex | more",
            "codex > out.txt",
            "",
        ] {
            let line = scheduled(program_line);
            assert_eq!(go(&line), line, "{shell}: {line:?}");
        }
        // An exit that is not at the end, or is not the one that `with_exit_for` makes, is the person's own words.
        for line in ["codex; exit $LASTEXITCODE; ls", "codex; exit", "codex; exit 3"] {
            assert_eq!(go(line), line, "{shell}: {line:?}");
        }
    }
}

#[test]
fn a_scheduled_line_in_a_git_bash_names_the_file_of_a_program_that_has_only_a_cmd_and_every_other_shell_gets_it_as_it_was() {
    // A Git Bash is typed `PROGRAM; exit` as it stands (`with_exit_for`), and finds no `.cmd` by the bare name: the program before the exit is named with its ending.
    assert_eq!(through_cmd_for(Path::new(GIT_BASH), "codex exec x; exit", found), "codex.cmd exec x; exit");
    assert_eq!(through_cmd_for(Path::new(GIT_BASH), "codex exec x; exit\r", found), "codex.cmd exec x; exit\r");
    for line in ["claude -p x; exit", "nothing-here; exit", "cd src; codex; exit", "codex | more; exit"] {
        assert_eq!(through_cmd_for(Path::new(GIT_BASH), line, found), line, "{line:?}");
    }
    // `cmd` runs the shim by its bare name, and the shells of a Unix read the line as it is.
    assert_eq!(through_cmd_for(Path::new(CMD), &with_exit_for(Path::new(CMD), "codex x; exit"), found), "codex x & exit");
    for shell in ["/bin/zsh", "/bin/sh", "bash"] {
        assert_eq!(through_cmd_for(Path::new(shell), "codex x; exit", found), "codex x; exit", "{shell}");
    }
}

/// The line of a schedule as the real Windows PowerShell reads it, with scripts not allowed (what a computer has by default) and a folder of npm's shape first on the PATH: a shim
/// that prints its arguments and ends with a code of its own, and a script beside it that PowerShell takes first.
#[cfg(windows)]
#[test]
fn on_windows_the_shim_of_a_scheduled_line_runs_where_scripts_are_not_allowed_and_the_pane_ends_with_its_code() {
    let folder = crate::testkit::scratch::Scratch::new("exit shim real");
    folder.create();
    crate::testkit::stage_windows::batch(&folder, "codex", "echo shim %*\nexit /b 7");
    std::fs::write(folder.join("codex.ps1"), "Write-Output 'script'\nexit 3\n").unwrap();
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let path = format!("{};{}", folder.display(), old_path.to_string_lossy());
    let run = |line: &str| {
        let mut command = crate::os_exec::command(&powershell);
        command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Restricted", "-Command", line]).env("PATH", &path);
        command.output().expect("PowerShell starts")
    };
    let scheduled = with_exit_for(&powershell, "codex exec fix; exit");
    let typed = through_cmd_for(&powershell, &scheduled, |name| crate::agents::find(name, std::slice::from_ref(&folder.to_path_buf())));
    let mended = run(&typed);
    let said = String::from_utf8_lossy(&mended.stdout).to_string();
    assert!(said.contains("shim exec fix"), "the shim ran with its arguments: {said:?} / {}", String::from_utf8_lossy(&mended.stderr));
    assert_eq!(mended.status.code(), Some(7), "the pane ends with the code that the program left: {typed}");
    // The line as it was written reaches the script that PowerShell takes first, which the policy refuses: the shim never runs.
    let written = run(&scheduled);
    assert!(!String::from_utf8_lossy(&written.stdout).contains("shim"), "{scheduled}");
    assert_ne!(written.status.code(), Some(7), "{scheduled}");
}
