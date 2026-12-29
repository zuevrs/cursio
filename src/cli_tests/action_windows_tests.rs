//! `cursio actions` on Windows. The verbs that Windows refuses (`doctor::windows::NOT_YET`) are not listed, and the tools of the screen are not listed either, since each of them is `cursio screen` run for an agent.
//! What is listed is what the help of Windows names (`help_as(true, ..)`, which leaves those verbs out), so the three places where a person or a program reads what Cursio can do (`--help`, the completions of the shells,
//! `cursio actions`) say the same. The system is a value (`verbs_on`, `list_json_on`, `list_text_on`), since a test is never run as Windows (`win_help::here`); what any other system lists is held to what it listed.

use crate::action_list::*;
use serde_json::Value;
use std::collections::BTreeSet;

/// The verbs that Windows refuses.
fn refused() -> Vec<&'static str> {
    crate::doctor::windows::NOT_YET.iter().filter_map(|row| row.verb).collect()
}

/// The verbs that a help names: the word after `cursio` at the start of an entry (`action_list_tests` reads the help of this system the same way).
fn named_by(help: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in help.lines() {
        let Some(named) = line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")) else { continue };
        let word = named.split_whitespace().next().unwrap_or_default();
        if word.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '-') {
            names.insert(word.to_string());
        }
    }
    names
}

/// The names of `key` (`verbs` or `tools`) in the list that `cursio actions --json` prints, in its order.
fn names(list: &Value, key: &str) -> Vec<String> {
    list[key].as_array().expect("an array").iter().map(|item| item["name"].as_str().expect("a name").to_string()).collect()
}

#[test]
fn the_verbs_of_windows_are_the_ones_its_help_names_and_the_refused_ones_are_in_neither() {
    super::register_verbs();
    let refused = refused();
    for verb in ["screen", "rail", "--voice"] {
        assert!(refused.contains(&verb), "`cursio {verb}` is not refused on Windows any more: {refused:?}");
    }
    let on_windows: BTreeSet<String> = verbs_on(true).iter().map(|verb| verb.name.to_string()).collect();
    let helped = named_by(&crate::help_as(true, "the file of the settings"));
    assert!(helped.len() >= 40, "the scan of the help found only {helped:?}");
    assert_eq!(on_windows, helped, "`cursio actions` and `cursio --help` of Windows name different verbs");
    // A person reads the other systems' help with all of them in it, and the list of them is what it was.
    let elsewhere: BTreeSet<String> = verbs_on(false).iter().map(|verb| verb.name.to_string()).collect();
    assert_eq!(elsewhere, named_by(&crate::help_as(false, "")));
    for verb in refused {
        assert!(!on_windows.contains(verb) && !helped.contains(verb), "Windows names `{verb}`");
        assert!(elsewhere.contains(verb), "the other systems lost `{verb}`");
    }
}

#[test]
fn what_is_offered_on_windows_is_what_its_dispatcher_does_not_refuse() {
    super::register_verbs();
    for verb in crate::completions::VERBS {
        assert_eq!(crate::win_help::runs(verb.name, true), !crate::windows_not_yet(verb.name), "`{}`: what is offered and what is refused are not one list", verb.name);
        assert!(crate::win_help::runs(verb.name, false), "`{}` is offered where nothing is refused", verb.name);
    }
    for verb in verbs_on(true) {
        assert!(!crate::windows_not_yet(verb.name), "`cursio actions` of Windows lists `{}`, which ends with `{}`", verb.name, crate::windows_refusal(verb.name));
    }
}

#[test]
fn a_verb_that_windows_keeps_is_listed_as_it_was_with_the_computers_it_takes() {
    super::register_verbs();
    let elsewhere = verbs_on(false);
    let on_windows = verbs_on(true);
    assert_eq!(on_windows.len() + refused().len(), elsewhere.len());
    for verb in &on_windows {
        assert_eq!(Some(verb), elsewhere.iter().find(|row| row.name == verb.name), "`{}` is not listed as it was", verb.name);
    }
    for name in ["git", "hooks", "doctor", "worktree", "sessions", "project"] {
        let verb = on_windows.iter().find(|verb| verb.name == name).unwrap_or_else(|| panic!("Windows has no verb `{name}` in its list"));
        assert!(verb.machine, "`{name}` takes a computer");
    }
}

#[test]
fn the_json_and_the_text_of_windows_have_no_screen_verb_and_no_screen_tool_and_the_rest() {
    super::register_verbs();
    let (on_windows, elsewhere) = (list_json_on(true), list_json_on(false));
    assert_eq!(elsewhere, list_json(), "a test is run as a Mac is");
    let (verbs, tools) = (names(&on_windows, "verbs"), names(&on_windows, "tools"));
    let mac_verbs = names(&elsewhere, "verbs");
    let mac_tools = names(&elsewhere, "tools");
    let screen: Vec<&String> = mac_tools.iter().filter(|name| name.starts_with("screen_")).collect();
    assert!(screen.len() >= 3, "the other systems list the screen's tools: {screen:?}");
    // Each list is the other system's, less what Windows lacks, in the order that it had.
    let kept_verbs: Vec<String> = mac_verbs.iter().filter(|name| !refused().contains(&name.as_str())).cloned().collect();
    let kept_tools: Vec<String> = mac_tools.iter().filter(|name| !name.starts_with("screen_")).cloned().collect();
    assert_eq!(verbs, kept_verbs);
    assert_eq!(tools, kept_tools);
    for tool in on_windows["tools"].as_array().expect("tools") {
        assert_ne!(tool["group"], "screen", "{tool}");
    }
    // What a person reads is one line for each, and none for what Windows lacks.
    let text = list_text_on(true);
    assert_eq!(list_text_on(false), list_text());
    let first_words: Vec<&str> = text.lines().filter_map(|line| line.split_whitespace().next()).collect();
    for name in refused() {
        assert!(!first_words.contains(&name), "`cursio actions` of Windows has a line for `{name}`");
    }
    assert!(!first_words.iter().any(|word| word.starts_with("screen_")), "`cursio actions` of Windows has a line for a tool of the screen");
    assert!(list_text_on(false).lines().any(|line| line.trim_start().starts_with("screen ")));
    assert!(first_words.contains(&"pane_list") && first_words.contains(&"git_status"), "the tools that Windows has are listed");
}
