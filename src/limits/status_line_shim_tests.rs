//! The status line of the person where it goes to the shell of the pane (no bash was found for it), when its program is a shim of npm (`npx -y ccstatusline@latest`: a `.cmd` with a `.ps1` beside
//! it). PowerShell takes the script first, which a computer that has not allowed scripts (the default of Windows) refuses, and the bar stays empty; the line goes through `cmd /c` there, which runs
//! the shim (`pane_line`, `os_shell::start_line_for`). The test runs the real Windows PowerShell, so it is Windows's own.

use super::*;

#[test]
fn on_windows_a_status_line_that_names_a_shim_of_npm_is_given_to_powershell_through_cmd_and_runs_where_scripts_are_not_allowed() {
    let first = crate::testkit::programs_first::with(&["statusshim"]);
    crate::testkit::stage_windows::batch(first.folder(), "statusshim", "echo shim %*");
    std::fs::write(first.folder().join("statusshim.ps1"), "Write-Output 'script'\r\n").unwrap();
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    // No bash was found for the line, so it goes to the shell of the pane: the real Windows PowerShell here.
    let (shell, line) = original_shell_in("statusshim --bar", None, || powershell.clone()).expect("a line that names no agent is given to the shell");
    assert_eq!(line, "cmd /c statusshim --bar");
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let path = format!("{};{}", first.folder().display(), old_path.to_string_lossy());
    let run = |line: &str| {
        let mut command = crate::os_exec::command(&shell);
        command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Restricted", "-Command", line]).env("PATH", &path);
        String::from_utf8_lossy(&command.output().expect("PowerShell starts").stdout).to_string()
    };
    let said = run(&line);
    assert!(said.contains("shim --bar"), "the shim ran with its words: {said:?}");
    let written = run("statusshim --bar");
    assert!(!written.contains("shim"), "the line as it was written reaches the script that the policy refuses: {written:?}");
}
