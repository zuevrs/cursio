//! The line that a Git Bash is run with (`bash -c LINE`). A program of MSYS reads the command line that a Windows program starts it with by rules of its own, and they are not the ones that `Command::arg` writes by (those of the
//! C runtime): a run of backslashes is halved wherever it stands (two are one, three are two, and the rest as many), and not only in front of a `"`, so that `echo 'a\\b'` was run as `echo 'a\b'`, and a status line or a command of an
//! agent that has a regular expression or a share of the network (`\\server\share`) in it did something else than it said. Measured with Git for Windows 2.56: written in `"` with each `\` and each `"` of the line written with a
//! `\` in front of it, every one of 1,335 lines was run as it was written, and 285 were not as `Command::arg` wrote them. The same runtime cuts the script of `-c` at 8,186 bytes and does not say so: a longer line is read from
//! the environment (`long_line_script`).

use super::*;

#[test]
fn a_line_is_in_quotes_for_msys_with_each_backslash_and_each_quote_of_it_written_with_a_backslash() {
    for (line, quoted) in [
        ("echo hi", r#""echo hi""#),
        (r"echo 'a\\b'", r#""echo 'a\\\\b'""#),
        (r#"echo "a b""#, r#""echo \"a b\"""#),
        (r"echo 'C:\Users\x'", r#""echo 'C:\\Users\\x'""#),
        (r"\\server\share", r#""\\\\server\\share""#),
        ("", r#""""#),
        ("a\nb\tc", "\"a\nb\tc\""),
    ] {
        assert_eq!(msys_quoted(line), quoted, "{line:?}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_line_is_handed_to_a_git_bash_in_quotes_for_msys_and_to_every_other_shell_as_it_was() {
    use std::path::Path;
    const LINE: &str = r#"echo 'a\\b' "c d" \\server\share"#;
    let words = |shell: &str| {
        let mut command = std::process::Command::new(shell);
        command.args(command_args(Path::new(shell)));
        push_line(&mut command, Path::new(shell), LINE);
        command.get_args().map(|word| word.to_string_lossy().into_owned()).collect::<Vec<_>>()
    };
    assert_eq!(words(r"C:\Program Files\Git\usr\bin\bash.exe"), ["-c".to_string(), msys_quoted(LINE)]);
    assert_eq!(words(r"C:\Windows\System32\wsl.exe"), ["-c", LINE], "wsl.exe is a program of Windows, and reads its command line as the C runtime does");
    assert_eq!(words(r"C:\Windows\System32\bash.exe"), ["-c", LINE], "the bash of System32 is the launcher of WSL");
    assert_eq!(words(r"C:\Program Files\PowerShell\7\pwsh.exe").last().map(String::as_str), Some(LINE));
    assert_eq!(words(r"C:\Windows\System32\cmd.exe").last().map(String::as_str), Some(LINE));
}

/// Every line that `push_line` hands the real Git Bash is run as it was written: the line is a comment for each text of the corpus (every printable character in fourteen forms, among them the runs of backslashes and the quotes
/// that were measured to go wrong, and the corpus of odd text) and then an `echo` of `$BASH_EXECUTION_STRING`, the text of the line as bash was given it.
#[cfg(windows)]
#[test]
fn every_line_that_is_run_by_the_real_git_bash_is_run_as_it_was_written() {
    use crate::testkit::stage_windows;
    let Some(bash) = stage_windows::git_bash() else {
        println!("SKIPPED: there is no Git Bash on this computer");
        return;
    };
    let mut texts: Vec<String> = Vec::new();
    for code in 0x20u8..0x7f {
        let c = char::from(code).to_string();
        for form in ["{c}", "a{c}b", "\\{c}", "\\\\{c}", "{c}\\", "{c}\\\\", "a {c} b", "\"{c}\"", "\\\"{c}\\\"", "'{c}'", "x\\\\\\{c}", "{c}{c}", "{c} ", " {c}"] {
            texts.push(form.replace("{c}", &c));
        }
    }
    texts.extend(["\u{e9} \u{fc}", "\u{65e5}\u{672c}\u{8a9e} \u{30c6}\u{30b9}\u{30c8}", "\u{1f600} x", "\\\\server\\share\\x", "C:\\Users\\x y\\", "%PATH% %1 %*", "* ? [a-z]*", "$HOME ${x} $(date) `x`", "a\\\\\\\\b", "x\\\\\"y\\\\\"z", "\\", "\\\\", "\\\\\\"].map(String::from));
    texts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text).filter(|text| !text.chars().any(char::is_control)));
    texts.sort();
    texts.dedup();

    let mut wrong = Vec::new();
    for part in texts.chunks(150) {
        let script = part.iter().map(|text| format!("# {text}\n")).collect::<String>() + "echo \"$BASH_EXECUTION_STRING\"";
        let mut command = crate::os_exec::command(&bash);
        command.args(command_args(&bash)).stdin(std::process::Stdio::null());
        push_line(&mut command, &bash, &script);
        let said = command.output().expect("Git Bash starts");
        let got = String::from_utf8_lossy(&said.stdout).into_owned();
        let got_lines: Vec<&str> = got.lines().collect();
        for (at, text) in part.iter().enumerate() {
            if got_lines.get(at).copied() != Some(format!("# {text}").as_str()) {
                wrong.push(format!("{text:?} was run as {:?}", got_lines.get(at).unwrap_or(&"nothing")));
            }
        }
        if wrong.is_empty() && got != format!("{script}\n") {
            wrong.push(format!("the line was run as {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} lines were not run as written:\n{}", wrong.len(), texts.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert!(texts.len() > 1_000, "the corpus was run: {}", texts.len());
}

#[test]
fn a_line_of_more_than_the_most_that_the_runtime_takes_is_run_by_a_short_script_that_reads_it_from_the_environment() {
    const { assert!(MSYS_SCRIPT_MOST < 8_186, "the runtime cuts a script at 8,186 bytes") };
    assert_eq!(long_line_script(), "__cursio_line=\"$CURSIO_SHELL_LINE\"; unset CURSIO_SHELL_LINE; eval \"$__cursio_line\"");
    assert_eq!(LONG_LINE_VARIABLE, "CURSIO_SHELL_LINE");
}

#[cfg(windows)]
#[test]
fn on_windows_a_line_of_more_than_the_most_is_in_the_environment_of_a_git_bash_and_of_no_other_shell() {
    use std::path::Path;
    let long = format!("echo {}", "a".repeat(MSYS_SCRIPT_MOST));
    let handed = |shell: &str, line: &str| {
        let mut command = std::process::Command::new(shell);
        command.args(command_args(Path::new(shell)));
        push_line(&mut command, Path::new(shell), line);
        let words: Vec<String> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
        let variable = command.get_envs().find(|(name, _)| name.to_str() == Some(LONG_LINE_VARIABLE)).and_then(|(_, value)| value).map(|value| value.to_string_lossy().into_owned());
        (words, variable)
    };
    const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";
    let (words, variable) = handed(GIT_BASH, &long);
    assert_eq!(words, ["-c".to_string(), msys_quoted(&long_line_script())]);
    assert_eq!(variable.as_deref(), Some(long.as_str()));
    // The most that it takes is still given on the command line, as it was, and so is a line of every other shell, however long.
    let (words, variable) = handed(GIT_BASH, &long[..MSYS_SCRIPT_MOST]);
    assert_eq!(words, ["-c".to_string(), msys_quoted(&long[..MSYS_SCRIPT_MOST])]);
    assert_eq!(variable, None);
    for shell in [r"C:\Windows\System32\wsl.exe", r"C:\Windows\System32\bash.exe", r"C:\Program Files\PowerShell\7\pwsh.exe", r"C:\Windows\System32\cmd.exe"] {
        let (words, variable) = handed(shell, &long);
        assert_eq!(words.last().map(String::as_str), Some(long.as_str()), "{shell}");
        assert_eq!(variable, None, "{shell}");
    }
}

/// A line of 25,000 bytes with a here-document in the middle and an exit code at the end, run by the real Git Bash: every command of it is run (the runtime cut the script of `-c` at 8,186 bytes, silently, and the rest of the
/// line was never run), the here-document is as it was written, the code is the line's own, and the variable that carried the line is gone from the environment of the line.
#[cfg(windows)]
#[test]
fn a_line_of_more_than_the_most_that_the_runtime_takes_is_run_whole_by_the_real_git_bash() {
    use crate::testkit::stage_windows;
    let Some(bash) = stage_windows::git_bash() else {
        println!("SKIPPED: there is no Git Bash on this computer");
        return;
    };
    let (mut line, mut wanted) = (String::new(), String::new());
    for at in 0..250 {
        line.push_str(&format!("printf '%s\\n' 'line {at}: a\\\\b \"q\" $HOME it'\\''s'\n"));
        wanted.push_str(&format!("line {at}: a\\\\b \"q\" $HOME it's\n"));
    }
    line.push_str("cat <<'EOF'\nin a here-document: 'a\\\\b' \"c\" $HOME\nEOF\n");
    wanted.push_str("in a here-document: 'a\\\\b' \"c\" $HOME\n");
    for at in 250..500 {
        line.push_str(&format!("printf '%s\\n' 'line {at}: a\\\\b \"q\" $HOME it'\\''s'\n"));
        wanted.push_str(&format!("line {at}: a\\\\b \"q\" $HOME it's\n"));
    }
    line.push_str("[ \"${CURSIO_SHELL_LINE+set}\" = set ] || echo variable-gone\nexit 3\n");
    wanted.push_str("variable-gone\n");
    assert!(line.len() > 2 * MSYS_SCRIPT_MOST && line.len() < 30_000, "the line is long and not too long for an environment: {}", line.len());

    let mut command = crate::os_exec::command(&bash);
    command.args(command_args(&bash)).stdin(std::process::Stdio::null());
    push_line(&mut command, &bash, &line);
    let said = command.output().expect("Git Bash starts");
    let got = String::from_utf8_lossy(&said.stdout).into_owned();
    assert_eq!(got.lines().count(), wanted.lines().count(), "every command of the line was run: {} of {} bytes were printed", got.len(), wanted.len());
    assert_eq!(got, wanted);
    assert_eq!(said.status.code(), Some(3), "the code is the line's own");
}
