//! A command that its agent called done, whose last lines are the words of a shell that could not run it (`bash: foo: command not found`) or that say the code it ended with
//! (`<exited with exit code 2>`): the call did not go well, whatever status the agent gave it. Some agents say `completed` of every command that ran at all, and a Thread that
//! believed that would show `Ran cargo build` in the calm colour over a line that says `command not found`.
//!
//! The rule is small, so that what a program prints is never taken for how it ended: a code of exit that the agent told wins over any word (the caller asks here only where none
//! was told), only the LAST lines of what the command printed are read, never the command line and never what the model thought about it, and a line counts only when it STARTS
//! with the shell's own words (the name of the shell or of the program, a colon, the words), so a text that has them in the middle of a line, or a listing of files that are
//! named so, is no failure.

use crate::acp::Detail;

/// How many of the last lines that a command printed are read.
const LAST_LINES: usize = 6;

/// The longest line that is read: the words of a shell are short, and a long line is a log or a minified file.
const LONGEST: usize = 400;

/// Whether what a command printed ends in the shell's own words for a command that did not run or did not end well. `details` are the lines that the call printed (those that are
/// `Detail::Output`; the rest are not read), and the caller asks only for a call that said `completed` and told no code of exit.
pub fn says_it_failed(details: &[Detail]) -> bool {
    details
        .iter()
        .rev()
        .filter_map(|detail| match detail {
            Detail::Output(line) => Some(line.as_str()),
            _ => None,
        })
        .take(LAST_LINES)
        .any(is_failure_line)
}

/// Whether one line is the shell's own words for a failure.
fn is_failure_line(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && line.len() <= LONGEST && (ended_with_a_code(line) || shell_could_not_run(line) || powershell_could_not_run(line) || cmd_could_not_run(line))
}

/// `<exited with exit code 2>`, `Process exited with exit code 1`, `Exit code: 127`: a line that says nothing but that the command ended with a code that is not 0.
fn ended_with_a_code(line: &str) -> bool {
    let lower = line.trim_matches(|ch: char| matches!(ch, '<' | '>' | '[' | ']' | '(' | ')' | '.' | ' ')).to_ascii_lowercase();
    ["process exited with exit code", "command exited with exit code", "exited with exit code", "exit code"]
        .iter()
        .find_map(|head| lower.strip_prefix(head))
        .map(|rest| rest.trim_start_matches([':', ' ']))
        .is_some_and(|code| !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_digit()) && !code.trim_start_matches('0').is_empty())
}

/// Whether a word is the name of a shell, as a line of its own begins (`bash`, `-zsh`, `/bin/sh`, `cmd.exe`).
fn is_shell(word: &str) -> bool {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word).trim_start_matches('-');
    let name = name.strip_suffix(".exe").unwrap_or(name);
    matches!(name, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh" | "fish" | "csh" | "tcsh" | "busybox" | "pwsh" | "powershell" | "cmd")
}

/// `bash: foo: command not found`, `bash: line 1: foo: command not found`, `zsh:1: command not found: foo`, `sh: 1: foo: not found`, `bash: ./run.sh: No such file or directory`, and a
/// program's own `foo: command not found` and `cat: x: No such file or directory`. The line begins with one word and a colon (`zsh:1` is one): a line that begins with a path and a
/// number (`src/a.rs:12: ...`, what a search prints) is none of these.
fn shell_could_not_run(line: &str) -> bool {
    let Some((first, rest)) = line.split_once(": ") else { return false };
    let program = first.split(':').next().unwrap_or(first);
    if program.is_empty() || first.contains(char::is_whitespace) {
        return false;
    }
    let rest = rest.trim().to_lowercase();
    let shell = is_shell(program);
    if rest == "command not found" {
        return !first.contains(':') || shell;
    }
    if shell {
        return rest.ends_with("command not found")
            || rest.starts_with("command not found")
            || rest.ends_with(": not found")
            || rest.ends_with("no such file or directory");
    }
    !first.contains(':') && rest.ends_with("no such file or directory")
}

/// `foo : The term 'foo' is not recognized as the name of a cmdlet, function, script file, or operable program.` (Windows PowerShell), the same with `foo:` and `a name of ... executable`
/// (PowerShell 7), and the line that its error record ends with, `+ FullyQualifiedErrorId : CommandNotFoundException`. What comes before `The term` is the command and a colon, or nothing.
fn powershell_could_not_run(line: &str) -> bool {
    if line.starts_with("+ FullyQualifiedErrorId") {
        return line.ends_with("CommandNotFoundException");
    }
    let lower = line.to_lowercase();
    let Some(at) = lower.find("the term '") else { return false };
    let before = lower[..at].trim_end();
    let before = before.strip_suffix(':').unwrap_or(before).trim_end();
    let said = &lower[at..];
    !before.contains(char::is_whitespace) && (said.contains("is not recognized as the name of a cmdlet") || said.contains("is not recognized as a name of a cmdlet"))
}

