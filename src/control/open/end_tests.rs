//! `cursio -e --wait` and `cursio -e --close` for a tab whose shell is `cmd` or PowerShell (Windows): the line that is typed (`exec sh -c` is a line of
//! neither, so the tab stayed at its prompt and `--wait` waited for ever), the words of the command spelt as `cursio run` spells them, and, on Windows, what
//! the line does in the real shell: the pane ends with the code of the program, and `--close` says how a program failed and waits for Return before it ends.
//!
//! The first group has no `cmd` and no PowerShell in it and runs on every system. The last starts them as plain programs with the output on a pipe and
//! nothing on the input, so a Return that is never pressed reads as the end of it. No session server, no pane and no agent.

use super::*;

fn said(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

const POWERSHELL_CODE_LINE: &str = "$code = if ($?) { 0 } elseif ($LASTEXITCODE) { $LASTEXITCODE } else { 1 }";

#[test]
fn each_shell_is_typed_the_line_it_reads_for_wait_and_for_close() {
    let words = said(&["cmd", "/c", "echo", "a b"]);
    // The shells that read a line as `sh` does are typed what they always were: word for word what the Mac is typed.
    let line = command_line(&words);
    for shell in ["/bin/zsh", "sh", r"C:\Program Files\Git\usr\bin\bash.exe", ""] {
        assert_eq!(typed_to_end(Path::new(shell), &words, Ending::Wait), Ok(typed_for(&line, true)), "{shell}");
        assert_eq!(typed_to_end(Path::new(shell), &words, Ending::Close), Ok(typed_to_close(&line)), "{shell}");
    }
    // `cmd`: the program, and `exit`, which keeps the code the program left. With `--close` a program that failed says how and waits for Return first.
    for shell in [r"C:\Windows\System32\cmd.exe", "cmd", "CMD.EXE"] {
        assert_eq!(typed_to_end(Path::new(shell), &words, Ending::Wait), Ok("cmd /c echo \"a b\" & exit\r".to_string()), "{shell}");
        assert_eq!(
            typed_to_end(Path::new(shell), &words, Ending::Close),
            Ok("cmd /c echo \"a b\" & if errorlevel 1 (call set c=%^errorlevel%& echo.& call echo [ended with code %^c%: press Return to close this tab]& set /p \"x=\"& call exit %^c%) else exit\r"
                .to_string()),
            "{shell}"
        );
    }
    // PowerShell: the program, how it went, and `exit` with that code.
    for shell in [r"C:\Program Files\PowerShell\7\pwsh.exe", "pwsh", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"] {
        assert_eq!(typed_to_end(Path::new(shell), &words, Ending::Wait), Ok(format!("cmd /c echo 'a b'; {POWERSHELL_CODE_LINE}; exit $code\r")), "{shell}");
        assert_eq!(
            typed_to_end(Path::new(shell), &words, Ending::Close),
            Ok(format!(
                "cmd /c echo 'a b'; {POWERSHELL_CODE_LINE}; if ($code -ne 0) {{ Write-Output ''; Write-Output ('[ended with code ' + $code + ': press Return to close this tab]'); \
                 [void](Read-Host) }}; exit $code\r"
            )),
            "{shell}"
        );
    }
    // A command that is one word is a line of the shell, as `cursio -e "npm run dev"` is for `sh`.
    let one = said(&["cd src && make"]);
    assert_eq!(typed_to_end(Path::new("cmd"), &one, Ending::Wait), Ok("cd src && make & exit\r".to_string()));
    assert_eq!(typed_to_end(Path::new("pwsh"), &said(&["cd src; make"]), Ending::Wait), Ok(format!("cd src; make; {POWERSHELL_CODE_LINE}; exit $code\r")));
}

#[test]
fn a_command_that_the_console_would_read_as_keys_or_that_has_no_spelling_is_refused_and_nothing_is_typed() {
    for ending in [Ending::Wait, Ending::Close] {
        for bad in ["echo a\necho b", "echo a\r", "echo\ta", "echo \u{1b}[31m", "echo \u{7f}"] {
            for shell in ["cmd", "pwsh"] {
                let Err(message) = typed_to_end(Path::new(shell), &said(&[bad]), ending) else { panic!("{shell}: {bad:?} was typed") };
                assert!(message.contains("control character"), "{shell}: {bad:?}: {message}");
            }
        }
        // A word that the two PowerShells hand over in two ways has no spelling for either.
        for bad in ["", "say \"hi\"", r"a b\"] {
            assert!(typed_to_end(Path::new("pwsh"), &said(&["echo", bad]), ending).is_err(), "{bad:?} was typed");
        }
    }
}

#[test]
fn the_cap_on_helpers_reads_the_command_through_the_lines_of_cmd_and_of_powershell() {
    // What a start asks for is read from the typed text, as it is from the script of `sh`: a helper that asks for full access asks for it in these too.
    for words in [&["claude", "--dangerously-skip-permissions"][..], &["codex", "--full-auto"], &["claude"], &["dir"]] {
        let words = said(words);
        for shell in ["cmd", "pwsh"] {
            for ending in [Ending::Wait, Ending::Close] {
                let typed = typed_to_end(Path::new(shell), &words, ending).expect("a line that can be typed");
                assert_eq!(power::asked_by_all([typed.as_str()]), power::asked_by_all([command_line(&words).as_str()]), "{shell}: {typed}");
            }
        }
    }
    assert_ne!(power::asked_by_all(["claude --dangerously-skip-permissions"]), power::asked_by_all(["ls"]));
}

// ---- the lines run by the real shells --------------------------------------------------------------------------------------------------------

/// What a pane of `shell` would show for the line `typed`, and the code that its shell ends with: the real shell reads the line as it reads one that was
/// typed at its prompt (`cmd`: `/s` takes off the one pair of quotes round it and what is inside is read as a line; PowerShell: it is given to
/// `-Command`), with its output and its errors on one pipe, in the order they were written, as a pane shows them, and nothing on its input.
#[cfg(windows)]
fn pane_of(shell: &Path, typed: &str) -> (String, i32) {
    use std::io::Read as _;
    use std::os::windows::process::CommandExt as _;
    let line = typed.trim_end_matches('\r');
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    let mut command = std::process::Command::new(shell);
    if crate::os_shell::dialect_of(shell) == crate::os_shell::Dialect::Cmd {
        command.args(["/d", "/s", "/c"]).raw_arg(format!("\"{line}\""));
    } else {
        command.args(["-NoProfile", "-NoLogo", "-Command", line]);
    }
    command.stdin(std::process::Stdio::null()).stdout(writer.try_clone().expect("the pipe is shared")).stderr(writer);
    let mut child = command.spawn().expect("the shell starts");
    // The command holds the writing ends of the pipe until it is dropped: the reading ends when the shell has gone and they are all closed.
    drop(command);
    let mut wrote = Vec::new();
    reader.read_to_end(&mut wrote).expect("what the shell wrote");
    let code = child.wait().expect("the shell ends").code().unwrap_or(-1);
    let rows: String = String::from_utf8_lossy(&wrote).replace("\r\n", "\n").lines().map(|row| format!("{}\n", row.trim_end())).collect();
    (rows, code)
}

/// The shells of this computer that read a line of their own: `cmd`, Windows PowerShell, and PowerShell 7 where `pwsh` is on the PATH.
#[cfg(windows)]
fn shells() -> Vec<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut found = vec![crate::os_shell::cmd_program(), root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")];
    if let Some(path) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&path).map(|folder| folder.join("pwsh.exe")).filter(|file| file.is_file()).take(1));
    }
    found.retain(|file| file.is_file());
    assert!(found.len() >= 2, "cmd and Windows PowerShell are on every Windows: {found:?}");
    found
}

