//! The shells that the completion offers after `cursio completions `: the shell words that the command takes (`cursio completions SHELL`, the scripts there are), and no others. `powershell` came to the
//! command with its script and to this list not at all, so the shell that completes the command line did not say that the command prints one for PowerShell.

use super::*;
use crate::completions::{Shell, uninstall::SHELLS};
use std::collections::BTreeSet;

/// What the shell's completion offers after `cursio completions ` (the words, and the note that stands beside each).
fn offered() -> Vec<Candidate> {
    let nowhere = Path::new("/nonexistent-cursio-shells");
    complete_cursio(nowhere, nowhere, &["completions".to_string()], "")
}

#[test]
fn the_shells_offered_after_cursio_completions_are_the_shell_words_the_command_takes_and_no_others() {
    let taken: BTreeSet<&str> = SHELLS.iter().map(|shell| shell.word()).collect();
    assert_eq!(taken, BTreeSet::from(["zsh", "bash", "fish", "powershell"]), "a shell that has a script is a shell word of the command");
    let offered = offered();
    let said: BTreeSet<&str> = offered.iter().map(|candidate| candidate.word.as_str()).collect();
    assert_eq!(said, taken, "the shells offered after `cursio completions ` and the shells that the command takes are not the same");
    // The scripts say the same shells after `cursio completions` (its words that are shells; `install` and `uninstall` are the others).
    let verb = crate::completions::VERBS.iter().find(|verb| verb.name == "completions").expect("`completions` is a verb");
    let scripted: BTreeSet<&str> = verb.then.iter().copied().filter(|word| Shell::of_word(word).is_some()).collect();
    assert_eq!(said, scripted, "the scripts and the shell's own completion say different shells after `cursio completions`");
    // Each word is said once, and each is one that the command takes and means the shell it names.
    assert_eq!(offered.len(), taken.len(), "a word is offered twice: {:?}", offered.iter().map(|candidate| &candidate.word).collect::<Vec<_>>());
    for candidate in &offered {
        let shell = Shell::of_word(&candidate.word).unwrap_or_else(|| panic!("`cursio completions {}` is no shell that the command takes", candidate.word));
        assert_eq!(shell.word(), candidate.word, "the word is not the one that the shell is called by");
    }
}

#[test]
fn each_shell_offered_after_cursio_completions_has_a_line_of_words_in_the_shape_of_its_neighbours() {
    for candidate in offered() {
        let note = candidate.note.trim();
        assert!(note.starts_with("generate ") && note.ends_with(" completions"), "{}: {note:?}", candidate.word);
        assert!(!note.ends_with('.') && !note.contains('\n') && note.chars().next().is_some_and(char::is_lowercase), "{}: {note:?}", candidate.word);
    }
    // A word typed part of the way is completed to the shell, and `p` is PowerShell's now.
    let nowhere = Path::new("/nonexistent-cursio-shells");
    let from_p = complete_cursio(nowhere, nowhere, &["completions".to_string()], "p");
    assert_eq!(from_p.iter().map(|candidate| candidate.word.as_str()).collect::<Vec<_>>(), ["powershell"]);
}
