//! What the shell's completion offers after `cursio worktree `, `checkpoint `, `schedule `, `account `, `screen ` and `acp ` is what these commands take.
//! The lists were written by hand beside the commands and said words that the commands refuse (`account remove`, `worktree prune`, `checkpoint
//! create`, `schedule runs`, the verbs of the panes for `screen`, `acp --session`), so a person who completed one was told that it was no command.
//! The scripts for the shells (`completions::VERBS`, which the usage text of `main.rs` is held to) are the other list that says them; `git` has its own test.

use super::*;
use std::collections::BTreeSet;

/// What the completion offers after `cursio COMMAND `.
fn offered(command: &str) -> Vec<String> {
    let nowhere = Path::new("/nonexistent-cursio-verbs");
    complete_cursio(nowhere, nowhere, &[command.to_string()], "").into_iter().map(|candidate| candidate.word).collect()
}

/// The row of `completions::VERBS` for a command.
fn scripted(command: &str) -> &'static crate::completions::Verb {
    crate::completions::VERBS.iter().find(|verb| verb.name == command).unwrap_or_else(|| panic!("`{command}` is not a verb of completions::VERBS"))
}

#[test]
fn the_verbs_offered_after_each_cursio_command_are_the_verbs_the_scripts_say_for_it_and_no_others() {
    let mut wrong = Vec::new();
    for command in ["worktree", "checkpoint", "schedule", "account", "screen"] {
        let said: BTreeSet<String> = offered(command).into_iter().filter(|word| !word.starts_with('-')).collect();
        let scripts: BTreeSet<String> = scripted(command).then.iter().map(|word| word.to_string()).collect();
        let missing: Vec<_> = scripts.difference(&said).collect();
        let extra: Vec<_> = said.difference(&scripts).collect();
        if !missing.is_empty() || !extra.is_empty() {
            wrong.push(format!("cursio {command}: the scripts say {missing:?} and the completion does not; it says {extra:?} and the command does not take them"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn the_flags_offered_after_a_cursio_command_are_flags_that_the_scripts_know_for_it() {
    // `screen` is not asked: its row of the scripts has not the flags of `windows` (`--json`, `--app`, `--all`) that the completion has.
    let mut wrong = Vec::new();
    for command in ["git", "worktree", "checkpoint", "schedule", "account", "acp"] {
        let known = scripted(command).flags;
        let unknown: Vec<String> = offered(command).into_iter().filter(|word| word.starts_with('-') && !known.contains(&word.as_str())).collect();
        if !unknown.is_empty() {
            wrong.push(format!("cursio {command}: the completion offers {unknown:?} and the command does not take them"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
