//! The agents that the scripts offer after `hooks` and after `mcp`, and the ones that the usage of `cursio mcp install` and `uninstall` names, are the cards that
//! have them (the cards with `hooks`, the cards with `mcp_install`), and not a list that was written out: a card that gains hooks or a door for a server is in
//! the scripts and in the usage with no edit but its own. `vendors::with_tenth` is such a card: it has both.

use super::*;
use crate::vendors::{self, VendorSpec, with_tenth};

/// The keys of the cards that `keep` says yes to, in order of the letters (the order the scripts name them in is another test's concern).
fn keys_of(keep: impl Fn(&VendorSpec) -> bool) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = vendors::all().iter().map(|vendor| vendor.spec()).filter(|spec| keep(spec)).map(|spec| spec.key).collect();
    keys.sort_unstable();
    keys
}

/// The words that bash offers for a word after the first of `cursio VERB`: the last list that the verb's part of the script gives, which is the
/// one for every word after the first.
fn bash_offers_late_for(verb: &str) -> Vec<String> {
    let text = script(Shell::Bash);
    let part = text.split(&format!("        {verb})\n")).nth(1).unwrap_or_else(|| panic!("the script of bash has no part for {verb}:\n{text}"));
    let part = part.split(";;").next().unwrap_or(part);
    let line = part.lines().rev().find(|line| line.contains("compgen -W \"")).unwrap_or_else(|| panic!("no words for {verb} in:\n{part}"));
    let list = line.split("compgen -W \"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default();
    let mut words: Vec<String> = list.split_whitespace().map(str::to_string).collect();
    words.sort_unstable();
    words
}

/// What the line of the usage that begins with `cursio mcp VERB [` names between its first brackets.
fn named_in_usage(usage: &str, verb: &str) -> Vec<String> {
    let begins = format!("cursio mcp {verb} [");
    let line = usage.lines().find(|line| line.trim_start().starts_with(&begins)).unwrap_or_else(|| panic!("no line for `mcp {verb}` in:\n{usage}"));
    let inside = line.split('[').nth(1).and_then(|rest| rest.split(']').next()).unwrap_or_default();
    let mut words: Vec<String> = inside.split('|').map(str::to_string).collect();
    words.sort_unstable();
    words
}

fn with_all(mut keys: Vec<&'static str>) -> Vec<&'static str> {
    keys.push("all");
    keys.sort_unstable();
    keys
}

#[test]
fn bash_offers_after_hooks_every_card_that_has_hooks() {
    assert_eq!(bash_offers_late_for("hooks"), keys_of(|card| card.hooks.is_some()));
    // A card that gains hooks is offered with no edit of the verb.
    with_tenth(|| {
        let offered = bash_offers_late_for("hooks");
        assert_eq!(offered, keys_of(|card| card.hooks.is_some()));
        assert!(offered.iter().any(|word| word == "tenth"), "{offered:?}");
    });
}

#[test]
fn bash_offers_after_mcp_every_card_that_has_an_mcp_door_and_all() {
    assert_eq!(bash_offers_late_for("mcp"), with_all(keys_of(|card| card.mcp_install)));
    with_tenth(|| {
        let offered = bash_offers_late_for("mcp");
        assert_eq!(offered, with_all(keys_of(|card| card.mcp_install)));
        assert!(offered.iter().any(|word| word == "tenth"), "{offered:?}");
    });
}

#[test]
fn every_script_has_the_card_that_gains_hooks_and_a_door_and_none_has_it_otherwise() {
    for shell in [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell] {
        assert!(!script(shell).contains("tenth"), "{shell:?}: the card of the test is no card of a build");
        let with = with_tenth(|| script(shell));
        assert!(with.contains("tenth"), "{shell:?}: a card that has hooks and a door is in the script");
    }
}

#[test]
fn the_usage_of_mcp_install_and_uninstall_names_the_cards_that_have_an_mcp_door_and_all() {
    for verb in ["install", "uninstall"] {
        assert_eq!(named_in_usage(&crate::mcp::usage(), verb), with_all(keys_of(|card| card.mcp_install)), "mcp {verb}");
        with_tenth(|| {
            let named = named_in_usage(&crate::mcp::usage(), verb);
            assert_eq!(named, with_all(keys_of(|card| card.mcp_install)), "mcp {verb}");
            assert!(named.iter().any(|word| word == "tenth"), "{named:?}");
        });
    }
}
