//! Tests only: the line that `cursio hooks` says when it is given a word that it has nothing for. It names the agents whose cards have hooks, and it reads them from the registry, so a
//! card that is added is named with no line of its own.

use super::*;

/// The words of the line, which is `usage: cursio hooks [a|b|c]`.
fn words(line: &str) -> Vec<&str> {
    line.strip_prefix("usage: cursio hooks [").and_then(|rest| rest.strip_suffix(']')).unwrap_or_else(|| panic!("not the usage line: {line:?}")).split('|').collect()
}

#[test]
fn the_usage_line_names_every_agent_whose_card_has_hooks_and_no_other_word() {
    let line = hooks_usage();
    let named = words(&line);
    for &vendor in crate::vendors::all() {
        let card = vendor.spec();
        assert_eq!(named.contains(&card.key), card.hooks.is_some(), "{}: its card {} hooks, and the line is {line:?}", card.key, if card.hooks.is_some() { "has" } else { "has no" });
    }
    for word in &named {
        assert!(card_named(word).is_some_and(|card| card.hooks.is_some()), "{word} is no card that has hooks: {line:?}");
    }
    let mut once = named.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), named.len(), "a word twice: {line:?}");
}

#[test]
fn the_agents_that_were_first_keep_their_places_in_the_line_and_a_card_that_is_added_comes_after_them() {
    let line = hooks_usage();
    assert!(line.starts_with("usage: cursio hooks [claude|codex|gemini|cursor|grok|pi|opencode|dsh"), "{line}");
    // The card of the tests is one more card that has hooks: it is named, at the end, without a line of the usage naming it.
    crate::vendors::with_tenth(|| {
        let line = hooks_usage();
        let tenth = crate::vendors::VendorId::Tenth.spec().key;
        assert_eq!(words(&line).last(), Some(&tenth), "{line}");
        assert!(line.starts_with("usage: cursio hooks [claude|codex|gemini|cursor|grok|pi|opencode|dsh"), "{line}");
    });
    assert!(!words(&hooks_usage()).contains(&crate::vendors::VendorId::Tenth.spec().key), "the card of the tests is named only where it is a card");
}
