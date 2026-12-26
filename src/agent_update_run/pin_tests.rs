//! The line of an update as the shell that runs it needs it said, for the folder that it begins in (`spelt_in`). `cmd` looks in the folder it is in before the PATH and PowerShell never does, so an update that begins
//! in a folder that holds a `claude.exe` of its own would run that file for the agent that was to be updated, and the `cmd /c npm` of a PowerShell would run an `npm.cmd` that the folder holds: PowerShell is given the
//! shim by its ending, `cmd` the file that was chosen, by its path, where the name is an agent's, and a line that would run a file that nobody chose is not run. Every shell is tried on every system, and the folder
//! is told by a function of the test's own: no disk is asked and no update is run.

use super::*;

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const CLAUDE: &str = r"C:\Users\Иван Петров\.local\bin\claude.exe";

/// A computer where Node put npm (a `.cmd` shim) and Claude Code is an `.exe`, for a person whose name has a space and Russian letters in it.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "npm" => Some(PathBuf::from(r"C:\Program Files\nodejs\npm.cmd")),
        "claude" => Some(PathBuf::from(CLAUDE)),
        _ => None,
    }
}

/// A folder that holds an `npm` and a `claude` of its own.
fn holds_both(name: &str) -> bool {
    matches!(name, "npm" | "claude")
}

/// A folder that holds none of them.
fn holds_nothing(_name: &str) -> bool {
    false
}

#[test]
fn an_update_that_begins_in_a_folder_holding_the_name_of_an_agent_runs_the_one_that_was_chosen_in_cmd() {
    let go = |line: &str, held: fn(&str) -> bool| spelt_in(Path::new(CMD), line, found, held);
    // The path of the program in quotes, and a pair of quotes more round the line, where `cmd /C` would take the first quote and the last off.
    assert_eq!(go("claude update", holds_both), Ok(format!("\"\"{CLAUDE}\" update\"")));
    assert_eq!(go("claude update", holds_nothing), Ok("claude update".to_string()), "a folder that holds nothing of the name has the line that was always run");
    // The tools that an update runs are not an agent's name, and the line of one is as it was.
    assert_eq!(go("npm install -g @anthropic-ai/claude-code", holds_both), Ok("npm install -g @anthropic-ai/claude-code".to_string()));
    // Where no file was chosen for the name that the folder holds, nothing is run, and the words say which program.
    let Err(why) = spelt_in(Path::new(CMD), "claude update", |_: &str| None, holds_both) else { panic!("a file of the folder would have been run for the agent") };
    assert!(why.contains("claude"), "{why}");
}

#[test]
fn an_update_that_begins_in_a_folder_holding_the_name_of_a_shim_is_given_to_powershell_by_the_ending_of_the_shim() {
    let line = "npm install -g @anthropic-ai/claude-code";
    assert_eq!(spelt_in(Path::new(PWSH), line, found, holds_both), Ok("npm.cmd install -g @anthropic-ai/claude-code".to_string()));
    assert_eq!(spelt_in(Path::new(PWSH), line, found, holds_nothing), Ok("cmd /c npm install -g @anthropic-ai/claude-code".to_string()), "a folder that holds nothing of the name has the line that was always run");
    assert_eq!(spelt_in(Path::new(PWSH), "claude update", found, holds_both), Ok("claude update".to_string()), "an `.exe` is run by PowerShell by the name, which it looks for in the PATH only");
}

#[test]
fn a_shell_of_the_posix_kind_has_the_line_as_it_was_written_whatever_the_folder_holds() {
    for shell in ["/bin/zsh", "bash"] {
        assert_eq!(spelt_in(Path::new(shell), "claude update", found, holds_both), Ok("claude update".to_string()), "{shell}");
    }
}

#[test]
fn the_selected_batch_shim_has_no_name_lookup_or_expansion() {
    let path = Path::new(r"C:\Tools & SDK!\bin\omp.CMD");
    assert_eq!(batch_line(path, "update").unwrap(), r#"""C:\Tools & SDK!\bin\omp.CMD" update""#);
    for unsafe_path in [r"omp.cmd", r"C:\%PATH%\omp.cmd", "C:\\bad\nname.cmd", r#"C:\bad" & run.cmd"#] {
        assert!(batch_line(Path::new(unsafe_path), "update").is_err());
    }
    assert!(update_args("omp update & exit").is_none());
    assert!(update_args("pi update --self").is_some());
    assert!(update_args("opencode upgrade").is_some());
}

#[cfg(windows)]
#[test]
fn the_chosen_cmd_runs_even_with_a_shadow_in_the_start_folder() {
    let scratch = crate::testkit::scratch::Scratch::new("batch-launch");
    scratch.create();
    let dir = scratch.path().join("chosen & tools!");
    std::fs::create_dir(&dir).unwrap();
    let selected = dir.join("omp.cmd");
    std::fs::write(&selected, b"@echo off\r\nif not \"%1\"==\"update\" exit /b 4\r\nexit /b 0\r\n").unwrap();
    std::fs::write(scratch.path().join("omp.cmd"), b"@exit /b 8\r\n").unwrap();
    let status = selected_command(Path::new(CMD), &selected, "update").unwrap().current_dir(scratch.path())
        .env("PATH", scratch.path()).stdin(Stdio::null()).status().unwrap();
    assert!(status.success());
}

#[cfg(windows)]
#[test]
fn powershell_receives_the_chosen_script_as_one_file_argument() {
    let path = Path::new(r"C:\Tools & $build\omp.ps1");
    let command = selected_command(Path::new(PWSH), path, "update").unwrap();
    let args: Vec<_> = command.get_args().collect();
    assert!(args.windows(2).any(|pair| pair[0] == "-File" && pair[1] == path.as_os_str()));
    assert!(selected_command(Path::new(CMD), path, "update").is_err());
}
