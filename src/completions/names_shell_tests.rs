//! What the helper says to the shell that asks (`cursio completions names KIND --shell SHELL`): a name that the script of that shell would run, read or split is left out,
//! and PowerShell's script, which writes every name that is not plain in single quotes, is given the names that bash's is not. The real completer of PowerShell is run on
//! what the helper says here in `powershell_tests`.

use super::names::render;
use super::*;

fn pair(name: &str) -> (String, String) {
    (name.to_string(), "about".to_string())
}

/// The shells whose scripts hand a name on to the shell to read (bash's `compgen -W` expands it), and the person who asks by hand and names none.
const STRICT: [Option<Shell>; 4] = [None, Some(Shell::Bash), Some(Shell::Zsh), Some(Shell::Fish)];

/// Names that a Computer may be called, that the script of PowerShell offers in single quotes, whole, and that bash would run, expand, split or change.
const ONLY_FOR_POWERSHELL: &[&str] = &[
    "my box",
    "it's",
    "say \"hi\"",
    "$HOME",
    "${HOME}",
    "$(touch${IFS}x)",
    "`touch${IFS}x`",
    "<(touch${IFS}x)",
    "{a,b}",
    "[x]",
    "*",
    "x?",
    "x@(a|b)",
    "a\\b",
    "~root",
    "caf\u{e9} au lait",
    "no\u{a0}break",
];

/// Names that are no word to any shell, whatever the script does with them: nothing, a line, a tab, and the characters that a terminal reads or that turn a line.
const FOR_NO_SHELL: &[&str] = &[
    "",
    "two\nlines",
    "tab\there",
    "back\rspace",
    "esc\u{1b}[31m",
    "bell\u{7}",
    "nul\0byte",
    "next\u{85}line",
    "csi\u{9b}1m",
    "line\u{2028}end",
    "para\u{2029}end",
];

#[test]
fn powershell_is_given_the_names_that_its_script_quotes_and_the_other_shells_are_not() {
    let plain = ["box", "me@nas:22", "a;b", "a&b", "a|b", "100%", "build-01.example.com"];
    let lines: Vec<(String, String)> = ONLY_FOR_POWERSHELL.iter().chain(&plain).map(|name| pair(name)).collect();
    let every_name: String = ONLY_FOR_POWERSHELL.iter().chain(&plain).map(|name| format!("{name}\n")).collect();
    assert_eq!(render(&lines, false, Some(Shell::PowerShell)), every_name);
    let only_plain: String = plain.iter().map(|name| format!("{name}\n")).collect();
    for shell in STRICT {
        assert_eq!(render(&lines, false, shell), only_plain, "{shell:?}");
    }
    // With the words beside each name: a name and a tab and the words, and the name is whole where it has a space in it.
    assert_eq!(render(&[pair("my box"), pair("it's")], true, Some(Shell::PowerShell)), "my box\tabout\nit's\tabout\n");
    assert_eq!(render(&[pair("my box"), pair("it's")], true, Some(Shell::Bash)), "");
}

#[test]
fn a_name_that_is_no_word_to_any_shell_is_given_to_none() {
    let mut lines: Vec<(String, String)> = FOR_NO_SHELL.iter().map(|name| pair(name)).collect();
    lines.push(pair("ok"));
    for shell in [None, Some(Shell::Zsh), Some(Shell::Bash), Some(Shell::Fish), Some(Shell::PowerShell)] {
        assert_eq!(render(&lines, true, shell), "ok\tabout\n", "{shell:?}");
        assert_eq!(render(&lines, false, shell), "ok\n", "{shell:?}");
    }
}

#[test]
fn no_more_than_two_hundred_names_are_given_to_any_shell() {
    let spaced: Vec<(String, String)> = (0..500).map(|n| pair(&format!("my box {n}"))).collect();
    assert_eq!(render(&spaced, false, Some(Shell::PowerShell)).lines().count(), 200);
    let plain: Vec<(String, String)> = (0..500).map(|n| pair(&format!("box{n}"))).collect();
    for shell in [None, Some(Shell::Zsh), Some(Shell::Bash), Some(Shell::Fish), Some(Shell::PowerShell)] {
        assert_eq!(render(&plain, false, shell).lines().count(), 200, "{shell:?}");
    }
}

#[test]
fn each_script_asks_the_helper_as_its_own_shell_and_as_no_other() {
    for shell in [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell] {
        let text = script(shell);
        let calls: Vec<&str> = text.lines().filter(|line| line.contains("completions names") && !line.trim_start().starts_with('#')).collect();
        assert_eq!(calls.len(), 1, "{shell:?}: {calls:?}");
        assert!(calls[0].contains(&format!(" --shell {} ", shell.word())), "{shell:?}: {}", calls[0]);
        assert_eq!(text.matches("--shell").count(), 1, "{shell:?}: the shell is said once");
        assert_eq!(Shell::of_word(shell.word()), Some(shell));
    }
}

#[test]
fn the_helper_takes_a_shell_that_is_one_and_refuses_the_word_that_is_not() {
    let run = |words: &[&str]| command(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    // Nothing is asked of a server or a config for any of these: the flags are read first.
    assert_eq!(run(&["names", "panes", "--shell"]), 2);
    assert_eq!(run(&["names", "panes", "--shell", "nushell"]), 2);
    assert_eq!(run(&["names", "panes", "--shell", "--described"]), 2);
    // A word that is a shell is taken, and `-h` after it says the usage and ends the line before anything is asked.
    for shell in ["zsh", "bash", "fish", "powershell", "pwsh"] {
        assert_eq!(run(&["names", "panes", "--shell", shell, "-h"]), 0, "{shell}");
    }
    assert!(USAGE.contains("[--shell SHELL]"), "{USAGE}");
}