/// `'foo' is not recognized as an internal or external command,` and the line that follows it (`operable program or batch file.`).
fn cmd_could_not_run(line: &str) -> bool {
    let lower = line.to_lowercase();
    (lower.starts_with('\'') && lower.contains("' is not recognized as an internal or external command")) || lower == "operable program or batch file."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(printed: &[&str]) -> Vec<Detail> {
        printed.iter().map(|line| Detail::Output(line.to_string())).collect()
    }

    fn failed(printed: &[&str]) -> bool {
        says_it_failed(&lines(printed))
    }

    #[test]
    fn the_last_lines_of_a_command_that_could_not_run_say_so_in_the_words_of_each_shell() {
        let cases: [(&str, &[&str]); 16] = [
            ("bash", &["bash: foo: command not found"]),
            ("bash -c", &["bash: line 1: foo: command not found"]),
            ("a login shell", &["-bash: foo: command not found"]),
            ("zsh", &["zsh: command not found: foo"]),
            ("zsh -c", &["zsh:1: command not found: foo"]),
            ("dash", &["/bin/sh: 1: foo: not found"]),
            ("sh on a Mac", &["sh: foo: command not found"]),
            ("a program that ends like a shell", &["foo: command not found"]),
            ("a script that is not there", &["bash: ./run.sh: No such file or directory"]),
            ("cat of a file that is not there", &["cat: notes.txt: No such file or directory"]),
            ("a command after what it printed", &["Compiling app v0.1.0", "warning: unused variable", "bash: cargo: command not found"]),
            ("Windows PowerShell", &["foo : The term 'foo' is not recognized as the name of a cmdlet, function, script file, or operable program.", "At line:1 char:1"]),
            ("PowerShell 7", &["foo: The term 'foo' is not recognized as a name of a cmdlet, function, script file, or executable program."]),
            ("the error record of PowerShell", &["    + CategoryInfo          : ObjectNotFound: (foo:String) [], CommandNotFoundException", "    + FullyQualifiedErrorId : CommandNotFoundException"]),
            ("cmd.exe", &["'foo' is not recognized as an internal or external command,", "operable program or batch file."]),
            ("the line that an agent puts after a command that ended with a code", &["building", "<exited with exit code 2>"]),
        ];
        for (name, printed) in cases {
            assert!(failed(printed), "{name}: {printed:?}");
        }
        for printed in [&["Process exited with exit code 1"][..], &["Exit code: 127"][..], &["exit code 2"][..]] {
            assert!(failed(printed), "{printed:?}");
        }
    }

    #[test]
    fn a_command_that_ended_well_is_not_taken_for_one_that_did_not_by_the_words_it_printed() {
        let cases: [(&str, &[&str]); 14] = [
            ("the words in the middle of a text", &["If you see `command not found`, add the folder to your PATH."]),
            ("the words of a README line about the shell", &["Run it again: bash: foo: command not found means that foo is not installed"]),
            ("a search that found the words in a file", &["docs/setup.md:12:bash: foo: command not found", "docs/setup.md:30: cat: x: No such file or directory"]),
            ("the words inside a quotation", &["    \"bash: foo: command not found\","]),
            ("a listing of files that are named so", &["command not found.md", "exited with exit code 2.txt", "No such file or directory.log"]),
            ("a test that says a failure it expects", &["test shell::missing_program_is_reported ... ok", "test result: ok. 1 passed; 0 failed"]),
            ("an exit code of zero", &["<exited with exit code 0>", "Exit code: 0", "exit code 00"]),
            ("an exit code in a sentence", &["the build ended with exit code 2 on the first try and 0 on the second"]),
            ("a line of a log that has the words early and normal lines after the last six", &["bash: foo: command not found", "1", "2", "3", "4", "5", "6"]),
            ("an error message of a program that is no shell line", &["Error: ENOENT: no such file or directory, open 'x.txt'"]),
            ("the words after a long sentence", &["The shell said it: bash: foo: command not found"]),
            ("the explanation of a term", &["the term 'foo' is not recognized as a cmdlet in this guide"]),
            ("a Rust panic that holds the words", &["thread 'main' panicked at src/main.rs:3:5: called `Result::unwrap()` on an `Err` value: Os { code: 2, message: \"No such file or directory\" }"]),
            ("nothing at all", &[]),
        ];
        for (name, printed) in cases {
            assert!(!failed(printed), "{name}: {printed:?}");
        }
    }

    #[test]
    fn only_the_lines_a_call_printed_are_read_and_a_very_long_line_is_not() {
        // A file change is no line of output, and the output is what stands last.
        let mixed = [Detail::File("a.rs".into()), Detail::Output("bash: foo: command not found".into()), Detail::Added("bash: x: command not found".into()), Detail::Exit(1)];
        assert!(says_it_failed(&mixed));
        assert!(!says_it_failed(&[Detail::Added("bash: foo: command not found".into()), Detail::Removed("zsh: command not found: foo".into())]));
        let long = format!("bash: {}: command not found", "x".repeat(500));
        assert!(!failed(&[long.as_str()]), "a line that long is a log, not a shell's word");
    }
}
