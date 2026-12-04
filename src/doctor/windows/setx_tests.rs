//! The line that `cursio doctor` says to run on Windows to point Claude Code at the bash that was found (`setx CLAUDE_CODE_GIT_BASH_PATH ...`). cmd reads `%name%` in a line even inside double quotes and puts the
//! variable of that name in its place, so a path with percent signs in it (a folder that a program made with its name unexpanded, `C:\%USERNAME%\Git`) was set as another path than the one that was found.
//! The line is said, never run: the tests that run something run a program of their own that says the words it was given, with cmd and with PowerShell, and never `setx`.

use super::*;

const VARIABLE: &str = "CLAUDE_CODE_GIT_BASH_PATH";

/// Paths with percent signs: where a name stands between two (`CANARY`, `x`, `y` and `z` are variables of the test's own, which the runs below define), a folder named like a variable, runs of them,
/// one alone, at the ends, with the marks that a shell reads (a space, `&`, a bracket) and with backslashes beside them, in letters that are not ASCII, a place of the network, and nothing else.
const WITH_PERCENTS: &[&str] = &[
    r"C:\Program Files\Git%CANARY%\bin\bash.exe",
    r"C:\%CANARY%\Git\bin\bash.exe",
    r"C:\Program Files\%CANARY%\bin\bash.exe",
    r"%CANARY%\bash.exe",
    r"C:\bash%CANARY%",
    r"C:\50%\bash.exe",
    r"C:\a%%b\bash.exe",
    r"C:\a%x%y%z%b\bash.exe",
    r"C:\R&D (x86)\100%\a%CANARY%b\bash.exe",
    r"C:\dir\%CANARY%\",
    r"C:\%\%CANARY%\\bash.exe",
    "C:\\\u{420}\u{43e}\u{43c}\u{430}\u{43d} \u{418}\\%CANARY%\\bash.exe",
    r"\\server\share dir\%CANARY%\bash.exe",
    "%",
    "%%",
];

/// The words that a program is given for `line`, by the rules of the C runtime that `setx` is made with (and `CommandLineToArgvW`): white space ends a word outside quotes; a quote begins or ends a
/// quoted text, which is a part of the word; `2n` backslashes before a quote are `n` backslashes and the quote begins or ends, `2n + 1` are `n` backslashes and a quote of the text; backslashes
/// anywhere else are what they are.
fn arguments(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut words, mut word, mut inside, mut begun) = (Vec::new(), String::new(), false, false);
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' => {
                let from = at;
                while chars.get(at) == Some(&'\\') {
                    at += 1;
                }
                let count = at - from;
                begun = true;
                if chars.get(at) == Some(&'"') {
                    word.extend(std::iter::repeat_n('\\', count / 2));
                    if count % 2 == 1 {
                        word.push('"');
                        at += 1;
                    }
                } else {
                    word.extend(std::iter::repeat_n('\\', count));
                }
                continue;
            }
            '"' => {
                inside = !inside;
                begun = true;
            }
            ch if ch.is_whitespace() && !inside => {
                if begun {
                    words.push(std::mem::take(&mut word));
                    begun = false;
                }
            }
            ch => {
                word.push(ch);
                begun = true;
            }
        }
        at += 1;
    }
    if begun {
        words.push(word);
    }
    words
}

/// Whether cmd, at its prompt, could take something in `line` for the name of a variable: two percent signs that have text between them with no quote in it (a name that has a quote in it is
/// no variable of anybody's).
fn has_a_name_between_percents(line: &str) -> bool {
    let parts: Vec<&str> = line.split('%').collect();
    parts.len() > 2 && parts[1..parts.len() - 1].iter().any(|between| !between.is_empty() && !between.contains('"'))
}

