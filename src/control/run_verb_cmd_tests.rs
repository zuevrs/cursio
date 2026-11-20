//! `cursio run` for a pane whose shell is `cmd` (Windows): the line that is typed, what the marks find in what such a pane shows, how the words of a
//! command are quoted, that the cap on helpers reads the command through the line, which shell is typed which line, and, on Windows, the line run
//! by the real `cmd`. A pane of `cmd` has no `exec`, no `sh` and no `printf`, so the line that the Mac types never ran there and the run waited for
//! the whole of its `--timeout`.
//!
//! The first group has no `cmd` in it and runs on every system. The last group starts `cmd.exe` as a plain program with the output on a pipe, and
//! shows what a pane would show of it (the prompt and the echo of the typed line first, no space at the end of a row), as the stand-in of
//! `run_verb_tests.rs` does for `sh`. No session server, no pane and no agent.

use super::*;

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

fn said(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// What `cursio run -- WORDS` types into a pane of `cmd`.
fn typed_words(words: &[&str]) -> String {
    typed_for_cmd(&cmd_command_line(&said(words)), &marks()).expect("a line that can be typed")
}

// ---- what is typed and what the marks find ---------------------------------------------------------------------------------------------------

#[test]
fn a_pane_of_cmd_is_typed_one_line_that_marks_what_the_command_wrote_and_ends_the_pane() {
    let marks = marks();
    let typed = typed_words(&["cmd", "/c", "echo", "hello"]);
    assert_eq!(typed, "echo ^<^<cursio-run:c0ffee1^>^>& cmd /c echo hello & echo(& echo ^<^<cursio-end:c0ffee1^>^>& exit\r");
    assert!(!typed.contains(marks.begin.as_str()) && !typed.contains(marks.end.as_str()), "the echo of the line holds neither mark whole: {typed}");
    assert!(typed.matches('\r').count() == 1 && typed.matches('\n').count() == 0, "one line that ends with Return: {typed:?}");

    // What such a pane shows: the greeting, the prompt with the echo of the line, the first mark, what the command wrote, the row that the line adds
    // after it, and the second mark.
    let screen = format!(
        "Microsoft Windows [Version 10.0.26100.1]\n(c) Microsoft Corporation. All rights reserved.\n\nC:\\work>{}\n{}\nhello\n\n{}\n",
        typed.trim_end(),
        marks.begin,
        marks.end
    );
    assert_eq!(extract(&screen, &marks), Found { output: "hello\n".into(), truncated: false, code: None });

    // A command that wrote no newline at its end: the row that the line adds ends it, and is not part of what was written.
    let screen = format!("C:\\work>{}\n{}\nabc\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks).output, "abc");
    // A command that wrote nothing.
    let screen = format!("C:\\work>{}\n{}\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks), Found { output: String::new(), truncated: false, code: None });
    // One that is still at it: what it has written so far.
    let screen = format!("C:\\work>{}\n{}\nfirst\nsecond\n", typed.trim_end(), marks.begin);
    assert_eq!(extract(&screen, &marks), Found { output: "first\nsecond\n".into(), truncated: false, code: None });
}

#[test]
fn a_command_with_a_space_a_and_and_a_quote_in_it_is_one_word_and_the_line_does_not_end_at_its_and() {
    let marks = marks();
    let hostile = "say \"hi\" & bye";
    let typed = typed_words(&["echo", hostile]);
    // Each `"` is written twice, so `cmd` keeps the `&` between quotes and the program reads the word as it was given.
    assert_eq!(
        typed,
        "echo ^<^<cursio-run:c0ffee1^>^>& echo \"say \"\"hi\"\" & bye\" & echo(& echo ^<^<cursio-end:c0ffee1^>^>& exit\r"
    );
    let screen = format!("C:\\work>{}\n{}\n\"say \"\"hi\"\" & bye\"\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks).output, "\"say \"\"hi\"\" & bye\"\n");
    // A line of a person's own is typed as it is: it is `cmd` that reads it.
    let line = "cd src && make | find \"error\"";
    assert_eq!(typed_for_cmd(line, &marks).unwrap(), format!("echo ^<^<cursio-run:c0ffee1^>^>& {line} & echo(& echo ^<^<cursio-end:c0ffee1^>^>& exit\r"));
}

#[test]
fn the_words_of_a_command_are_quoted_for_cmd_with_each_quote_written_twice() {
    for (word, quoted) in [
        ("cmd", "cmd"),
        ("/c", "/c"),
        (r"C:\tools\x.exe", r"C:\tools\x.exe"),
        ("", "\"\""),
        ("a b", "\"a b\""),
        ("a&b", "\"a&b\""),
        ("--flag=1", "\"--flag=1\""),
        ("100%", "\"100%\""),
        (r#"say "hi" & bye"#, r#""say ""hi"" & bye""#),
        // A run of backslashes before a quote, or before the closing one, is written twice: it is read as backslashes, and the quote is not escaped.
        (r"C:\Program Files\x\", r#""C:\Program Files\x\\""#),
        (r#"a\"b"#, r#""a\\""b""#),
    ] {
        assert_eq!(cmd_quoted(word), quoted, "{word:?}");
    }
    // One word is the command line itself, as `agent start` takes it; several are a program and what it is given.
    assert_eq!(cmd_command_line(&said(&["cd src && make"])), "cd src && make");
    assert_eq!(cmd_command_line(&said(&["cmd", "/c", "echo", "a b", ""])), "cmd /c echo \"a b\" \"\"");
}

/// A pane of `cmd` (or of any shell) that has ended: what it shows and the code its shell ended with.
pub(super) struct EndedPane {
    pub(super) screen: String,
    pub(super) code: i32,
    pub(super) closed: bool,
}

impl Panes for EndedPane {
    fn launch(&mut self, _: Launch) -> Result<u32, String> {
        Ok(0)
    }

    fn wait_for_end(&mut self, _: u32, _: Option<Duration>) -> Result<Option<i32>, String> {
        Ok(Some(self.code))
    }

    fn text(&mut self, _: u32, rows: usize) -> Result<String, String> {
        let all: Vec<&str> = self.screen.lines().collect();
        Ok(all[all.len().saturating_sub(rows)..].iter().map(|row| format!("{row}\n")).collect())
    }

    fn close(&mut self, _: u32) {
        self.closed = true;
    }
}

#[test]
fn a_run_in_a_pane_of_cmd_ends_with_the_code_of_the_pane_and_what_stands_between_the_marks() {
    let marks = marks();
    let typed = typed_words(&["cmd", "/c", "echo failing & exit 7"]);
    // The second mark has no code after it: the code is the pane's own, and the pane is closed when the run is over.
    let screen = format!("C:\\work>{}\n{}\nfailing\n\n{}\n", typed.trim_end(), marks.begin, marks.end);
    let mut pane = EndedPane { screen, code: 7, closed: false };
    let ran = finish(&mut pane, 0, &marks, Some(Duration::from_secs(5))).expect("the run ends");
    assert_eq!(ran, Ran { exit: 7, output: "failing\n".into(), truncated: false, timed_out: false });
    assert!(pane.closed);
}

#[test]
fn a_line_that_the_console_would_read_as_keys_is_refused_and_so_is_no_command() {
    for bad in ["echo a\necho b", "echo a\r", "echo\ta", "echo \u{1b}[31m", "echo \u{7f}", "", "   "] {
        assert!(typed_for_cmd(bad, &marks()).is_err(), "{bad:?} was typed");
    }
}

#[test]
fn the_cap_on_helpers_reads_the_command_through_the_line_of_cmd() {
    let typed = |line: &str| typed_for_cmd(line, &marks()).expect("a line that can be typed");
    // The power of a start is read from the words of the line as it is read from the line of `sh`: a helper that asks for full access asks for it
    // through `cursio run` on Windows as it does through `spawn --run`.
    for line in ["claude --dangerously-skip-permissions", "codex --full-auto", "cd src && claude --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
        assert_ne!(power::asked_by_all([line]), power::asked_by_all(["ls"]), "{line} asks for something");
        // The level is read through the text, and it reads the same through a text that only echoes the line: the line has to stand in it as a command of its own, as it is run.
        assert!(typed(line).contains(&format!("& {line} & ")), "{line} is not run by what is typed: {}", typed(line));
    }
    for line in ["dir /b", "cargo test", "claude", "echo --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
    }
}

#[test]
fn each_shell_is_typed_the_line_it_reads() {
    let (words, marks) = (said(&["cmd", "/c", "echo", "a b"]), marks());
    for shell in [r"C:\Windows\System32\cmd.exe", "cmd", "CMD.EXE"] {
        let (command, typed) = line_for_shell(Path::new(shell), &words, &marks).expect("cmd is typed a line");
        assert_eq!(command, "cmd /c echo \"a b\"", "{shell}");
        assert!(typed.starts_with("echo ^<^<cursio-run:c0ffee1^>^>& cmd /c echo \"a b\" & echo("), "{shell}: {typed}");
    }
    // The shells that read a line as `sh` does are typed the script of `sh`, as they were before: word for word what the Mac is typed.
    let command = crate::agents::command_line(&words);
    for shell in ["/bin/zsh", "sh", r"C:\Program Files\Git\usr\bin\bash.exe", ""] {
        assert_eq!(line_for_shell(Path::new(shell), &words, &marks), Ok((command.clone(), typed_for(&command, &marks))), "{shell}");
    }
    // PowerShell is typed its own line (`run_verb_powershell_tests.rs`), and not the one of `cmd`, which would run nothing there and be waited for to the
    // end of `--timeout`.
    for shell in [r"C:\Program Files\PowerShell\7\pwsh.exe", "pwsh", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"] {
        let (command, typed) = line_for_shell(Path::new(shell), &words, &marks).expect("PowerShell is typed a line");
        assert_eq!(command, "cmd /c echo 'a b'", "{shell}");
        assert!(typed.starts_with("Write-Output ('<<cursio-ru' + 'n:c0ffee1>>'); cmd /c echo 'a b'; $code = "), "{shell}: {typed}");
    }
}

// ---- the line run by the real cmd ------------------------------------------------------------------------------------------------------------

/// What a pane of `cmd` would show for the line `typed`, and the code that its shell ends with: the real `cmd` reads the line as it reads one that
/// was typed at its prompt (`/s` takes off the one pair of quotes round it and what is inside is read as a line), with its output and its errors
/// on one pipe, in the order they were written, as a pane shows them. The prompt and the echo of the line stand first, and no row has a space at
/// its end.
#[cfg(windows)]
fn cmd_pane(typed: &str) -> (String, i32) {
    use std::io::Read as _;
    use std::os::windows::process::CommandExt as _;
    let line = typed.trim_end_matches('\r');
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    let mut command = std::process::Command::new(crate::os_shell::cmd_program());
    command
        .args(["/d", "/s", "/c"])
        .raw_arg(format!("\"{line}\""))
        .stdin(std::process::Stdio::null())
        .stdout(writer.try_clone().expect("the pipe is shared"))
        .stderr(writer);
    let mut child = command.spawn().expect("cmd starts");
    // The command holds the writing ends of the pipe until it is dropped: the reading ends when `cmd` has gone and they are all closed.
    drop(command);
    let mut wrote = Vec::new();
    reader.read_to_end(&mut wrote).expect("what cmd wrote");
    let code = child.wait().expect("cmd ends").code().unwrap_or(-1);
    let rows: String = String::from_utf8_lossy(&wrote).replace("\r\n", "\n").lines().map(|row| format!("{}\n", row.trim_end())).collect();
    (format!("C:\\work>{line}\n{rows}"), code)
}

#[cfg(windows)]
#[test]
fn cmd_runs_the_line_and_the_marks_find_what_the_command_wrote() {
    let marks = marks();
    let (screen, code) = cmd_pane(&typed_words(&["cmd", "/c", "echo", "hello"]));
    assert_eq!(code, 0, "{screen}");
    assert_eq!(extract(&screen, &marks), Found { output: "hello\n".into(), truncated: false, code: None }, "{screen}");
}

#[cfg(windows)]
#[test]
fn the_shell_ends_with_the_code_of_the_command_and_what_the_command_said_of_a_fault_is_what_it_wrote() {
    let marks = marks();
    let (screen, code) = cmd_pane(&typed_words(&["cmd", "/c", "echo failing & exit 7"]));
    assert_eq!(code, 7, "{screen}");
    assert_eq!(extract(&screen, &marks).output, "failing\n", "{screen}");
    // A program that is not there: the words of `cmd` are what the command wrote, and the code is not 0.
    let (screen, code) = cmd_pane(&typed_words(&["no-such-program-for-a-run-1d7f"]));
    assert_ne!(code, 0, "{screen}");
    assert!(extract(&screen, &marks).output.contains("no-such-program-for-a-run-1d7f"), "{screen}");
}

#[cfg(windows)]
#[test]
fn a_word_with_a_space_a_and_and_a_quote_reaches_cmd_whole_and_runs_nothing_else() {
    let (screen, code) = cmd_pane(&typed_words(&["echo", "say \"hi\" & bye"]));
    assert_eq!(code, 0, "{screen}");
    // `echo` of `cmd` prints its line as it is, quotes and all: all of it, and no `bye` that was run as a command of its own.
    assert_eq!(extract(&screen, &marks()).output, "\"say \"\"hi\"\" & bye\"\n", "{screen}");
}
