//! The line that starts an agent in a pane, as the shell of the pane takes it (`build228` t3, the launch line of `agent start`; the Thread's own line is
//! `bin_tests`'s). npm makes a `.cmd` shim and a `.ps1` for each program it installs, PowerShell takes the `.ps1`, and where scripts are not allowed (the default of
//! Windows) `codex` typed into it starts nothing: the line goes through `cmd /c`, which runs the shim. Every shell is tried on every system.

use super::*;
use std::path::PathBuf;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A computer where npm put Codex, OpenCode and pi (each a `.cmd` shim, with a `.ps1` beside it), Claude Code's own installer made `claude.exe`, and a person's
/// wrapper is a batch file: what `agents::find` says of a bare name.
fn found(name: &str) -> Option<PathBuf> {
    let npm = r"C:\Users\a\AppData\Roaming\npm";
    match name {
        "codex" | "opencode" | "pi" => Some(PathBuf::from(format!(r"{npm}\{name}.cmd"))),
        "claude" => Some(PathBuf::from(r"C:\Users\a\.local\bin\claude.exe")),
        "wrapper" => Some(PathBuf::from(r"C:\tools\wrapper.BAT")),
        _ => None,
    }
}

#[test]
fn an_agent_that_npm_made_a_cmd_shim_of_is_started_through_cmd_in_powershell_and_every_other_line_goes_as_it_was() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let go = |line: &str| through_cmd_for(Path::new(shell), line, found);
        // The shims of npm, and a batch file, with what follows the program as the person's.
        assert_eq!(go("codex\r"), "cmd /c codex\r", "{shell}");
        assert_eq!(go("codex"), "cmd /c codex", "{shell}: a line typed without its Return");
        assert_eq!(go("codex resume abc-1\r"), "cmd /c codex resume abc-1\r", "{shell}");
        assert_eq!(go("opencode --session ses_1\r"), "cmd /c opencode --session ses_1\r", "{shell}");
        assert_eq!(go("pi 'fix the build; then ship'\r"), "cmd /c pi 'fix the build; then ship'\r", "{shell}: a quote keeps its words");
        assert_eq!(go("wrapper --x\r"), "cmd /c wrapper --x\r", "{shell}: a `.BAT` is a batch file as a `.cmd` is");
        // As it was: a program that is an `.exe`, one that is not found, a way, a quote or a variable at the front, more than one command, and nothing.
        for line in [
            "claude --resume\r",
            "nothing-here\r",
            "C:\\Users\\a\\AppData\\Roaming\\npm\\codex.cmd\r",
            ".\\codex\r",
            "& 'C:\\Users\\a\\AppData\\Roaming\\npm\\codex.cmd'\r",
            "\"codex\"\r",
            "$env:CODEX_HOME='x'; codex\r",
            "& \"$env:CURSIO_BIN\" acp --name \"Codex\" -- npx -y @agentclientprotocol/codex-acp\r",
            "cd src; codex\r",
            "codex; ls\r",
            "codex | more\r",
            "codex > out.txt\r",
            "cmd /c codex\r",
            "\r",
            "",
        ] {
            assert_eq!(go(line), line, "{shell}: {line:?}");
        }
    }
    // `cmd` runs a bare name as it is (its own search takes the shim), and so does any shell that reads as a POSIX one does, but a Git Bash.
    for shell in [CMD, "/bin/zsh", "bash"] {
        for line in ["codex\r", "codex resume abc-1\r", "opencode\r"] {
            assert_eq!(through_cmd_for(Path::new(shell), line, found), line, "{shell}: {line:?}");
        }
    }
    // Mended to the new fact (b1551): a Git Bash finds no `.cmd` by its bare name, and where no script with no ending stands beside the shim (the files of this
    // table are no computer's, so none does) the line names the file with its ending. `git_bash_cmd_tests` has the folders of npm, whose script is run as it was.
    for (typed, named) in [("codex\r", "codex.cmd\r"), ("codex resume abc-1\r", "codex.cmd resume abc-1\r"), ("opencode\r", "opencode.cmd\r")] {
        assert_eq!(through_cmd_for(Path::new(GIT_BASH), typed, found), named, "{typed:?}");
    }
}