/// What `cursio -e --wait` or `--close` types into a tab of `shell` for the words `words`, run by that shell.
#[cfg(windows)]
fn run_in(shell: &Path, words: &[&str], ending: Ending) -> (String, i32) {
    let typed = typed_to_end(shell, &said(words), ending).expect("a line that can be typed");
    pane_of(shell, &typed)
}

#[cfg(windows)]
#[test]
fn with_wait_the_shell_ends_with_the_code_of_the_program() {
    for shell in shells() {
        let (rows, code) = run_in(&shell, &["cmd", "/c", "echo done & exit 7"], Ending::Wait);
        assert_eq!((rows.as_str(), code), ("done\n", 7), "{shell:?}");
        let (rows, code) = run_in(&shell, &["cmd", "/c", "echo done"], Ending::Wait);
        assert_eq!((rows.as_str(), code), ("done\n", 0), "{shell:?}");
        // A program that is not there: the words of the shell are what is shown, and the code is not 0 (cmd 9009, PowerShell 1).
        let (rows, code) = run_in(&shell, &["no-such-program-for-a-tab-1d7f"], Ending::Wait);
        assert_ne!(code, 0, "{shell:?}: {rows}");
        assert!(rows.contains("no-such-program-for-a-tab-1d7f"), "{shell:?}: {rows}");
    }
}

#[cfg(windows)]
#[test]
fn with_close_a_program_that_went_well_ends_the_shell_at_once_and_one_that_failed_says_how_first() {
    for shell in shells() {
        // Went well: nothing but what the program wrote, and the code 0, which closes the tab (`pane_exited`).
        let (rows, code) = run_in(&shell, &["cmd", "/c", "echo done"], Ending::Close);
        assert_eq!((rows.as_str(), code), ("done\n", 0), "{shell:?}");
        // Failed: what it wrote, an empty row, the code, and the shell waits for Return (the input here is at its end, so it goes on) and ends with the code.
        let (rows, code) = run_in(&shell, &["cmd", "/c", "echo done & exit 7"], Ending::Close);
        assert_eq!(code, 7, "{shell:?}: {rows}");
        assert_eq!(rows, "done\n\n[ended with code 7: press Return to close this tab]\n", "{shell:?}");
    }
}
