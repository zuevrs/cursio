//! What a Git Bash hands a program of the prompt that is typed as its one word. The runtime that starts a program takes a word that looks like a POSIX path for one and writes it as a Windows path in the command line of a
//! program that is no bash's own (measured with Git for Windows 2.56 and a program that writes down the words it is started with): `/review` arrives as `C:/Program Files/Git/review` and `/a/b` as `A:/b`, so the commands that
//! an agent takes as a first message (`/init`, `/model sonnet`) reached it as the name of a file. `//` at the start of a word is read as one `/` and no path while no other `/` is in the word. The same is done to a word that has a
//! mark, `=` or `"` in front of its `/`, or is a dash, a letter and a `/` (`-I/x`); and not to a word that begins with a letter, a digit, a dot or a `~`, or to any word after the first. A word that is a `/`, a letter and a `:`
//! (`/c: what is it`) is read as a drive and loses its `/` (`c:`), the second `/` makes it right.

use super::*;

/// Slash commands, as they are written and as they are typed; the last eight begin with a letter and a `:`, which the runtime reads as a drive and writes without the `/` (`/x:` was `x:`).
const COMMANDS: [(&str, &str); 14] = [
    ("/init", "//init"),
    ("/review the diff", "//review the diff"),
    ("/model sonnet", "//model sonnet"),
    ("/", "//"),
    ("/compact", "//compact"),
    ("  /help me  ", "//help me"),
    ("/x:", "//x:"),
    ("/X: how", "//X: how"),
    ("/x:foo", "//x:foo"),
    ("/c:;", "//c:;"),
    ("/x:y:", "//x:y:"),
    ("/a:b;c", "//a:b;c"),
    ("/x: what is it", "//x: what is it"),
    ("/x:.", "//x:."),
];

/// Prompts that are read as a path and have no spelling that is not.
const NO_LINE: [&str; 14] =
    ["/review src/lib.rs", "/a/b", "/usr/bin", "//x", "///x", "--dir=/foo", "name=/x", "-I/foo", "@/x", "$/x", "(/x)", "\"/x\"", "-a,/x", "=/x"];

/// Prompts that are left as they are.
const LEFT_ALONE: [&str; 24] = [
    "fix the build",
    "see /etc/hosts",
    "src/main.rs",
    "a/b",
    "./x",
    "../x",
    "~/x",
    "C:\\x",
    "x:/y",
    "c:/x",
    "http://x/y",
    "and/or",
    "1/2",
    "--a=b/c",
    "--a/b",
    "-1/2",
    "-/x",
    "[/x]",
    "'/x'",
    "x/",
    "foo:/bar",
    "a /b",
    "-I /foo",
    "it's here",
];

/// Prompts that begin with one `/` and have a character in them that makes the runtime leave the whole word alone (a quote, `*`, `?`, `[`, `]`, a backtick, `:`, `;`): they are typed as they are, and the second `/` of
/// `//review it's` would stay in it, so a slash command with an apostrophe in its words was given to the agent as `//review it's`. After a letter and a `:` it takes a quote, `*` and the like, or `::`, to do that (`/x::`).
const LEFT_BY_THE_RUNTIME: [&str; 17] = [
    "/review what's up",
    "/init it's",
    "/find src?",
    "/x*",
    "/model a:b",
    "/note: fine",
    "/review [x]",
    "/x `y`",
    "/'",
    "/;;",
    "/review fix; then run",
    "/say \"it's\"",
    "/x::",
    "/x:*",
    "/x:it's",
    "/xy:",
    "/1:",
];

/// Prompts that begin with one `/` and have no spelling although no other `/` is in them: a `\` is written as a `/` by the runtime whatever is done, and a `~` or an `@` right after the `/` stays with the second one.
const NO_LINE_TOO: [&str; 7] = ["/\\", "/x\\y", "/x \\", "/review C:\\x", "/~", "/~x", "/@@"];

#[test]
fn a_word_is_read_as_a_path_by_git_bash_where_it_was_measured_to_be() {
    for (prompt, _) in COMMANDS {
        assert!(git_bash_reads_a_path(prompt.split_whitespace().next().unwrap()), "{prompt:?}");
    }
    for prompt in NO_LINE.into_iter().chain(LEFT_BY_THE_RUNTIME).chain(NO_LINE_TOO) {
        assert!(git_bash_reads_a_path(prompt.split_whitespace().next().unwrap()), "{prompt:?}");
    }
    for prompt in LEFT_ALONE {
        assert!(!git_bash_reads_a_path(prompt.split_whitespace().next().unwrap()), "{prompt:?}");
    }
    assert!(!git_bash_reads_a_path(""));
    // The marks that were tried in front of `/x`: every one of these was rewritten, and none of the others.
    for mark in "!\"#$%&()+,;<=>@^_{|}".chars() {
        assert!(git_bash_reads_a_path(&format!("{mark}/x")), "{mark}");
    }
    for mark in "'*-.:?[\\]`~ab09".chars() {
        assert!(!git_bash_reads_a_path(&format!("{mark}/x")), "{mark}");
    }
}

