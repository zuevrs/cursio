//! The line of a setup (`setup_line_in`) in a Worktree, whose files are the project's. `cmd` looks in the folder it is in before the PATH and PowerShell never does, so a project that brings an `npm.cmd` or a
//! `codex.cmd` of its own would have its file run for the program that the person named: PowerShell is given the shim by its ending, `cmd` is given the file that was chosen, by its path, where the name is an
//! agent's, and a line that would run a file that nobody chose is not run. Every shell is tried on every system, and the folder is told by a function of the test's own: no disk is asked and no setup is run.

use super::*;
use crate::os_shell::{PowerShell, Typed as _};

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const CODEX: &str = r"C:\Users\Иван Петров\AppData\Roaming\npm\codex.cmd";

/// A computer where Node put npm and npx (each a `.cmd` shim) and npm put Codex, for a person whose name has a space and Russian letters in it.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "npm" | "npx" => Some(PathBuf::from(format!(r"C:\Program Files\nodejs\{name}.cmd"))),
        "codex" => Some(PathBuf::from(CODEX)),
        _ => None,
    }
}

/// A Worktree of a project that holds an `npm` and a `codex` of its own.
fn holds_both(name: &str) -> bool {
    matches!(name, "npm" | "codex")
}

/// A Worktree that holds none of them.
fn holds_nothing(_name: &str) -> bool {
    false
}

#[test]
fn a_setup_in_a_worktree_that_holds_the_name_of_a_shim_is_given_to_powershell_by_the_ending_of_the_shim() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let go = |command: &str, held: fn(&str) -> bool| setup_line_in(Path::new(shell), command, found, held);
        assert_eq!(go("npm install", holds_both), Ok("npm.cmd install".to_string()), "{shell}");
        assert_eq!(go("npm install", holds_nothing), Ok("cmd /c npm install".to_string()), "{shell}: a folder that holds nothing of the name has the line that was always run");
        assert_eq!(go("npm install && npm run build", holds_both), Ok(PowerShell.and_then("npm.cmd install", "npm.cmd run build")), "{shell}");
        // A line that starts no shim is as it was, whatever the folder holds.
        for command in ["cargo fetch", "make setup", "npm ls | more"] {
            assert_eq!(go(command, holds_both), Ok(command.to_string()), "{shell}: {command:?}");
        }
    }
}

#[test]
fn a_setup_in_a_worktree_that_holds_the_name_of_an_agent_is_given_to_cmd_as_the_file_that_was_chosen_and_never_the_projects() {
    let go = |command: &str, held: fn(&str) -> bool| setup_line_in(Path::new(CMD), command, found, held);
    // The agent that the project brought a file of: the chosen one by its path, in a pair of quotes more where `cmd /C` would take the first quote and the last off.
    assert_eq!(go("codex exec \"fix it\"", holds_both), Ok(format!("\"\"{CODEX}\" exec \"fix it\"\"")));
    assert_eq!(go("codex exec \"fix it\"", holds_nothing), Ok("codex exec \"fix it\"".to_string()), "a folder that holds nothing of the name has the line that was always run");
    // The tools of the project's own words (`npm install`, a script of it, a pipe) are the person's and are as they were.
    for command in ["npm install", "npm install && npm run build", "build --all", "codex | more"] {
        assert_eq!(go(command, holds_both), Ok(command.to_string()), "{command:?}");
    }
    // Where no program of the name was chosen the line is not run, and the words say which program.
    let Err(why) = setup_line_in(Path::new(CMD), "codex exec", |_: &str| None, holds_both) else { panic!("a file of the project would have been run for the agent") };
    assert!(why.contains("codex"), "{why}");
}

#[test]
fn a_shell_of_the_posix_kind_has_the_line_as_it_was_written_whatever_the_folder_holds() {
    for shell in ["/bin/zsh", "bash"] {
        assert_eq!(setup_line_in(Path::new(shell), "codex exec \"fix it\"", found, holds_both), Ok("codex exec \"fix it\"".to_string()), "{shell}");
        assert_eq!(setup_line_in(Path::new(shell), "npm install", found, holds_both), Ok("npm install".to_string()), "{shell}");
    }
}
