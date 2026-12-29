//! `cursio run` for a pane whose shell is PowerShell (Windows): the line that is typed, what the marks find in what such a pane shows, how the words of a
//! command are quoted and which of them are refused, that the cap on helpers reads the command through the line, and, on Windows, the line run by the
//! real Windows PowerShell (and by PowerShell 7 where this computer has it). Such a pane was refused with a reason before, and the line of `cmd` typed into
//! it would have run nothing and been waited for to the end of `--timeout`.
//!
//! As in `run_verb_cmd_tests.rs`, the first group has no PowerShell in it and runs on every system. The last group starts PowerShell as a plain program
//! with the output on a pipe, and shows what a pane would show of it (the prompt and the echo of the typed line first, no space at the end of a row).
//! No session server, no pane and no agent.

use super::cmd_tests::EndedPane;
use super::*;
use crate::testkit::small::{strings as said};

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

/// What `cursio run -- WORDS` types into a pane of PowerShell.
fn typed_words(words: &[&str]) -> String {
    let command = powershell_command_line(&said(words)).expect("words that have a spelling");
    typed_for_powershell(&command, &marks()).expect("a line that can be typed")
}

// ---- what is typed and what the marks find ---------------------------------------------------------------------------------------------------

#[test]
fn a_pane_of_powershell_is_typed_one_line_that_marks_what_the_command_wrote_and_ends_the_pane() {
    let marks = marks();
    let typed = typed_words(&["cmd", "/c", "echo", "hello"]);
    assert_eq!(
        typed,
        "Write-Output ('<<cursio-ru' + 'n:c0ffee1>>'); cmd /c echo hello; $code = if ($?) { 0 } elseif ($LASTEXITCODE) { $LASTEXITCODE } else { 1 }; \
         Write-Output ''; Write-Output ('<<cursio-en' + 'd:c0ffee1>>'); exit $code\r"
    );
    assert!(!typed.contains(marks.begin.as_str()) && !typed.contains(marks.end.as_str()), "the echo of the line holds neither mark whole: {typed}");
    assert!(typed.matches('\r').count() == 1 && typed.matches('\n').count() == 0, "one line that ends with Return: {typed:?}");

    // What such a pane shows: the greeting, the prompt with the echo of the line, the first mark, what the command wrote, the row that the line adds
    // after it, and the second mark.
    let screen = format!(
        "Windows PowerShell\nCopyright (C) Microsoft Corporation. All rights reserved.\n\nPS C:\\work> {}\n{}\nhello\n\n{}\n",
        typed.trim_end(),
        marks.begin,
        marks.end
    );
    assert_eq!(extract(&screen, &marks), Found { output: "hello\n".into(), truncated: false, code: None });

    // A command that wrote no newline at its end: the row that the line adds ends it, and is not part of what was written.
    let screen = format!("PS C:\\work> {}\n{}\nabc\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks).output, "abc");
    // A command that wrote nothing.
    let screen = format!("PS C:\\work> {}\n{}\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks), Found { output: String::new(), truncated: false, code: None });
    // One that is still at it: what it has written so far.
    let screen = format!("PS C:\\work> {}\n{}\nfirst\nsecond\n", typed.trim_end(), marks.begin);
    assert_eq!(extract(&screen, &marks), Found { output: "first\nsecond\n".into(), truncated: false, code: None });
}

#[test]
fn a_command_with_a_space_a_semicolon_a_dollar_and_a_quote_is_one_word_and_the_line_does_not_end_at_its_semicolon() {
    let marks = marks();
    let hostile = "say 'hi' & $bye; (x)";
    let typed = typed_words(&["echo", hostile]);
    // Each `'` is written twice and the rest is between quotes, so PowerShell keeps the `;` and the `$` as text and the program reads the word as it was given.
    assert_eq!(
        typed,
        "Write-Output ('<<cursio-ru' + 'n:c0ffee1>>'); echo 'say ''hi'' & $bye; (x)'; $code = if ($?) { 0 } elseif ($LASTEXITCODE) { $LASTEXITCODE } else { 1 }; \
         Write-Output ''; Write-Output ('<<cursio-en' + 'd:c0ffee1>>'); exit $code\r"
    );
    let screen = format!("PS C:\\work> {}\n{}\nsay 'hi' & $bye; (x)\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks).output, "say 'hi' & $bye; (x)\n");
    // A line of a person's own is typed as it is: it is PowerShell that reads it.
    let line = "cd src; make | Select-String error";
    assert_eq!(
        typed_for_powershell(line, &marks).unwrap(),
        format!(
            "Write-Output ('<<cursio-ru' + 'n:c0ffee1>>'); {line}; {POWERSHELL_CODE}; Write-Output ''; Write-Output ('<<cursio-en' + 'd:c0ffee1>>'); exit $code\r"
        )
    );
}

// The row of `C:\dir\` is changed on purpose: a word that ends in a `\` is in quotes (`'C:\dir\'`) with a space in it or without. `PowerShell.quote` leaves a word bare only where no `\` stands at its end, since
// the reading that decides whether a line is one command (`agents::one_simple_command`) takes a bare `\` at the end for one that goes on in what follows, and a flag after it would be lost to the cap on helpers.
// The row said `C:\dir\` stays bare, which was so before that rule (`os_shell/quote_tests.rs` has the rule's own test); both PowerShells hand the word over as it is either way, and a word with a space and a
// `\` at its end is still refused, in `a_word_that_the_two_powershells_hand_over_in_two_ways_is_refused_and_so_is_one_with_a_control_character`.
#[test]
fn the_words_of_a_command_are_quoted_for_powershell_with_each_quote_written_twice() {
    for (word, quoted) in [
        ("cmd", "cmd"),
        ("/c", "/c"),
        (r"C:\tools\x.exe", r"C:\tools\x.exe"),
        ("10mb", "10mb"),
        ("a b", "'a b'"),
        ("a&b", "'a&b'"),
        ("100%", "'100%'"),
        ("$HOME", "'$HOME'"),
        ("a`b", "'a`b'"),
        ("@", "'@'"),
        ("it's", "'it''s'"),
        ("it\u{2019}s", "'it\u{2019}\u{2019}s'"),
        // A word that begins with `-` is always quoted: Windows PowerShell reads `-Dfoo.bar` as two words, and `--flag=1` has a `=`.
        ("-Dfoo.bar", "'-Dfoo.bar'"),
        ("--flag=1", "'--flag=1'"),
        (r"C:\Program Files\x", r"'C:\Program Files\x'"),
        // A `\` at the end of a word that has no space in it is in quotes too (the rule is above the test); the word is the same to both PowerShells.
        (r"C:\dir\", r"'C:\dir\'"),
    ] {
        assert_eq!(powershell_quoted(word), Ok(quoted.to_string()), "{word:?}");
    }
    // One word is the command line itself, as `agent start` takes it; several are a program and what it is given, and a program that is quoted is called.
    assert_eq!(powershell_command_line(&said(&["cd src; make"])), Ok("cd src; make".to_string()));
    assert_eq!(powershell_command_line(&said(&["cmd", "/c", "echo", "a b"])), Ok("cmd /c echo 'a b'".to_string()));
    assert_eq!(
        powershell_command_line(&said(&[r"C:\Program Files\Git\bin\git.exe", "status", "-s"])),
        Ok(r"& 'C:\Program Files\Git\bin\git.exe' status '-s'".to_string())
    );
    // A person's line may have a `"` in it: it is theirs. Only the words that this makes are looked at.
    assert_eq!(powershell_command_line(&said(&["echo \"hi\""])), Ok("echo \"hi\"".to_string()));
}

#[test]
fn a_word_that_the_two_powershells_hand_over_in_two_ways_is_refused_and_so_is_one_with_a_control_character() {
    for bad in ["", "say \"hi\"", r"a b\", "a b\t\\", "a\nb", "a\tb", "\u{1b}[31m", "\u{7f}"] {
        let Err(message) = powershell_command_line(&said(&["echo", bad])) else { panic!("{bad:?} was spelt") };
        assert!(message.contains("PowerShell"), "{bad:?}: {message}");
    }
    // A `\` at the end of a word is not the trouble where there is no space in the word, and a `"` is the trouble anywhere in it.
    assert!(powershell_command_line(&said(&["echo", r"C:\dir\"])).is_ok());
    assert!(powershell_command_line(&said(&["echo", "a\"b"])).is_err());
}

#[test]
fn a_run_in_a_pane_of_powershell_ends_with_the_code_of_the_pane_and_what_stands_between_the_marks() {
    let marks = marks();
    let typed = typed_words(&["cmd", "/c", "echo failing & exit 7"]);
    // The second mark has no code after it: the code is the pane's own, and the pane is closed when the run is over.
    let screen = format!("PS C:\\work> {}\n{}\nfailing\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    let mut pane = EndedPane { screen, code: 7, closed: false };
    let ran = finish(&mut pane, 0, &marks, Some(Duration::from_secs(5))).expect("the run ends");
    assert_eq!(ran, Ran { exit: 7, output: "failing\n".into(), truncated: false, timed_out: false });
    assert!(pane.closed);
}

#[test]
fn a_line_that_the_console_would_read_as_keys_is_refused_and_so_is_no_command() {
    for bad in ["echo a\necho b", "echo a\r", "echo\ta", "echo \u{1b}[31m", "echo \u{7f}", "", "   "] {
        assert!(typed_for_powershell(bad, &marks()).is_err(), "{bad:?} was typed");
    }
}

#[test]
fn the_cap_on_helpers_reads_the_command_through_the_line_of_powershell() {
    let typed = |line: &str| typed_for_powershell(line, &marks()).expect("a line that can be typed");
    // The power of a start is read from the words of the line as it is read from the line of `sh`: a helper that asks for full access asks for it
    // through `cursio run` on Windows as it does through `spawn --run`.
    for line in ["claude --dangerously-skip-permissions", "codex --full-auto", "cd src; claude --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
        assert_ne!(power::asked_by_all([line]), power::asked_by_all(["ls"]), "{line} asks for something");
    }
    for line in ["dir", "cargo test", "claude", "echo --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
    }
    // The words of a command are spelt for PowerShell before they are typed, and the cap reads them in their quotes as it reads a `sh` line's.
    let words = said(&["claude", "--dangerously-skip-permissions"]);
    let command = powershell_command_line(&words).expect("words that have a spelling");
    assert_eq!(command, "claude '--dangerously-skip-permissions'");
    assert_eq!(power::asked_by_all([typed(&command).as_str()]), power::asked_by_all([crate::agents::command_line(&words).as_str()]));
}

// ---- the line run by the real PowerShell -----------------------------------------------------------------------------------------------------

/// The PowerShells of this computer: Windows PowerShell, which every Windows has, and PowerShell 7 where `pwsh` is on the PATH. The two hand words to
/// a program in different ways, so a line is tried with each.
#[cfg(windows)]
fn powershells() -> Vec<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut found = vec![root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")];
    if let Some(path) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&path).map(|folder| folder.join("pwsh.exe")).filter(|file| file.is_file()).take(1));
    }
    found.retain(|file| file.is_file());
    assert!(!found.is_empty(), "no PowerShell on this computer");
    found
}

/// What a pane of PowerShell would show for the line `typed`, and the code that its shell ends with: the real PowerShell reads the line as it reads one
/// that was given to `-Command`, with its output and its errors on one pipe, in the order they were written, as a pane shows them. The prompt and the
/// echo of the line stand first, and no row has a space at its end.
#[cfg(windows)]
fn powershell_pane(shell: &Path, typed: &str) -> (String, i32) {
    use std::io::Read as _;
    let line = typed.trim_end_matches('\r');
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    let mut command = std::process::Command::new(shell);
    command
        .args(["-NoProfile", "-NoLogo", "-Command", line])
        .stdin(std::process::Stdio::null())
        .stdout(writer.try_clone().expect("the pipe is shared"))
        .stderr(writer);
    let mut child = command.spawn().expect("PowerShell starts");
    // The command holds the writing ends of the pipe until it is dropped: the reading ends when PowerShell has gone and they are all closed.
    drop(command);
    let mut wrote = Vec::new();
    reader.read_to_end(&mut wrote).expect("what PowerShell wrote");
    let code = child.wait().expect("PowerShell ends").code().unwrap_or(-1);
    let rows: String = String::from_utf8_lossy(&wrote).replace("\r\n", "\n").lines().map(|row| format!("{}\n", row.trim_end())).collect();
    (format!("PS C:\\work> {line}\n{rows}"), code)
}

#[cfg(windows)]
#[test]
fn powershell_runs_the_line_and_the_marks_find_what_the_command_wrote() {
    let marks = marks();
    for shell in powershells() {
        let (screen, code) = powershell_pane(&shell, &typed_words(&["cmd", "/c", "echo", "hello"]));
        assert_eq!(code, 0, "{shell:?}: {screen}");
        assert_eq!(extract(&screen, &marks), Found { output: "hello\n".into(), truncated: false, code: None }, "{shell:?}: {screen}");
    }
}

#[cfg(windows)]
#[test]
fn the_shell_ends_with_the_code_of_the_command_and_what_the_command_said_of_a_fault_is_what_it_wrote() {
    let marks = marks();
    for shell in powershells() {
        let (screen, code) = powershell_pane(&shell, &typed_words(&["cmd", "/c", "echo failing & exit 7"]));
        assert_eq!(code, 7, "{shell:?}: {screen}");
        assert_eq!(extract(&screen, &marks).output, "failing\n", "{shell:?}: {screen}");
        // A program that is not there, and a cmdlet that fails: PowerShell has no code for either (`$LASTEXITCODE` is empty), and the code is not 0.
        for failing in ["no-such-program-for-a-run-1d7f", "Get-Item C:\\no\\such\\folder-for-a-run-1d7f"] {
            let (screen, code) = powershell_pane(&shell, &typed_for_powershell(failing, &marks).expect("a line that can be typed"));
            assert_ne!(code, 0, "{shell:?}: {screen}");
            assert!(screen.lines().skip(1).any(|row| row.contains("for-a-run-1d7f")), "{shell:?}: {screen}");
        }
        // A program that failed and then one that went well: the code is that of the last, as the line of `sh` ends with the code of its last command.
        let (screen, code) = powershell_pane(&shell, &typed_for_powershell("cmd /c exit 3; cmd /c exit 0", &marks).expect("a line that can be typed"));
        assert_eq!(code, 0, "{shell:?}: {screen}");
    }
}

#[cfg(windows)]
#[test]
fn a_word_with_a_space_a_quote_and_a_dollar_reaches_powershell_whole_and_runs_nothing_else() {
    for shell in powershells() {
        let (screen, code) = powershell_pane(&shell, &typed_words(&["echo", "say 'hi' & $bye; (x)"]));
        assert_eq!(code, 0, "{shell:?}: {screen}");
        // `echo` of PowerShell prints its word as it is: all of it, and no `bye` that was run as a command of its own.
        assert_eq!(extract(&screen, &marks()).output, "say 'hi' & $bye; (x)\n", "{shell:?}: {screen}");
    }
}
