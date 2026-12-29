//! The line that an agent runs as its hook on Windows, run the way the agent runs it (`cmd /c LINE` and `powershell.exe -NoProfile -Command LINE`), with Cursio's program in a folder
//! whose name a shell reads as something else: a space and Cyrillic letters, an apostrophe (alone, and with an ampersand), a percent sign, a caret, a bang, a dollar and a backtick,
//! brackets. The program is a stand-in that says one word and the words it was given. Asked: in a pane (`CURSIO_BIN` names the program) the word comes out through both shells whatever
//! the folder is called; outside a pane the line that names the program itself says the word through both shells where it is written at all (an apostrophe is written twice, as
//! PowerShell reads one inside its quotes: b2466), and is not written where a shell would read the place as more than its name (`os_shell::hook_line_outside`), when the line is the
//! pane's own and does nothing and succeeds.

use crate::os_shell::{hook_line, hook_line_outside};
use crate::testkit::odd::{HOME, Odd, PROJECT, WORD, stand_in};
use std::os::windows::process::CommandExt as _;
use std::process::{Command, Stdio};

/// What an agent does with a line: `cmd` takes it as it is written (`/s` takes the quotes round all of it off), PowerShell's `-Command` takes it as one argument.
fn shell(name: &str, line: &str) -> Command {
    let mut command = Command::new(name);
    if name == "cmd.exe" {
        command.raw_arg(format!("/d /s /c \"{line}\""));
    } else {
        command.args(["-NoProfile", "-NonInteractive", "-Command"]).arg(line);
    }
    command.stdin(Stdio::null());
    command
}

/// The folders, each named for what a shell does with it, and whether the line that has the place in it is written for one.
fn folders() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        ("a space and Cyrillic letters", PROJECT, true),
        ("an apostrophe, an ampersand, a space and Cyrillic letters", HOME, false),
        // An apostrophe by itself is written in the line, twice, as PowerShell reads a quote inside its own (b2466): `C:\Users\O'Neil` has hooks that tell the server outside a pane.
        ("an apostrophe and Cyrillic letters", "Роман O'Neil", true),
        ("apostrophes at the ends of names and two in a row", "'tis ''Zoë'' work'", true),
        ("a percent sign", "Роман 100% Co", false),
        ("a caret, a bang, a dollar and a backtick", "Роман ^a !b $c `d", false),
        ("brackets and parentheses", "Роман [1] (2)", false),
    ]
}

#[test]
fn the_line_of_a_pane_runs_the_program_in_a_folder_of_any_odd_name_through_cmd_and_through_powershell() {
    let odd = Odd::new("hook-pane");
    for (what, folder, _) in folders() {
        let dir = odd.path().join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(program) = stand_in(&dir, "cursio.exe") else { return };
        for name in ["cmd.exe", "powershell.exe"] {
            let output = shell(name, &hook_line("claude")).env("CURSIO_BIN", &program).output().unwrap();
            let said = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let told = String::from_utf8_lossy(&output.stderr).trim().to_string();
            assert!(output.status.success(), "{name}, {what}: {told}");
            assert_eq!(said, format!("{WORD} hook claude"), "{name}, {what}: the program in {folder:?} is run with the words of the hook ({told})");
        }
    }
}

#[test]
fn the_line_that_names_the_program_outside_a_pane_says_the_word_where_it_is_written_and_is_the_panes_own_where_it_is_not() {
    let odd = Odd::new("hook-outside");
    for (what, folder, written) in folders() {
        let dir = odd.path().join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(program) = stand_in(&dir, "cursio.exe") else { return };
        // The file that is the socket of a server that listens.
        let socket = dir.join("server.json");
        std::fs::write(&socket, "{}").unwrap();
        let (bin, socket) = (program.to_string_lossy().into_owned(), socket.to_string_lossy().into_owned());
        let line = hook_line_outside("claude", &bin, &socket);
        assert_eq!(line.is_some(), written, "{what}: the line is written for {folder:?} only when no shell reads the place as more than its name: {line:?}");
        for name in ["cmd.exe", "powershell.exe"] {
            let line = line.clone().unwrap_or_else(|| hook_line("claude"));
            let output = shell(name, &line).env_remove("CURSIO_BIN").output().unwrap();
            let said = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let told = String::from_utf8_lossy(&output.stderr).trim().to_string();
            assert!(output.status.success(), "{name}, {what}: an agent is never held up by its hook: {told}");
            let expected = if written { format!("{WORD} hook claude") } else { String::new() };
            assert_eq!(said, expected, "{name}, {what}: {told}");
        }
    }
}
