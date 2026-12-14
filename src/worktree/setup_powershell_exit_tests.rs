//! A setup that the real Windows PowerShell ran and that went wrong is a setup that FAILED, whichever way it went wrong, and one that went well is done: `run_command` judges the run by the
//! number that the shell ends with, and PowerShell's `-Command` ends with 0 for some scripts that went wrong (an error that did not stop it, before a command that went well), so each way that
//! a line can end badly is run here, as the project's setup is (`setup_shell`'s own flags, no profile, the line as one argument). The ways that a setup of `cmd` and of a Unix shell can end badly are
//! pinned beside the setup itself (`worktree::tests`); PowerShell is the one that those do not run.

#[cfg(windows)]
use super::*;

/// What the setup `line` came to, as the real Windows PowerShell ran it in a folder of its own, and what it said (the log is read before the folder is taken away).
#[cfg(windows)]
fn ran(line: &str) -> (Setup, String) {
    let dir = crate::testkit::scratch::Scratch::new("setup powershell exit");
    dir.create();
    let (top, new) = (dir.join("top"), dir.join("new"));
    fs::create_dir_all(&top).unwrap();
    fs::create_dir_all(&new).unwrap();
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let flags = crate::os_shell::command_args(&powershell);
    let done = run_setup(&powershell, &flags, &new, &top, "t", line, crate::testkit::slack_for(Duration::from_secs(60)), &Stop::default());
    let log = match &done {
        Setup::Done { log, .. } | Setup::Failed { log, .. } | Setup::Stopped { log, .. } => fs::read_to_string(log).unwrap_or_default(),
        Setup::Nothing => String::new(),
    };
    (done, log)
}

#[cfg(windows)]
#[test]
fn on_windows_a_setup_that_powershell_ran_and_that_ended_with_a_number_is_failed_with_that_number() {
    let (done, log) = ran("echo trouble; exit 3");
    let Setup::Failed { why, .. } = done else { panic!("{done:?}: {log}") };
    assert_eq!(why, "exited with code 3", "{log}");
    assert!(log.contains("trouble"), "what it said is kept: {log}");
}

#[cfg(windows)]
#[test]
fn on_windows_a_setup_that_powershell_ran_and_that_threw_or_ran_no_program_or_a_program_that_failed_is_a_failed_setup() {
    for line in ["throw 'no way'", "zz-not-a-program-zz --install", "Get-Item -LiteralPath .\\no-such-file-zz", "cmd /c exit 5", "Write-Output 'before'; cmd /c exit 7"] {
        let (done, log) = ran(line);
        assert!(matches!(done, Setup::Failed { .. }), "{line:?} was told as {done:?}: {log}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_setup_that_powershell_ran_and_that_went_well_is_done_with_what_it_said_kept() {
    for line in ["echo fine", "echo fine; cmd /c exit 0", "Get-Item -LiteralPath ."] {
        let (done, log) = ran(line);
        assert!(matches!(done, Setup::Done { .. }), "{line:?} was told as {done:?}: {log}");
    }
    let (_, log) = ran("echo fine");
    assert!(log.contains("fine"), "{log}");
}
