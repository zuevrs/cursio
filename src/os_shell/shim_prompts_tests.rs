//! What a prompt becomes on the way to an agent that npm (or the installer of the agent) left a `.cmd` shim for, in the two shells that start a shim by way of `cmd`. Windows PowerShell types `cmd /c AGENT 'WORD'`, and the word is
//! spelt for `cmd` (`cmd_words_tests`), so a prompt with a `"` in it, which Windows PowerShell hands a program itself changed, is typed for a shim and not for a program. A Git Bash names the `.cmd` itself where the shim has no script
//! beside it, and the runtime of the bash makes the command line that `cmd` reads (measured with Git for Windows 2.56 and a shim that writes down the words it is given): `x&ver` ran `ver`, `x>y` made a file `y`, `x|ver` was a pipe,
//! `a^b` arrived as `ab`, `%OS%` was read even between quotes, and a `"` of the word, written `\"`, was read by `cmd` as the end of a quote. A word with a space or a tab in it is put in `"` by the runtime, and then `&`, `|`, `<`,
//! `>` and `^` are no more than letters.

use super::*;
use std::path::{Path, PathBuf};

const WINDOWS_POWERSHELL: &str = super::windows_powershell_tests::WINDOWS_POWERSHELL;
const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";

/// What a computer has: two agents that are a `.cmd` shim alone (no script of npm beside them) and the `.exe` of Claude Code.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "codex" | "pi" => Some(PathBuf::from(format!(r"C:\Users\a\AppData\Roaming\npm\{name}.cmd"))),
        "claude" => Some(PathBuf::from(r"C:\Users\a\.local\bin\claude.exe")),
        _ => None,
    }
}

/// Prompts that `cmd` would read as more than the word when a Git Bash starts a shim with them: a `"`, two `%`, and a bare word with `&`, `|`, `<`, `>` or `^` in it.
const MORE_THAN_A_WORD: [&str; 20] = [
    "a&b",
    "a|b",
    "a<b",
    "a>b",
    "a^b",
    "Vec<String>",
    "x&ver",
    "a>b.txt",
    "&",
    "^",
    "say \"hi\"",
    "\"",
    "a \"b c",
    "Fix the \"login\" bug & ship",
    "x %PATH% y",
    "%a%",
    "100% of 50%",
    "%%",
    "x%y%z",
    "a\"b",
];

/// Prompts that it reads as the one word: the ones with a space in it (the runtime puts them in `"`, where `cmd` reads no more than letters), and the ones with no mark of its own.
const ONE_WORD: [&str; 22] = [
    "fix the build",
    "it's here",
    "a & b",
    "a > b.txt",
    "a^b c",
    "(a) b",
    "a;b",
    "a,b=c",
    "a\\b",
    "C:\\x\\",
    "x y\\",
    "50%",
    "100%",
    "%a",
    "!x!",
    "(a)",
    "/init",
    "a\tb & c",
    "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}",
    "\u{43f}\u{440}\u{438} & \u{432}\u{435}\u{442}",
    "[old] {x} #c ~",
    "a'b",
];

