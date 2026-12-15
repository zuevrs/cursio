//! What Windows PowerShell hands to a program of the word that a prompt is typed as. The word is one string in `'`, which both PowerShells read as exactly the prompt, and then each writes the command line of the program in its own
//! way. Windows PowerShell (`powershell.exe`, version 5.1, which every Windows has) was asked with a program that writes down the words it is started with: a `"` in the word goes into the command line as it is, so that the program reads it as
//! a quote of its own (`say "hi"` arrives as `say hi`, `a " b` as two words), and a word with a space in it that ends in `\` is put in `"` after that `\`, which escapes the quote that closes it (`C:\My Dir\` arrives as `C:\My Dir"`). Every
//! other text that was tried (`$`, a backtick, `;`, `&`, `[`, `'`, typographic quotes and dashes, letters of other scripts, an emoji) arrives whole. PowerShell 7.3 and later write all of them right, so only Windows PowerShell has no line for
//! such a prompt, and nothing is typed (`control::run_verb::powershell_quoted` refuses the same words for both).

use super::*;
use std::path::Path;

pub(super) const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";

/// What Windows PowerShell hands a program changed, as it was measured.
pub(super) const CHANGED: [&str; 12] = ["say \"hi\"", "\"", "a \" b", "Fix the \"login\" bug", "say 'hi' and \"bye\"", "a\"b", "C:\\My Dir\\", "\\ \\", "x \\", "\\\"", "\"\"", "\"quoted\""];

/// What it hands over whole.
pub(super) const WHOLE: [&str; 27] = [
    "fix the build",
    "it's here",
    "-x",
    "$HOME and ${x} and $(date)",
    "`date`",
    "a;b & c | d",
    "[old] (1) {x}",
    "C:\\Users\\\u{418}\u{432}\u{430}\u{43d} \u{41f}\u{435}\u{442}\u{440}\u{43e}\u{432}\\\u{41c}\u{43e}\u{439} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}",
    "C:\\My Dir\\sub",
    "100%",
    "\\",
    "a\\b",
    "C:\\x\\",
    "\u{2018}x\u{2019}",
    "x\u{2013}y",
    "\u{1f600} x",
    "*",
    "?",
    "#c",
    "!x",
    "~",
    "a,b",
    "=ls",
    "@x",
    "e\u{301}",
    "two  spaces",
    "it\u{2019}s",
];

#[test]
fn windows_powershell_is_told_from_powershell_7_by_the_name_of_its_program() {
    assert!(is_windows_powershell(Path::new(WINDOWS_POWERSHELL)));
    assert!(is_windows_powershell(Path::new("powershell")));
    assert!(is_windows_powershell(Path::new("C:/Windows/System32/WindowsPowerShell/v1.0/POWERSHELL.EXE")));
    assert!(!is_windows_powershell(Path::new(PWSH)));
    assert!(!is_windows_powershell(Path::new("pwsh")));
    assert!(!is_windows_powershell(Path::new(r"C:\Windows\System32\cmd.exe")));
    assert!(!is_windows_powershell(Path::new("/bin/bash")));
}

#[test]
fn a_word_is_kept_by_windows_powershell_unless_it_has_a_double_quote_or_has_a_space_and_ends_in_a_backslash() {
    for word in CHANGED {
        assert!(!PowerShell::windows_powershell_keeps(word), "{word:?}");
    }
    for word in WHOLE {
        assert!(PowerShell::windows_powershell_keeps(word), "{word:?}");
    }
    assert!(!PowerShell::windows_powershell_keeps(""), "Windows PowerShell leaves an empty word out");
}

#[cfg(windows)]
#[test]
fn on_windows_a_prompt_that_windows_powershell_changes_is_typed_into_powershell_7_and_into_no_other_powershell() {
    // A program that is not a shim of npm: what is typed is the program itself (`shim_prompts_tests` has the shims).
    let program = |prompt: Option<&str>, shell: &str| start_line_with("claude", prompt, Path::new(shell), &|_| None);
    for prompt in CHANGED {
        assert_eq!(program(Some(prompt), WINDOWS_POWERSHELL), None, "{prompt:?}");
        assert!(program(Some(prompt), PWSH).is_some(), "{prompt:?}: PowerShell 7 writes the word into the command line right");
    }
    for prompt in WHOLE {
        assert!(program(Some(prompt), WINDOWS_POWERSHELL).is_some(), "{prompt:?}");
    }
    // A prompt of blanks is no prompt, and the line is the command alone, as it is for every shell.
    assert_eq!(program(Some("  "), WINDOWS_POWERSHELL).as_deref(), Some("claude\n"));
    assert_eq!(program(None, WINDOWS_POWERSHELL).as_deref(), Some("claude\n"));
}

