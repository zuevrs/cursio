//! The path of a file that an agent's hook names is shown from the folder the agent works in: on Windows the names of the path have `\`
//! between them, and a path below the folder is told as such.

use super::*;

#[test]
fn a_path_below_the_folder_of_the_work_is_shown_without_the_folder() {
    assert_eq!(relative("/work/app/src/a.rs", Some("/work/app")), "src/a.rs");
    assert_eq!(relative("/work/app/src/a.rs", Some("/work/app/")), "src/a.rs");
    // A folder with the same beginning is another folder, and the folder itself is not a path below it.
    assert_eq!(relative("/work/application/a.rs", Some("/work/app")), "/work/application/a.rs");
    assert_eq!(relative("/work/app", Some("/work/app")), "/work/app");
    assert_eq!(relative("/elsewhere/a.rs", None), "/elsewhere/a.rs");
}

#[test]
#[cfg(windows)]
fn a_windows_path_below_the_folder_of_the_work_is_shown_without_the_folder() {
    assert_eq!(relative(r"C:\work\app\src\a.rs", Some(r"C:\work\app")), r"src\a.rs");
    assert_eq!(relative(r"C:\work\app\src\a.rs", Some(r"C:\work\app\")), r"src\a.rs");
    assert_eq!(relative(r"C:\work\application\a.rs", Some(r"C:\work\app")), r"C:\work\application\a.rs");
    assert_eq!(relative(r"C:\work\app", Some(r"C:\work\app")), r"C:\work\app");
}

/// Claude Code reads the `command` of a hook as Git Bash does on Windows, and as PowerShell does where it has no Git Bash (its hooks reference). Without Git Bash only an exit
/// of 0 or 2 is a verdict, and a `PreToolUse` or `PermissionRequest` command hook that fails can then BLOCK the tool call it was run for ("Failed hooks on Windows without Git
/// Bash"); `PermissionRequest` is one of the events that Cursio puts a hook on. So what Cursio writes there is ONE line that `cmd`, PowerShell and a Git Bash read the same,
/// and that runs nothing, says nothing and exits 0 wherever Cursio is not what started the agent (no `CURSIO_BIN` in its environment, and no server of Cursio's to tell): a line
/// that failed there would hold up a tool call of Claude Code. The two lines of Windows are asked on every system, and what is written for Claude Code is asked of the one
/// that this system writes.
#[test]
fn claudes_command_on_windows_is_the_one_powershell_line_and_is_silent_outside_cursio() {
    let pane = format!("if ({0}) {{ & ({0}) hook claude }}", crate::os_shell::HOOK_BIN);
    let one_line = |line: &str| {
        assert!(line.starts_with("powershell.exe -NoProfile -NonInteractive -Command \"") && line.ends_with('"'), "{line}");
        assert_eq!(line.matches('"').count(), 2, "one quoted line, and no quote inside it: {line}");
        // What each of the three shells reads by its own rules is not in it, and it is one line.
        assert!(!line.contains(['$', '%', '`', '\n', '\r']), "{line}");
        // The pane's own way comes first and whole; outside a pane only Cursio's own program is run, and only where it and the socket of its server are there.
        assert!(line.contains(&pane), "{line}");
        // Nothing is said and nothing fails where none of them is: no `else` branch, no output of any kind (Gemini CLI alone is given an object).
        assert!(!line.contains(" else {") && !line.contains("Write-Output"), "{line}");
        assert!(crate::install::ours(line, "claude") && !crate::install::ours(line, "codex"), "{line}");
    };
    one_line(&crate::os_shell::hook_line("claude"));
    let bin = r"C:\Users\me\AppData\Local\Cursio\cursio.exe";
    let socket = r"C:\Users\me\AppData\Roaming\cursio\cursio.sock";
    one_line(&crate::os_shell::hook_line_outside("claude", bin, socket).expect("plain places are written in the line"));

    // What is written for Claude Code is one command for every event, `PermissionRequest` among them, and it is what `run_for` says: on Windows one of the two lines above.
    assert!(CLAUDE_EVENTS.contains(&"PermissionRequest"));
    let settings: Value = serde_json::from_str(&claude_settings()).unwrap();
    for event in CLAUDE_EVENTS {
        let written = settings["hooks"][event][0]["hooks"][0]["command"].as_str().unwrap_or_else(|| panic!("no command for {event}"));
        assert_eq!(written, run_for("claude"), "{event}");
        if cfg!(windows) {
            one_line(written);
        } else {
            // Where a shell is `sh` the line says nothing either, outside Cursio.
            assert!(written.contains("$CURSIO_BIN") && !written.contains("echo '{}'"), "{event}: {written}");
        }
    }
}