#[test]
fn the_model_of_the_runtime_reads_a_line_as_the_runtime_does() {
    assert_eq!(arguments(r#"setx NAME "C:\Program Files\x""#), ["setx", "NAME", r"C:\Program Files\x"]);
    assert_eq!(arguments(r#"a "b c"d  e"#), ["a", "b cd", "e"]);
    assert_eq!(arguments(r#"x "\\" y"#), ["x", "\\", "y"]);
    assert_eq!(arguments(r#"x "a\"b" y"#), ["x", "a\"b", "y"]);
    assert_eq!(arguments(r"x C:\dir\ y"), ["x", r"C:\dir\", "y"]);
    assert_eq!(arguments(r#"x """#), ["x", ""]);
}

#[test]
fn a_path_that_has_no_percent_sign_is_said_whole_in_quotes_as_it_always_was() {
    assert_eq!(setx_line(VARIABLE, r"C:\Program Files\Git\bin\bash.exe"), r#"setx CLAUDE_CODE_GIT_BASH_PATH "C:\Program Files\Git\bin\bash.exe""#);
    assert_eq!(setx_line("X", r"C:\Git\R&D (x86)\bash.exe"), r#"setx X "C:\Git\R&D (x86)\bash.exe""#);
    assert_eq!(setx_line("X", "C:\\\u{420}\u{43e}\u{43c}\u{430}\u{43d}\\bash.exe"), "setx X \"C:\\\u{420}\u{43e}\u{43c}\u{430}\u{43d}\\bash.exe\"");
}

#[test]
fn a_path_with_percent_signs_is_said_in_a_form_that_cmd_does_not_expand_and_that_reads_back_as_the_path() {
    // It was said whole in quotes before, and then cmd could read `%CANARY%` in it: the control that says that the check sees the fault.
    let before = format!("setx {VARIABLE} \"C:\\Program Files\\Git%CANARY%\\bin\\bash.exe\"");
    assert!(has_a_name_between_percents(&before), "the check does not see a name in {before}");
    for &value in WITH_PERCENTS {
        let line = setx_line(VARIABLE, value);
        assert!(!has_a_name_between_percents(&line), "cmd could read a name in {line}");
        assert_eq!(arguments(&line), ["setx", VARIABLE, value], "{line}");
    }
    // What most of them look like: the plain is left as it is, and the quotes are where a space is and between the percent signs.
    assert_eq!(setx_line(VARIABLE, r"C:\%USERNAME%\Git\bin\bash.exe"), r#"setx CLAUDE_CODE_GIT_BASH_PATH C:\%"USERNAME"%\Git\bin\bash.exe"#);
    assert_eq!(
        setx_line(VARIABLE, r"C:\Program Files\Git%CANARY%\bin\bash.exe"),
        r#"setx CLAUDE_CODE_GIT_BASH_PATH C":\Program Files\Git"%"CANARY"%\bin\bash.exe"#
    );
}

#[test]
fn the_fix_of_a_status_line_without_bash_is_that_line() {
    let said = status_line_without_bash("bash ~/.claude/statusline.sh", Some(r"C:\Program Files\Git\bin\bash.exe"));
    assert_eq!(said.fix.as_deref(), Some(r#"setx CLAUDE_CODE_GIT_BASH_PATH "C:\Program Files\Git\bin\bash.exe""#));
    let found = r"D:\Tools\50%\%CANARY%\bin\bash.exe";
    let said = status_line_without_bash("bash ~/.claude/statusline.sh", Some(found));
    assert_eq!(said.fix, Some(setx_line(VARIABLE, found)));
    assert!(!has_a_name_between_percents(said.fix.as_deref().unwrap_or_default()), "{:?}", said.fix);
}

/// What the real shells do with the line, on Windows only: a program of the test's own is given the words in the place of `setx` (it says them, one to a line), run by cmd as a line at its prompt and by
/// PowerShell, with variables that the line must not let either put in place of what it says.
#[cfg(windows)]
mod in_the_shells {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::os::windows::process::CommandExt as _;
    use std::path::{Path, PathBuf};

    /// It says each word it is given as the numbers of its letters, in a line of its own, so that what it says is the same in every code page of a console.
    const SAYS_ITS_WORDS: &str = "fn main() {\n    for word in std::env::args().skip(1) {\n        let numbers: Vec<String> = word.chars().map(|letter| format!(\"{:x}\", u32::from(letter))).collect();\n        println!(\"{}\", numbers.join(\" \"));\n    }\n}\n";

    /// The words that `SAYS_ITS_WORDS` said.
    fn words_said(stdout: &[u8]) -> Vec<String> {
        let said = String::from_utf8_lossy(stdout);
        said.lines()
            .map(|line| line.split_whitespace().map(|number| char::from_u32(u32::from_str_radix(number, 16).expect("a number")).expect("a letter")).collect())
            .collect()
    }

    /// The variables of the runs below: what a name between percent signs would be put in place of.
    const VARIABLES: [(&str, &str); 4] = [("CANARY", "EXPANDED"), ("x", "1"), ("y", "2"), ("z", "3")];

    fn says_its_words(dir: &Path) -> Option<PathBuf> {
        crate::testkit::stage_windows::built(dir, "says-its-words.exe", "setx-says-its-words", SAYS_ITS_WORDS)
    }

    /// What `program` is given when cmd runs `line` with `setx` replaced by it, one word to a line.
    fn given_by_cmd(program: &Path, line: &str) -> Vec<String> {
        let words = line.strip_prefix("setx ").expect("a line of setx");
        // `/s` takes the first and the last quote off the text after `/c`, so that the quotes of the program and of the words are as they are written.
        let mut command = crate::os_exec::command("cmd.exe");
        command.raw_arg(format!("/d /s /c \"\"{}\" {words}\"", program.display()));
        command.envs(VARIABLES);
        let done = command.output().expect("cmd runs");
        words_said(&done.stdout)
    }

    fn a_powershell() -> Option<&'static str> {
        ["pwsh", "powershell"].into_iter().find(|program| {
            crate::os_exec::command(program).args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"]).output().is_ok_and(|done| done.status.success())
        })
    }

    /// What `program` is given when PowerShell runs `line` with `setx` replaced by it.
    fn given_by_powershell(shell: &str, dir: &Path, program: &Path, line: &str) -> Vec<String> {
        let words = line.strip_prefix("setx ").expect("a line of setx");
        let script = dir.join("line.ps1");
        std::fs::write(&script, format!("& '{}' {words}\n", program.display())).unwrap();
        let mut command = crate::os_exec::command(shell);
        command.args(["-NoProfile", "-NonInteractive", "-Command"]).arg(format!("Get-Content -Raw -Encoding UTF8 -LiteralPath '{}' | Invoke-Expression", script.display()));
        command.envs(VARIABLES);
        let done = command.output().expect("PowerShell runs");
        words_said(&done.stdout)
    }

    #[test]
    fn cmd_gives_a_program_the_path_as_it_is_where_it_was_given_the_line_for_a_path_with_percent_signs() {
        let scratch = Scratch::new("setx-cmd");
        let Some(program) = says_its_words(scratch.create()) else { return };
        // The control: said whole in quotes, as it was, cmd puts the variable in its place.
        let before = format!("setx {VARIABLE} \"C:\\Program Files\\Git%CANARY%\\bin\\bash.exe\"");
        assert_eq!(given_by_cmd(&program, &before), [VARIABLE, r"C:\Program Files\GitEXPANDED\bin\bash.exe"], "the harness does not see cmd put a variable in its place");
        for &value in WITH_PERCENTS {
            let line = setx_line(VARIABLE, value);
            assert_eq!(given_by_cmd(&program, &line), [VARIABLE, value], "{line}");
        }
        // A path without a percent sign is as it was, too.
        let plain = r"C:\Program Files (x86)\R&D\Git\bin\bash.exe";
        assert_eq!(given_by_cmd(&program, &setx_line(VARIABLE, plain)), [VARIABLE, plain]);
    }

    #[test]
    fn powershell_gives_a_program_the_path_as_it_is_where_it_was_given_the_line_for_a_path_with_percent_signs() {
        let scratch = Scratch::new("setx-powershell");
        let Some(program) = says_its_words(scratch.create()) else { return };
        let Some(shell) = a_powershell() else {
            println!("SKIPPED: no PowerShell here");
            return;
        };
        for &value in WITH_PERCENTS {
            // PowerShell reads a backslash as a backslash, where the runtime reads the ones before a quote as marks of it: a text that is nothing but backslashes between percent signs is two for each
            // one, to the program that is given the line by PowerShell. It is the same path.
            let expected = value.replace(r"%\%", r"%\\%");
            let line = setx_line(VARIABLE, value);
            assert_eq!(given_by_powershell(shell, scratch.create(), &program, &line), [VARIABLE, expected.as_str()], "{shell}: {line}");
        }
        let plain = r"C:\Program Files (x86)\R&D\Git\bin\bash.exe";
        assert_eq!(given_by_powershell(shell, scratch.create(), &program, &setx_line(VARIABLE, plain)), [VARIABLE, plain]);
    }
}
