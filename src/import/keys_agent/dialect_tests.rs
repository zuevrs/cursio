//! The line that starts the person's own agent with the brief is typed into a shell, and is spelt for that shell: a PowerShell that was typed what sh reads closes the word at the first `'` of the brief.

use super::*;
use crate::os_shell::Dialect;

#[test]
fn a_brief_with_a_quote_in_it_is_one_word_of_the_shell_that_reads_it() {
    assert_eq!(start_line_in(Dialect::Posix, "claude", "it's").as_deref(), Some("claude 'it'\\''s'"), "sh closes the quote round it");
    assert_eq!(start_line_in(Dialect::PowerShell, "claude", "it's").as_deref(), Some("claude 'it''s'"), "PowerShell writes it twice");
    assert_eq!(start_line_in(Dialect::Cmd, "claude", "it's").as_deref(), Some("claude \"it's\""), "cmd has the double quote only");
    assert_eq!(start_line_in(Dialect::PowerShell, "opencode", "x").as_deref(), Some("opencode --prompt x"), "the flag of the card stays");
    assert_eq!(start_line("claude", "it's"), start_line_in(Dialect::Posix, "claude", "it's"), "the line of a Mac and of a Computer is sh's");
}

#[test]
fn a_brief_of_several_lines_has_no_spelling_in_powershell_or_cmd_and_nothing_is_typed() {
    for dialect in [Dialect::PowerShell, Dialect::Cmd] {
        assert_eq!(start_line_in(dialect, "claude", "two\nlines"), None, "{dialect:?}: a line break is a key to the line editor");
    }
    assert!(start_line_in(Dialect::Posix, "claude", "two\nlines").is_some(), "sh takes it");
    assert_eq!(start_line_in(Dialect::PowerShell, "hermes", "x"), None, "an agent that takes no first message has none in any shell");
}

#[test]
fn the_line_that_is_typed_is_spelt_for_the_shell_it_is_given() {
    let nowhere = Path::new("/nowhere/briefs");
    for (shell, line) in [("zsh", "claude 'it'\\''s'"), ("powershell", "claude 'it''s'"), ("pwsh.exe", "claude 'it''s'"), (r"C:\Windows\System32\cmd.exe", "claude \"it's\"")] {
        assert_eq!(line_for("claude", "it's", nowhere, 1, shell).as_deref(), Some(line), "{shell}");
    }
    assert_eq!(line_for("claude", "two\nlines", nowhere, 1, "powershell"), None, "the brief has no spelling there");
    assert!(takes_a_brief("claude"), "so the window can tell the agent's fault from the shell's");
}
