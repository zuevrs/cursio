//! What is typed into a pane is spelt for the shell that the pane runs (`typed_form_in`), not for the shell that a new pane starts with: a pane asked to run another shell (a
//! shell of the menu of a new tab, `terminal_command`) reads PowerShell's words only where it is PowerShell, and a line spelt for the wrong shell is a line that fails or means
//! something else. A pane that runs the login shell, or a program that is no shell (an agent, an editor), is spelt for the default shell, as every pane was.

use super::*;

/// What a spelling says for the line that goes to a folder (`Typed::enter`) and for a name with a blank and a quote in it (`Typed::quote`), which is where the three spellings
/// differ most.
type Words = (&'static str, &'static str);

const POSIX_SAYS: Words = ("cd x", r"'it'\''s a'");
const POWERSHELL_SAYS: Words = ("Set-Location -LiteralPath x", "'it''s a'");
const CMD_SAYS: Words = ("cd /d x", "\"it's a\"");

/// The programs that are shells of known words, and what a line for each of them says whatever the shell of a new pane is.
const SHELLS: &[(&[&str], Words)] = &[
    (&["fish"], POSIX_SAYS),
    (&["/opt/homebrew/bin/zsh", "-l"], POSIX_SAYS),
    (&["bash"], POSIX_SAYS),
    (&[r"C:\Program Files\Git\bin\bash.exe", "--login", "-i"], POSIX_SAYS),
    (&["wsl.exe", "-d", "Ubuntu"], POSIX_SAYS),
    (&["pwsh", "-NoLogo"], POWERSHELL_SAYS),
    (&[r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"], POWERSHELL_SAYS),
    (&[r"C:\Windows\System32\cmd.exe"], CMD_SAYS),
];

/// Programs that are no shell: an agent, an editor, a login to another computer, a wrapper that starts another program. What is typed to them is no shell's words.
const NO_SHELLS: &[&[&str]] = &[&["claude"], &["codex", "resume"], &["/usr/local/bin/nvim", "notes.md"], &["ssh", "host"], &["/usr/bin/env", "FOO=1", "bash"]];

fn says(form: &dyn Typed) -> (String, Option<String>) {
    (form.enter("x"), form.quote("it's a"))
}

fn words(words: Words) -> (String, Option<String>) {
    (words.0.to_string(), Some(words.1.to_string()))
}

fn program(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Every spelling that a new pane can start with, so that what a pane runs is shown to win over each of them.
fn defaults() -> [&'static dyn Typed; 3] {
    [&Posix, &PowerShell, &Cmd]
}

#[test]
fn a_pane_that_runs_a_shell_is_spelt_for_that_shell_whichever_shell_a_new_pane_starts_with() {
    for default in defaults() {
        for (shell, expected) in SHELLS {
            let form = typed_form_or(Some(&program(shell)), default);
            assert_eq!(says(form), words(*expected), "{shell:?}, where a new pane starts with {:?}", says(default));
        }
    }
}

#[test]
fn a_pane_that_runs_no_shell_is_spelt_for_the_shell_a_new_pane_starts_with() {
    let blank = vec![String::new()];
    let mut none_of_them: Vec<(String, Option<Vec<String>>)> =
        vec![("none".to_string(), None), ("no words".to_string(), Some(Vec::new())), ("a blank program".to_string(), Some(blank))];
    none_of_them.extend(NO_SHELLS.iter().map(|each| (format!("{each:?}"), Some(program(each)))));
    for default in defaults() {
        for (what, given) in &none_of_them {
            let form = typed_form_or(given.as_deref(), default);
            assert_eq!(says(form), says(default), "{what}, where a new pane starts with {:?}", says(default));
        }
    }
}

#[test]
fn the_window_spells_for_a_pane_by_what_it_runs_and_by_the_default_shell_where_that_is_no_shell() {
    assert_eq!(says(typed_form_in(None)), says(typed_form()));
    assert_eq!(says(typed_form_in(Some(&program(&["claude"])))), says(typed_form()));
    assert_eq!(says(typed_form_in(Some(&program(&["pwsh"])))), words(POWERSHELL_SAYS));
    assert_eq!(says(typed_form_in(Some(&program(&["/bin/zsh"])))), words(POSIX_SAYS));
}