/// A program that writes down the words it was started with, as the system gave them: `R ID n=COUNT [UTF-16 units in hex]...` for each start.
#[cfg(windows)]
pub(super) const ECHO: &str = r#"
use std::os::windows::ffi::OsStrExt;
fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let mut line = format!("R {} n={}", args[1].to_string_lossy(), args.len() - 2);
    for arg in &args[2..] {
        let units: Vec<String> = arg.encode_wide().map(|unit| format!("{unit:04x}")).collect();
        line.push_str(&format!(" [{}]", units.join(",")));
    }
    println!("{line}");
}
"#;

/// Every prompt that `start_line` makes a line for is handed by the real Windows PowerShell to the program as it was written: this is the one thing a spelling of a prompt is for, and the test is run
/// on every text of the corpus of odd text, on each printable character alone, between letters and at the end of a word with a space in it, and on the words that were measured to go wrong.
#[cfg(windows)]
#[test]
fn every_prompt_that_is_typed_into_the_real_windows_powershell_reaches_the_program_as_it_was_written() {
    use crate::testkit::{scratch::Scratch, stage_windows};
    let scratch = Scratch::new("powershell-prompts");
    let bin = scratch.create().join("bin");
    let Some(_) = stage_windows::built(&bin, "echoargs.exe", "powershell-prompts-echo", ECHO) else { return };
    let powershell = stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");

    let mut prompts: Vec<String> = CHANGED.iter().chain(WHOLE.iter()).map(|prompt| prompt.to_string()).collect();
    prompts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text));
    for code in 0x20u8..0x7f {
        let c = char::from(code);
        prompts.extend([format!("{c}"), format!("a{c}b"), format!("{c}{c}"), format!("{c}'"), format!("'{c}"), format!("{c}\\"), format!("a {c}\\"), format!("a {c} b")]);
    }
    prompts.retain(|prompt| !prompt.trim().is_empty());
    prompts.sort();
    prompts.dedup();

    let (mut typed, mut refused) = (Vec::new(), Vec::new());
    for (id, prompt) in prompts.iter().enumerate() {
        match start_line_with(&format!("echoargs {id}"), Some(prompt), &powershell, &|_| None) {
            Some(line) => typed.push((id, prompt.trim().to_string(), line)),
            None => refused.push(prompt.as_str()),
        }
    }
    // The lines go to one Windows PowerShell after another, a few thousand letters each, for the command line of a program is cut at 32,767.
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths))).expect("a PATH");
    let mut printed = String::new();
    let mut run = |script: &str| {
        let mut command = crate::os_exec::command(&powershell);
        command.args(command_args(&powershell));
        push_line(&mut command, &powershell, script);
        command.env("PATH", &path).stdin(std::process::Stdio::null());
        let said = command.output().expect("Windows PowerShell starts");
        printed.push_str(&String::from_utf8_lossy(&said.stdout));
        printed.push('\n');
    };
    let mut script = String::new();
    for (_, _, line) in &typed {
        if script.len() + line.len() > 12_000 {
            run(&script);
            script.clear();
        }
        script.push_str(line);
    }
    run(&script);

    let hex = |text: &str| text.encode_utf16().map(|unit| format!("{unit:04x}")).collect::<Vec<_>>().join(",");
    let mut wrong = Vec::new();
    for (id, prompt, line) in &typed {
        let wanted = format!("R {id} n=1 [{}]", hex(prompt));
        if !printed.lines().any(|said| said.trim_end() == wanted) {
            let got = printed.lines().find(|said| said.starts_with(&format!("R {id} "))).unwrap_or("nothing");
            wrong.push(format!("{prompt:?} typed as {line:?} arrived as {got}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} prompts did not reach the program as written:\n{}", wrong.len(), typed.len(), wrong.join("\n"));
    // What is refused is what cannot be read back, and nothing else that a person types a prompt of: the words that were measured whole are all typed.
    for prompt in WHOLE {
        assert!(!refused.contains(&prompt), "{prompt:?} is refused: nothing was wrong with it");
    }
    for prompt in CHANGED {
        assert!(refused.contains(&prompt), "{prompt:?} is typed: Windows PowerShell would hand it over changed");
    }
    assert!(typed.len() > 400, "the corpus was typed: {}", typed.len());
}
