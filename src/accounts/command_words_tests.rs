//! What `cursio account` says of what was typed: the verbs that it names are the ones that it takes, a profile that is not there is told so
//! (and is not made by the asking), and an `auto-rotate` that is asked of every agent does not hide the agents that have a word of their own.

use super::*;
use crate::atomic_file::kit;

/// `cursio account ...` as a person types it, in a folder of the test's own.
fn typed(base: &Path, words: &[&str]) -> Result<String, String> {
    let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    run_in(&args, base, 200)
}

/// The verbs that the first line of the usage names between `[` and `]`.
fn verbs_of_the_usage() -> Vec<String> {
    let first = USAGE.lines().find(|line| line.starts_with("usage: cursio account")).unwrap_or_default();
    let list = first.split('[').nth(1).and_then(|rest| rest.split(']').next()).unwrap_or_default();
    list.split('|').map(str::to_string).collect()
}

#[test]
fn every_verb_that_the_usage_names_is_taken_by_the_command_and_told_to_a_word_that_is_none() {
    let base = kit::folder("accounts-words-verbs");
    let verbs = verbs_of_the_usage();
    assert!(verbs.len() >= 6, "the usage names the verbs on its first line: {verbs:?}");
    let told = typed(&base, &["frobnicate"]).unwrap_err();
    let told = told.lines().next().unwrap_or_default();
    for verb in &verbs {
        assert!(told.contains(verb.as_str()), "`{verb}` is in the usage and not in what a wrong word is told: {told}");
        assert!(USAGE.contains(&format!("cursio account {verb}")), "`{verb}` has a line of its own in the usage");
        let said = typed(&base, &[verb.as_str()]).err().unwrap_or_default();
        assert!(!said.contains("is not an account command"), "`{verb}` is named by the usage and the command does not take it: {said}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_profile_that_the_agent_does_not_have_is_told_and_is_not_said_to_be_no_profiles_at_all() {
    let base = kit::folder("accounts-words-status");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    for words in [&["status", "claude", "wrok"][..], &["status", "claude", "wrok", "--json"][..]] {
        let said = typed(&base, words).unwrap_err();
        assert!(said.starts_with("profile `wrok` does not exist for Claude Code"), "{words:?}: {said}");
        assert!(said.contains("cursio account list claude"), "and where the ones that do are listed: {said}");
    }
    assert!(typed(&base, &["status", "claude", "work"]).unwrap().contains("work"), "the profile that is there is shown as it was");
    // An agent with no profile at all has nothing to be told wrong: the words are the old ones.
    assert_eq!(typed(&base, &["status", "codex", "work"]).unwrap(), "no account profiles for codex\n");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn rotating_a_profile_that_is_not_there_says_so_and_makes_no_profile_of_it() {
    let base = kit::folder("accounts-words-rotate");
    for profile in ["work", "team", "spare"] {
        add_in(&base, Product::Claude, profile, 100).unwrap();
    }
    let said = typed(&base, &["rotate", "claude", "wrok"]).unwrap_err();
    assert!(said.starts_with("profile `wrok` does not exist for Claude Code"), "{said}");
    let names: Vec<String> = list_in(&base, Some(Product::Claude), 201).into_iter().map(|info| info.profile).collect();
    assert!(!names.iter().any(|name| name == "wrok"), "a typo made a profile of Claude Code: {names:?}");
    assert_eq!(names.len(), 3, "{names:?}");
    // The profile that is there is rotated away from, as it was, and so is the active one when no name is given.
    let rotated = typed(&base, &["rotate", "claude", "work"]).unwrap();
    assert!(rotated.starts_with("rotated "), "{rotated}");
    let again = typed(&base, &["rotate", "claude"]).unwrap();
    assert!(again.starts_with("rotated "), "no name is the active profile: {again}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn auto_rotate_for_every_agent_says_the_agents_that_have_their_own_setting_and_one_line_where_none_has() {
    let base = kit::folder("accounts-words-auto");
    assert_eq!(typed(&base, &["auto-rotate", "on", "claude"]).unwrap(), "auto-rotate: on\n");
    // Off for every agent: Claude Code has a setting of its own, which is still on, and the words say it.
    let said = typed(&base, &["auto-rotate", "off"]).unwrap();
    assert!(said.starts_with("auto-rotate: off\n"), "{said}");
    assert!(said.contains("claude: on (its own setting)"), "an off that is not the last word for Claude Code: {said}");
    assert_eq!(said.lines().count(), 2, "and no other agent is named: {said}");
    assert_eq!(typed(&base, &["auto-rotate", "status"]).unwrap(), said, "the same where it is only asked");
    // One agent says its own value, whatever the one for every agent is.
    assert_eq!(typed(&base, &["auto-rotate", "status", "claude"]).unwrap(), "auto-rotate: on\n");
    assert_eq!(typed(&base, &["auto-rotate", "status", "codex"]).unwrap(), "auto-rotate: off\n");
    // Where no agent has a setting of its own the words are the one line that they always were.
    let plain = kit::folder("accounts-words-auto-plain");
    assert_eq!(typed(&plain, &["auto-rotate", "on"]).unwrap(), "auto-rotate: on\n");
    assert_eq!(typed(&plain, &["auto-rotate", "status"]).unwrap(), "auto-rotate: on\n");
    assert_eq!(typed(&plain, &["auto-rotate"]).unwrap(), "auto-rotate: on\n");
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&plain);
}

#[test]
fn a_word_more_than_rotate_and_auto_rotate_take_is_refused_before_anything_is_changed() {
    let base = kit::folder("accounts-words-surplus");
    for profile in ["work", "team"] {
        add_in(&base, Product::Claude, profile, 100).unwrap();
    }
    let listed = typed(&base, &["list", "claude"]).unwrap();
    let rotating = typed(&base, &["auto-rotate", "status", "claude"]).unwrap();
    let said = typed(&base, &["rotate", "claude", "work", "extra"]).unwrap_err();
    assert!(said.starts_with("too many words for `cursio account rotate`"), "{said}");
    let said = typed(&base, &["auto-rotate", "off", "claude", "extra"]).unwrap_err();
    assert!(said.starts_with("too many words for `cursio account auto-rotate`"), "{said}");
    assert_eq!(typed(&base, &["list", "claude"]).unwrap(), listed, "nothing was rotated");
    assert_eq!(typed(&base, &["auto-rotate", "status", "claude"]).unwrap(), rotating, "nothing was switched");
    let _ = std::fs::remove_dir_all(&base);
}