#[test]
fn a_prompt_is_one_word_for_cmd_when_a_git_bash_names_a_shim_unless_it_has_a_quote_two_percent_signs_or_a_bare_word_with_a_mark_of_cmd() {
    for prompt in MORE_THAN_A_WORD {
        assert!(!git_bash_cmd_keeps(prompt), "{prompt:?}");
    }
    for prompt in ONE_WORD {
        assert!(git_bash_cmd_keeps(prompt), "{prompt:?}");
    }
    // A line break ends the command line of `cmd`, and the other controls have no spelling in it; a tab is a blank.
    for prompt in ["a\nb", "a\r", "a\u{7}b", "\u{1b}x", "a b\nc"] {
        assert!(!git_bash_cmd_keeps(prompt), "{prompt:?}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_prompt_that_cmd_would_read_as_more_than_a_word_is_not_typed_into_a_git_bash_for_a_shim_and_is_typed_for_any_other_program_and_shell() {
    for prompt in MORE_THAN_A_WORD.into_iter().chain(["a\nb"]) {
        assert_eq!(start_line_with("codex", Some(prompt), Path::new(GIT_BASH), &found), None, "{prompt:?}: the runtime of the bash makes `cmd` read it as more than the word");
        assert!(start_line_with("claude", Some(prompt), Path::new(GIT_BASH), &found).is_some(), "{prompt:?}: the program that is an `.exe` is given what the bash was given");
        assert!(start_line_with("nothing-here", Some(prompt), Path::new(GIT_BASH), &found).is_some(), "{prompt:?}: a program that is not found is started as it was");
        assert!(start_line_with("pi 1 && codex", Some(prompt), Path::new(GIT_BASH), &found).is_some(), "{prompt:?}: a line of more than a command is not named by the ending of a shim");
        assert!(start_line_with("codex", Some(prompt), Path::new(r"C:\Windows\System32\wsl.exe"), &found).is_some(), "{prompt:?}: a distribution of WSL starts no shim");
    }
    for prompt in ONE_WORD {
        assert!(start_line_with("codex", Some(prompt), Path::new(GIT_BASH), &found).is_some(), "{prompt:?}");
    }
    // The shells that start a shim in another way: PowerShell by `cmd /c` with the word spelt for `cmd`, and `cmd` as a word in `"`.
    for prompt in ["a&b", "a>b", "x %PATH% y", "100% of 50%"] {
        for shell in [WINDOWS_POWERSHELL, PWSH] {
            assert!(start_line_with("codex", Some(prompt), Path::new(shell), &found).is_some(), "{shell}: {prompt:?}");
        }
        assert!(start_line_with("codex", Some(prompt), Path::new(CMD), &found).is_some(), "{prompt:?}");
    }
    // A shim with the script of npm beside it is not named by its ending: the bash runs the script, which is no batch file.
    let scratch = crate::testkit::scratch::Scratch::new("shim-with-a-script");
    let dir = scratch.create();
    let (shim, script) = (dir.join("agentx.cmd"), dir.join("agentx"));
    std::fs::write(&shim, "@echo off\r\n").expect("a shim");
    std::fs::write(&script, "#!/bin/sh\n").expect("a script");
    let with_script = |name: &str| (name == "agentx").then(|| shim.clone());
    assert!(start_line_with("agentx", Some("a&b"), Path::new(GIT_BASH), &with_script).is_some());
    std::fs::remove_file(&script).expect("the script is taken away");
    assert_eq!(start_line_with("agentx", Some("a&b"), Path::new(GIT_BASH), &with_script), None);
    assert_eq!(start_line_with("agentx", Some("a & b"), Path::new(GIT_BASH), &with_script).as_deref(), Some("agentx 'a & b'\n"));
}

#[cfg(windows)]
#[test]
fn on_windows_a_prompt_with_a_quote_is_typed_into_windows_powershell_for_a_shim_and_for_no_other_program() {
    use super::windows_powershell_tests::CHANGED;
    for prompt in CHANGED {
        let line = start_line_with("codex", Some(prompt), Path::new(WINDOWS_POWERSHELL), &found);
        assert!(line.is_some(), "{prompt:?}: a shim is started through `cmd`, with the word spelt for it");
        assert_eq!(start_line_with("claude", Some(prompt), Path::new(WINDOWS_POWERSHELL), &found), None, "{prompt:?}: an `.exe` is given what Windows PowerShell writes");
        assert_eq!(start_line_with("nothing-here", Some(prompt), Path::new(WINDOWS_POWERSHELL), &found), None, "{prompt:?}: a program that is not found is the program itself");
        assert_eq!(start_line_with("pi 1 && codex", Some(prompt), Path::new(WINDOWS_POWERSHELL), &found), None, "{prompt:?}: a line of more than a command is read as the program itself");
        assert!(start_line_with("claude", Some(prompt), Path::new(PWSH), &found).is_some(), "{prompt:?}: PowerShell 7 writes the word into the command line right");
    }
}

/// Every prompt that is typed into the real Git Bash for a shim that has no script beside it (`start_line_with`, then `through_cmd_for`, which names the `.cmd`) reaches the program that the shim runs as it was written, and `cmd`
/// does nothing else on the way: no file is made by a `>` and no program is run by a `&`. What is not typed is what `git_bash_cmd_keeps` says `cmd` would read as more than the word, and nothing of the rest.
#[cfg(windows)]
#[test]
fn every_prompt_that_is_typed_for_a_shim_into_the_real_git_bash_reaches_the_program_as_it_was_written() {
    use super::windows_powershell_tests::{CHANGED, ECHO, WHOLE};
    use crate::testkit::{scratch::Scratch, stage_windows};
    let Some(bash) = stage_windows::git_bash() else {
        println!("SKIPPED: there is no Git Bash on this computer");
        return;
    };
    let scratch = Scratch::new("git-bash-shim-prompts");
    let (bin, work) = (scratch.create().join("bin"), scratch.create().join("work"));
    std::fs::create_dir_all(&work).expect("a folder to work in");
    let Some(echo) = stage_windows::built(&bin, "echoargs.exe", "powershell-prompts-echo", ECHO) else { return };
    let shim = stage_windows::batch(&bin, "echoshim", &format!("\"{}\" %*", echo.display()));
    let found = |name: &str| (name == "echoshim").then(|| shim.clone());

    let mut prompts: Vec<String> = CHANGED.iter().chain(WHOLE.iter()).chain(MORE_THAN_A_WORD.iter()).chain(ONE_WORD.iter()).map(|prompt| prompt.to_string()).collect();
    prompts.extend(
        ["a&b", "a|b", "a<b", "a>b", "a^b", "(a)", "Vec<String>", "a>b.txt", "100%", "%PATH%", "x %USERNAME% y", "%~dp0", "%1", "%*", "a&calc", "a & b", "R&D", "50% off", "&", "|", ">", "<", "^", "%", "(", ")", "a%", "%a", "a!b"]
            .map(String::from),
    );
    prompts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text));
    for code in 0x20u8..0x7f {
        let c = char::from(code);
        prompts.extend([format!("{c}"), format!("a{c}b"), format!("{c}{c}"), format!("{c}'"), format!("'{c}"), format!("{c}\\"), format!("a {c}\\"), format!("a {c} b"), format!("{c}x y")]);
        // The first prompt that is a command of the agent: the runtime of the bash rewrites a word that begins with a `/` for the `.cmd` as it does for a program.
        prompts.extend([format!("/{c}"), format!("/x{c}"), format!("/x:{c}"), format!("/ab {c}x")]);
    }
    // A NUL is in the command line of no program.
    prompts.retain(|prompt| !prompt.trim().is_empty() && !prompt.contains('\0'));
    prompts.iter_mut().for_each(|prompt| *prompt = prompt.trim().to_string());
    prompts.sort();
    prompts.dedup();

    let (mut typed, mut refused) = (Vec::new(), Vec::new());
    for (id, prompt) in prompts.iter().enumerate() {
        let Some(line) = start_line_with(&format!("echoshim {id}"), Some(prompt), &bash, &found) else {
            refused.push(prompt.as_str());
            continue;
        };
        let routed = through_cmd_for(&bash, &line, found);
        assert!(routed.starts_with("echoshim.cmd "), "{prompt:?} is typed as {line:?} and the shim is not named by its ending: {routed:?}");
        typed.push((id, prompt.as_str(), routed));
    }
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths))).expect("a PATH");
    let mut printed = String::new();
    let mut run = |script: &str| {
        let mut command = crate::os_exec::command(&bash);
        command.args(command_args(&bash));
        push_line(&mut command, &bash, script);
        command.env("PATH", &path).current_dir(&work).stdin(std::process::Stdio::null());
        let said = command.output().expect("Git Bash starts");
        printed.push_str(&String::from_utf8_lossy(&said.stdout));
        printed.push('\n');
    };
    let mut script = String::new();
    for (_, _, line) in &typed {
        // A script of the size that the runtime of the bash takes of the line of `-c` (8,186 bytes), a few at a time.
        if script.len() + line.len() > 7_000 {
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
    let made: Vec<String> = std::fs::read_dir(&work).expect("the folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(made.is_empty(), "cmd made files of the words of a prompt: {made:?}");
    assert!(wrong.is_empty(), "{} of {} prompts did not reach the program as written:\n{}", wrong.len(), typed.len(), wrong.join("\n"));
    // What is not typed is what a Git Bash would read as a path (`git_bash_word`) or `cmd` as more than the word: the word that is typed is the one that `cmd` is given.
    for prompt in &prompts {
        let not_typed = git_bash_word(prompt).is_none_or(|word| !git_bash_cmd_keeps(&word));
        assert_eq!(refused.contains(&prompt.as_str()), not_typed, "{prompt:?}");
    }
    assert!(typed.len() > 300, "the corpus was typed: {}", typed.len());
    assert!(refused.len() > 20, "the corpus has words that were refused: {}", refused.len());
}
