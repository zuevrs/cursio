//! What the completion of a command line in a pane offers after `cursio` on Windows. A verb that Windows refuses (`win_help::runs`) is not offered, and none of its words is offered after it: it is completed as a word
//! that is no verb is, with a path where there is one. Every other verb is as it was. The system is a value (`complete_cursio_on`), since a test is never run as Windows (`win_help::here`).

use super::*;

fn nowhere() -> &'static Path {
    Path::new("/nonexistent-cursio-windows-verbs")
}

/// What is offered after `cursio ` when the word that is begun is `word`.
fn verbs_offered(windows: bool, word: &str) -> Vec<String> {
    complete_cursio_on(windows, nowhere(), nowhere(), &[], word).into_iter().map(|candidate| candidate.word).collect()
}

/// What is offered after `cursio COMMAND `.
fn words_after(windows: bool, command: &str) -> Vec<String> {
    complete_cursio_on(windows, nowhere(), nowhere(), &[command.to_string()], "").into_iter().map(|candidate| candidate.word).collect()
}

#[test]
fn a_verb_that_windows_refuses_is_not_offered_after_cursio_there_and_is_offered_elsewhere() {
    let on_windows = verbs_offered(true, "");
    let elsewhere = verbs_offered(false, "");
    assert_eq!(elsewhere.len(), CURSIO_SUBCOMMANDS.len());
    let mut refused = 0;
    for (name, _) in CURSIO_SUBCOMMANDS {
        assert!(elsewhere.iter().any(|word| word == name), "`{name}` is not offered");
        let runs = crate::win_help::runs(name, true);
        assert_eq!(on_windows.iter().any(|word| word == name), runs, "`{name}` on Windows");
        refused += usize::from(!runs);
    }
    assert!(refused >= 1 && !on_windows.iter().any(|word| word == "screen"), "`screen` is offered on Windows");
    assert_eq!(on_windows.len() + refused, elsewhere.len());
    // A word that is begun is completed among what stays.
    assert!(!verbs_offered(true, "s").iter().any(|word| word == "screen"));
    assert!(verbs_offered(true, "s").iter().any(|word| word == "sessions") && verbs_offered(false, "s").iter().any(|word| word == "screen"));
    assert!(verbs_offered(true, "scr").is_empty() && !verbs_offered(false, "scr").is_empty());
}

#[test]
fn nothing_of_a_refused_verb_is_offered_after_it_on_windows_and_the_other_verbs_are_as_they_were() {
    assert!(words_after(false, "screen").iter().any(|word| word == "windows"), "the other systems offer the words of `cursio screen`");
    let said = words_after(true, "screen");
    assert!(said.is_empty(), "Windows offers {said:?} after `cursio screen`");
    for command in ["git", "worktree", "checkpoint", "schedule", "account", "acp", "completions"] {
        let elsewhere = words_after(false, command);
        assert!(!elsewhere.is_empty(), "`cursio {command}` offers nothing");
        assert_eq!(words_after(true, command), elsewhere, "`cursio {command}` is not what it was on Windows");
    }
}
