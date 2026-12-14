//! What is typed into a pane is spelt for the program that the pane runs (`typed_form_in`), not for the shell that a new pane starts with: a pane asked to run another shell (a
//! shell of the menu of a new tab, `terminal_command`) reads PowerShell's words only where it is PowerShell, and a line spelt for the wrong shell is a line that fails or means
//! something else. A pane that runs the login shell names no program and is spelt for the default shell, as it was.

use super::*;

/// What a line says for a pane that runs each program: the words that go to a folder (`Typed::enter`) and one name with a blank and a quote in it (`Typed::quote`), which is
/// where the three spellings differ most.
const SPELLED: &[(&[&str], &str, &str)] = &[
    (&["fish"], "cd x", r"'it'\''s a'"),
    (&["/opt/homebrew/bin/zsh", "-l"], "cd x", r"'it'\''s a'"),
    (&["bash"], "cd x", r"'it'\''s a'"),
    (&[r"C:\Program Files\Git\bin\bash.exe", "--login", "-i"], "cd x", r"'it'\''s a'"),
    (&["wsl.exe", "-d", "Ubuntu"], "cd x", r"'it'\''s a'"),
    (&["pwsh", "-NoLogo"], "Set-Location -LiteralPath x", "'it''s a'"),
    (&[r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"], "Set-Location -LiteralPath x", "'it''s a'"),
    (&[r"C:\Windows\System32\cmd.exe"], "cd /d x", "\"it's a\""),
];

#[test]
fn a_pane_that_runs_a_shell_is_spelt_for_that_shell_whichever_shell_a_new_pane_starts_with() {
    for (words, enters, quotes) in SPELLED {
        let program: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let form = typed_form_in(Some(&program));
        assert_eq!(form.enter("x"), *enters, "{words:?}: the line that goes to a folder");
        assert_eq!(form.quote("it's a").as_deref(), Some(*quotes), "{words:?}: a name with a blank and a quote in it");
    }
}

#[test]
fn a_pane_that_runs_no_program_of_its_own_is_spelt_for_the_shell_a_new_pane_starts_with() {
    let default = typed_form();
    let blank = vec![String::new()];
    for (what, program) in [("none", None), ("no words", Some(Vec::new())), ("a blank program", Some(blank))] {
        let form = typed_form_in(program.as_deref());
        assert_eq!(form.enter("x"), default.enter("x"), "{what}: the line that goes to a folder");
        assert_eq!(form.quote("it's a"), default.quote("it's a"), "{what}: a name with a blank and a quote in it");
    }
}
