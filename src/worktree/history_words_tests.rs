//! The words of the passes that clean Worktrees away (b4889): the line at the foot of the window is in the window's language all through, also where the reason came from the pass that cleans
//! the Worktrees of merged Tasks, and the line that goes into the history file is English whatever the window speaks (it is a record for a person who reads the file and for the tools that search it).

use super::*;
use crate::i18n::{Lang, forced};

/// Whether a text has a letter of the Cyrillic alphabet in it.
fn cyrillic(text: &str) -> bool {
    text.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter))
}

fn idle_outcome(why: idle::Why) -> idle::Outcome {
    idle::Outcome {
        project: PathBuf::from("/p"),
        folder: PathBuf::from("/p/.cursio/wt/fix"),
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        days_idle: 9,
        what: idle::What::Stays(why),
    }
}

/// Every reason that an idle Worktree can stay for, with a git refusal in its own words.
fn every_idle_reason() -> Vec<idle::Why> {
    vec![
        idle::Why::Locked,
        idle::Why::Open,
        idle::Why::Changed(1),
        idle::Why::Changed(3),
        idle::Why::OnlyHere(1),
        idle::Why::OnlyHere(4),
        idle::Why::Unread,
        idle::Why::Git("git did not answer in 20 s: try again".to_string()),
        idle::Why::Refused("a program holds a file in it".to_string()),
        idle::Why::Ignored(1),
        idle::Why::Ignored(3),
    ]
}

#[test]
fn what_the_removal_of_a_merged_task_found_is_the_same_reason_here_and_only_a_refusal_of_git_keeps_git_s_words() {
    for (found, said) in [
        (clean::Why::Unread, idle::Why::Unread),
        (clean::Why::Locked, idle::Why::Locked),
        (clean::Why::Open, idle::Why::Open),
        (clean::Why::Changed(3), idle::Why::Changed(3)),
        (clean::Why::Ignored(2), idle::Why::Ignored(2)),
        (clean::Why::Git("a program holds a file in it".to_string()), idle::Why::Refused("a program holds a file in it".to_string())),
    ] {
        assert_eq!(idle::from_clean(found.clone()), said, "{found:?}");
        assert_eq!(found.key(), said.key(), "the history file keeps one word for a reason, whichever pass found it");
    }
    // What `remove` of this pass never says (it is the word of a merged pull request) is kept in the words that `clean` has for it, and still keeps the one word of git's.
    let after = clean::Why::AfterTheMerge(Some(2));
    assert_eq!(idle::from_clean(after.clone()), idle::Why::Git(after.says()));
}

#[test]
fn the_line_of_an_idle_worktree_that_git_would_not_take_away_is_in_the_window_s_words_all_through() {
    let one = idle_outcome(idle::Why::Refused("a program holds a file in it".to_string()));
    let english = {
        let _speaking = forced::speak(Lang::En);
        idle::line_for(std::slice::from_ref(&one)).expect("a line")
    };
    assert_eq!(english, "The idle Worktree of fix stays: git would not take it away: a program holds a file in it.");
    let russian = {
        let _speaking = forced::speak(Lang::Ru);
        idle::line_for(std::slice::from_ref(&one)).expect("a line")
    };
    assert!(cyrillic(&russian), "{russian}");
    assert!(!russian.contains("git would not take it away") && !russian.contains("stays"), "an English sentence of ours stands in a Russian line: {russian}");
    assert!(russian.contains("a program holds a file in it"), "git's own words are told as they are: {russian}");
}

#[test]
fn the_words_that_go_into_the_history_file_are_english_in_a_window_of_any_language() {
    for why in every_idle_reason() {
        let one = idle_outcome(why.clone());
        let english = {
            let _speaking = forced::speak(Lang::En);
            (idle::words_of(&one), why.says(), why.says_in_english())
        };
        let russian = {
            let _speaking = forced::speak(Lang::Ru);
            (idle::words_of(&one), why.says_in_english())
        };
        assert_eq!(english.1, english.2, "{why:?}: the English twin says what the window says in English");
        assert_eq!(english.0, russian.0, "{why:?}: the history does not follow the window's language");
        assert!(!cyrillic(&russian.0) && russian.0 == format!("The idle Worktree of fix stays: {}. Nobody has used it for 9 days.", english.2), "{why:?}: {}", russian.0);
    }
    // The pass of the merged Tasks has said its own reason in English from the first; the one that was in the window's words (`Unread`) is English there now.
    let merged = clean::Outcome {
        project: PathBuf::from("/p"),
        folder: PathBuf::from("/p/.cursio/wt/fix"),
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        number: 7,
        days_ago: 3,
        what: clean::What::Stays(clean::Why::Unread),
    };
    let _speaking = forced::speak(Lang::Ru);
    let words = clean::words_of(&merged);
    assert!(!cyrillic(&words) && words.contains("stays: its changes could not be checked."), "{words}");
}

#[test]
fn the_words_of_a_worktree_that_a_cap_took_are_english_in_the_history_file_and_the_window_s_in_its_line() {
    let caps = cap::Caps { count: 5, gb: 20 };
    for (cap, bytes) in [(cap::Cap::Count, None), (cap::Cap::Size, Some(3 * 1024 * 1024 * 1024)), (cap::Cap::Size, None)] {
        let taken = cap::Taken {
            project: PathBuf::from("/work/app"),
            folder: PathBuf::from("/work/app/.cursio/wt/fix"),
            name: "fix".to_string(),
            branch: "cursio/fix".to_string(),
            branch_kept: true,
            cap,
            bytes,
        };
        let english = {
            let _speaking = forced::speak(Lang::En);
            (cap::words_of(&taken, caps), cap::line_for(std::slice::from_ref(&taken), caps).expect("a line"))
        };
        let russian = {
            let _speaking = forced::speak(Lang::Ru);
            (cap::words_of(&taken, caps), cap::line_for(std::slice::from_ref(&taken), caps).expect("a line"))
        };
        assert_eq!(english.0, russian.0, "{cap:?}: the history does not follow the window's language");
        assert!(!cyrillic(&russian.0), "{}", russian.0);
        assert!(cyrillic(&russian.1) && russian.1 != english.1, "{cap:?}: the window's line is in the window's words: {}", russian.1);
        // Whatever the reason, the history says the same reason as the line says it in English.
        let reason = english.1.strip_prefix("Cleaned the Worktree of fix: ").and_then(|rest| rest.strip_suffix(" The branch is kept.")).expect("the line's frame");
        assert_eq!(russian.0, format!("The Worktree of fix was cleaned away: {reason} The branch cursio/fix is kept with its commits."), "{cap:?}");
    }
}
