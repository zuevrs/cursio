//! The line that starts an agent in a pane of Git Bash, where the agent's only file is a `.cmd` (b1551). The installer of Cursor Agent for Windows leaves
//! `cursor-agent.cmd` and `cursor-agent.ps1` and no file that a bash runs by the bare name, so `cursor-agent` typed into a Git Bash was
//! `bash: cursor-agent: command not found`. The line names the file with its ending there, which a bash finds and runs. npm leaves a script with no ending
//! beside its `.cmd` shim, which the bare name finds, and that is left as it was. `shim_tests` has the lines for PowerShell and `cmd`.

use super::*;
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;

const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A folder of the test's own with `files` in it, each of them empty.
fn folder_with(name: &str, files: &[&str]) -> Scratch {
    let folder = Scratch::new(name);
    folder.create();
    for file in files {
        std::fs::write(folder.join(file), "").unwrap();
    }
    folder
}

/// What `agents::find` says of a bare name in that folder on Windows: the file that has an ending of a program (a file with no ending is none there).
fn found_in(folder: &Scratch) -> impl Fn(&str) -> Option<PathBuf> + '_ {
    move |name| ["cmd", "bat"].iter().map(|ending| folder.join(format!("{name}.{ending}"))).find(|file| file.is_file())
}

#[test]
fn an_agent_whose_only_file_is_a_cmd_is_named_with_its_ending_in_a_git_bash() {
    let cursor = folder_with("git-bash-cursor-agent", &["cursor-agent.cmd", "cursor-agent.ps1"]);
    let go = |line: &str| through_cmd_for(Path::new(GIT_BASH), line, found_in(&cursor));
    assert_eq!(go("cursor-agent\r"), "cursor-agent.cmd\r");
    assert_eq!(go("cursor-agent"), "cursor-agent.cmd", "a line typed without its Return");
    assert_eq!(go("cursor-agent --resume abc-1\r"), "cursor-agent.cmd --resume abc-1\r");
    assert_eq!(go("cursor-agent chat 'fix the build; then ship'\r"), "cursor-agent.cmd chat 'fix the build; then ship'\r", "a quote keeps its words");
    // A batch file of the person's is the same: it is its ending that a bash does not add.
    let theirs = folder_with("git-bash-wrapper", &["wrapper.bat"]);
    assert_eq!(through_cmd_for(Path::new(GIT_BASH), "wrapper --x\r", found_in(&theirs)), "wrapper.bat --x\r");
}

#[test]
fn an_agent_that_npm_left_a_script_of_beside_its_shim_is_run_by_the_bare_name_as_it_was() {
    let npm = folder_with("git-bash-npm", &["codex", "codex.cmd", "codex.ps1"]);
    for line in ["codex\r", "codex resume abc-1\r", "codex"] {
        assert_eq!(through_cmd_for(Path::new(GIT_BASH), line, found_in(&npm)), line, "{line:?}");
    }
}

#[test]
fn every_other_shell_and_every_line_that_is_the_persons_own_goes_as_it_did() {
    let cursor = folder_with("git-bash-as-it-was", &["cursor-agent.cmd", "cursor-agent.ps1"]);
    // A shell that is not a Git Bash reads the bare name its own way: `cmd` finds the `.cmd`, and a bash that is no place (or WSL's, which starts a Linux
    // where a file of Windows is no program) is not told to be one.
    for shell in [r"C:\Windows\System32\cmd.exe", "/bin/zsh", "bash", r"C:\Windows\System32\bash.exe", r"C:\Windows\System32\wsl.exe"] {
        assert_eq!(through_cmd_for(Path::new(shell), "cursor-agent\r", found_in(&cursor)), "cursor-agent\r", "{shell}");
    }
    // In a Git Bash: a program that is not found, a way, a name with its ending, a quote or a variable at the front, more than one command, and nothing.
    for line in [
        "nothing-here\r",
        "./cursor-agent\r",
        "cursor-agent.cmd\r",
        "\"cursor-agent\"\r",
        "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp\r",
        "FORCE_COLOR=1 cursor-agent\r",
        "cd src; cursor-agent\r",
        "cursor-agent; ls\r",
        "cursor-agent | more\r",
        "cursor-agent > out.txt\r",
        "\r",
        "",
    ] {
        assert_eq!(through_cmd_for(Path::new(GIT_BASH), line, found_in(&cursor)), line, "{line:?}");
    }
}