#[test]
fn a_prompt_that_begins_with_a_slash_has_one_more_for_git_bash_and_none_that_has_another_slash_has_no_spelling() {
    for (prompt, typed) in COMMANDS {
        assert_eq!(git_bash_word(prompt).as_deref(), Some(typed), "{prompt:?}");
    }
    for prompt in NO_LINE {
        assert_eq!(git_bash_word(prompt), None, "{prompt:?}");
    }
    for prompt in LEFT_ALONE.into_iter().chain(LEFT_BY_THE_RUNTIME) {
        assert_eq!(git_bash_word(prompt).as_deref(), Some(prompt), "{prompt:?}");
    }
    for prompt in NO_LINE_TOO {
        assert_eq!(git_bash_word(prompt), None, "{prompt:?}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_prompt_that_a_git_bash_reads_as_a_path_is_typed_with_a_second_slash_or_not_at_all_and_no_other_shell_is_asked() {
    use std::path::Path;
    const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";
    const WSL_LAUNCHER: &str = r"C:\Windows\System32\bash.exe";
    // A program that is no shim, wherever this computer has one: what is typed is the word and nothing about how the program is started.
    let start_line = |command: &str, prompt: Option<&str>, shell: &Path| start_line_with(command, prompt, shell, &|_| None);
    for (prompt, typed) in COMMANDS {
        assert_eq!(start_line("claude", Some(prompt), Path::new(GIT_BASH)), Some(format!("claude '{typed}'\n")), "{prompt:?}");
    }
    for prompt in NO_LINE.into_iter().chain(NO_LINE_TOO) {
        assert_eq!(start_line("claude", Some(prompt), Path::new(GIT_BASH)), None, "{prompt:?}");
    }
    for prompt in LEFT_ALONE.into_iter().chain(LEFT_BY_THE_RUNTIME) {
        assert_eq!(start_line("claude", Some(prompt), Path::new(GIT_BASH)), Some(format!("claude '{}'\n", prompt.replace('\'', "'\\''"))), "{prompt:?}");
    }
    // The shells that no runtime of Git rewrites a word for: a distribution of WSL, the launcher of WSL that is called `bash.exe`, a `bash` that no path says is Git's, PowerShell and `cmd`.
    for shell in [r"C:\Windows\System32\wsl.exe", WSL_LAUNCHER, "bash"] {
        assert_eq!(start_line("claude", Some("/init"), Path::new(shell)).as_deref(), Some("claude '/init'\n"), "{shell}");
        assert_eq!(start_line("claude", Some("/review src/lib.rs"), Path::new(shell)).as_deref(), Some("claude '/review src/lib.rs'\n"), "{shell}");
    }
    assert_eq!(start_line("claude", Some("/init"), Path::new(r"C:\Program Files\PowerShell\7\pwsh.exe")).as_deref(), Some("claude /init\n"), "PowerShell hands a word that begins with a slash on as it is");
    assert_eq!(start_line("claude", Some("/init"), Path::new(r"C:\Windows\System32\cmd.exe")).as_deref(), Some("claude \"/init\"\n"));
    // No prompt, or one of blanks, is the line of the command alone.
    assert_eq!(start_line("claude", Some("  "), Path::new(GIT_BASH)).as_deref(), Some("claude\n"));
    assert_eq!(start_line("claude", None, Path::new(GIT_BASH)).as_deref(), Some("claude\n"));
}

/// A program that writes down the words it was started with, each as the system gave it: `A INDEX [UTF-16 units in hex]` for each.
#[cfg(windows)]
const ECHO_EACH: &str = r#"
use std::os::windows::ffi::OsStrExt;
fn main() {
    for (at, arg) in std::env::args_os().skip(1).enumerate() {
        let units: Vec<String> = arg.encode_wide().map(|unit| format!("{unit:04x}")).collect();
        println!("A {at} {}", units.join(","));
    }
}
"#;

/// Every prompt that `start_line` makes a line for is handed by the real Git Bash to the program as it was written; the ones that it has no line for are the ones that the runtime would rewrite. The corpus is the words
/// above, the corpus of odd text, and every printable character in front of a `/` in eight forms and in each place of a word that begins with a `/` in fifteen (what the runtime was measured on, the drives among them), and all of it goes
/// to the program in a few lines.
#[cfg(windows)]
#[test]
fn every_prompt_that_is_typed_into_the_real_git_bash_reaches_the_program_as_it_was_written() {
    use crate::testkit::{scratch::Scratch, stage_windows};
    let Some(bash) = stage_windows::git_bash() else {
        println!("SKIPPED: there is no Git Bash on this computer");
        return;
    };
    let scratch = Scratch::new("git-bash-prompts");
    let bin = scratch.create().join("bin");
    let Some(_) = stage_windows::built(&bin, "echoeach.exe", "git-bash-prompts-echo", ECHO_EACH) else { return };

    let mut prompts: Vec<String> = COMMANDS.iter().map(|(prompt, _)| prompt.trim().to_string()).collect();
    prompts.extend(NO_LINE.iter().chain(&LEFT_ALONE).chain(&LEFT_BY_THE_RUNTIME).chain(&NO_LINE_TOO).map(|prompt| prompt.to_string()));
    prompts.extend(["\u{e9}/x", "\u{44f}/x", "\u{65e5}\u{672c}/x", "\u{2018}/x", "\u{1f600}/x", "/\u{44f}", "/\u{65e5}\u{672c} \u{44f}"].map(String::from));
    prompts.extend(crate::testkit::hostile::texts().into_iter().map(|(_, text)| text).filter(|text| !text.chars().any(char::is_control)));
    for code in 0x21u8..0x7f {
        let c = char::from(code);
        prompts.extend([format!("{c}/x"), format!("{c}{c}/x"), format!("a{c}/x"), format!("-{c}/x"), format!("--{c}/x"), format!("-a{c}/x"), format!("{c}x/y"), format!("{c}/x y")]);
        // A word that begins with one `/`, with the character in each place of it and of the words after: some of them make the runtime leave the word alone, and a second `/` stays in it.
        for form in ["/ab{c}cd", "/ab{c}", "/ab {c}x", "/ab x{c}y", "/ab x{c}", "/{c}", "/{c}x", "/x{c}", "/{c}{c}", "/{c} y", "/x {c}", "/x:{c}", "/X:a{c}", "/x: {c}", "/x:a {c}"] {
            prompts.push(form.replace("{c}", &c.to_string()));
        }
    }
    prompts.retain(|prompt| !prompt.trim().is_empty());
    prompts.iter_mut().for_each(|prompt| *prompt = prompt.trim().to_string());
    prompts.sort();
    prompts.dedup();

    let (mut typed, mut refused) = (Vec::new(), Vec::new());
    for prompt in &prompts {
        let Some(line) = start_line_with("echoeach", Some(prompt), &bash, &|_| None) else {
            refused.push(prompt.as_str());
            continue;
        };
        let word = line.strip_prefix("echoeach ").and_then(|rest| rest.strip_suffix('\n')).expect("the line is the command, a space, the word and the end of the line").to_string();
        typed.push((prompt.as_str(), word));
    }
    // One line of a few thousand letters at a time: the runtime of the bash cuts the line of `-c` at 8,186 bytes.
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths))).expect("a PATH");
    let mut printed = String::new();
    let mut run = |words: &[&str]| {
        let mut command = crate::os_exec::command(&bash);
        command.args(command_args(&bash));
        push_line(&mut command, &bash, &format!("echoeach {}", words.join(" ")));
        command.env("PATH", &path).stdin(std::process::Stdio::null());
        let said = command.output().expect("Git Bash starts");
        printed.push_str(&String::from_utf8_lossy(&said.stdout));
    };
    let (mut batch, mut size): (Vec<&str>, usize) = (Vec::new(), 0);
    for (_, word) in &typed {
        if size + word.len() > 7_000 {
            run(&batch);
            batch.clear();
            size = 0;
        }
        batch.push(word);
        size += word.len() + 1;
    }
    run(&batch);

    // The words of each run are numbered from 0 again: a line of the output belongs to the run that said it.
    let mut said: Vec<String> = Vec::new();
    for line in printed.lines() {
        if let Some(rest) = line.strip_prefix("A ") {
            said.push(rest.split_once(' ').map_or_else(String::new, |(_, units)| units.trim_end().to_string()));
        }
    }
    assert_eq!(said.len(), typed.len(), "the program said a line for each word");
    let hex = |text: &str| text.encode_utf16().map(|unit| format!("{unit:04x}")).collect::<Vec<_>>().join(",");
    let wrong: Vec<String> = typed
        .iter()
        .zip(&said)
        .filter(|((prompt, _), got)| hex(prompt) != **got)
        .map(|((prompt, word), got)| format!("{prompt:?} typed as {word} arrived as {:?}", String::from_utf16_lossy(&got.split(',').filter_map(|unit| u16::from_str_radix(unit, 16).ok()).collect::<Vec<_>>())))
        .collect();
    assert!(wrong.is_empty(), "{} of {} prompts did not reach the program as written:\n{}", wrong.len(), typed.len(), wrong.join("\n"));
    for prompt in NO_LINE.into_iter().chain(NO_LINE_TOO) {
        assert!(refused.contains(&prompt), "{prompt:?} is typed: Git Bash would read it as a path");
    }
    for (prompt, _) in COMMANDS {
        assert!(typed.iter().any(|(typed, _)| *typed == prompt.trim()), "{prompt:?} is refused: it has the spelling of a second slash");
    }
    for prompt in LEFT_ALONE.into_iter().chain(LEFT_BY_THE_RUNTIME) {
        assert!(!refused.contains(&prompt), "{prompt:?} is refused: nothing was wrong with it");
    }
    assert!(typed.len() > 400, "the corpus was typed: {}", typed.len());
}
