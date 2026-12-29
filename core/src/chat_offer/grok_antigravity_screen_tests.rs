//! The names of Grok's and Antigravity's own screens that their cards did not list at first, typed in a Thread of that agent: nine of Grok's table of commands and four of
//! Antigravity's. Each is a command of the program's own screen that a Thread has none of, and on no list of the window, so the line went to the model as a prompt and the person paid a
//! turn for words like `/queue` or `/share`. What the agent says it has under a name stays its own (`Talk::has`): Grok advertises `/goal` and Antigravity `/swarm`, which the cards list
//! as well, and so would any of the new names if a later program advertised it.

use super::screen_lists_tests::{ADVERTISED, thread_of, typed_forms};
use super::*;
use crate::vendors::VendorId;

/// The nine names of Grok's table of commands that its card did not list: what the card lists after the names of its page, in this order.
pub(super) const GROK_ADDED: [&str; 9] = ["auto-review", "connectors", "create-workflow", "density", "queue", "resume-claude", "resume-codex", "share", "transcript"];

/// The four names of Antigravity's screen that its card did not list: what the card lists after the names of its page, in this order.
pub(super) const ANTIGRAVITY_ADDED: [&str; 4] = ["automation", "generative_ui", "mcp-app-development", "off"];

/// What an agent says it has over its protocol, as the recording of a real run of it has it (`file`, under `vendors/traces`): the last list that was sent.
pub(super) fn advertised_in(file: &str) -> Vec<String> {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces").join(file);
    let trace = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    let mut names = Vec::new();
    for line in trace.lines() {
        let Ok(frame) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let update = &frame["params"]["update"];
        if update["sessionUpdate"] == "available_commands_update" {
            names = update["availableCommands"].as_array().map(|list| list.iter().filter_map(|command| command["name"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        }
    }
    names
}

/// A line that is no command of the screen, though it holds the name: it is the person's words for the agent, as for every name of every card.
fn words_that_hold(name: &str) -> [String; 2] {
    [format!("/{name}/now"), format!("turn /{name} on for me")]
}

#[test]
fn each_name_added_to_groks_card_is_said_where_the_screen_is_in_every_form_and_none_goes_to_the_model() {
    let card = VendorId::Grok.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in GROK_ADDED {
        assert!(card.screen_only.contains(&name), "/{name} is a command of Grok's screen, so its card lists it");
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of Grok's screen, and the Thread has none of it");
        }
        for text in words_that_hold(name) {
            assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} is the person's words, and holds a name only");
        }
    }
}

#[test]
fn each_name_added_to_antigravitys_card_is_said_where_the_screen_is_in_every_form_and_none_goes_to_the_model() {
    let card = VendorId::Antigravity.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in ANTIGRAVITY_ADDED {
        assert!(card.screen_only.contains(&name), "/{name} is a command of Antigravity's screen, so its card lists it");
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of Antigravity's screen, and the Thread has none of it");
        }
        for text in words_that_hold(name) {
            assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} is the person's words, and holds a name only");
        }
    }
}

#[test]
fn what_grok_says_it_has_is_its_own_and_the_recorded_list_has_none_of_the_added_names() {
    let owned = advertised_in("grok/grok_read.jsonl");
    let real: Vec<&str> = owned.iter().map(String::as_str).collect();
    assert!(real.contains(&"goal"), "{real:?}: the recording of Grok says that it has /goal");
    assert!(GROK_ADDED.iter().all(|name| !real.contains(name)), "{real:?}: a name that the program advertises is the agent's and is not listed");
    let card = VendorId::Grok.spec();
    let talk = thread_of(card, &real);
    // `goal` is a name of the card's list as well, and what the agent says it has is believed before the list is read.
    assert!(card.screen_only.contains(&"goal"));
    for text in typed_forms("goal") {
        assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} is a command that Grok says it has");
    }
    // With the whole of what it advertises said, each of the nine is still the screen's.
    for name in GROK_ADDED {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is no command that Grok advertises");
        }
    }
}

#[test]
fn what_antigravity_says_it_has_is_its_own_and_so_would_any_name_added_to_its_card_be() {
    let card = VendorId::Antigravity.spec();
    // `swarm` is a name of the card's list that the program advertises.
    assert!(card.screen_only.contains(&"swarm"));
    let talk = thread_of(card, &["swarm"]);
    for text in typed_forms("swarm") {
        assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} is a command that Antigravity says it has");
    }
    for name in ANTIGRAVITY_ADDED {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is no command that Antigravity advertises");
        }
    }
    // The rule is the card's for all of its names, the new ones with the rest: said to have, a name is the agent's.
    for (card, names) in [(VendorId::Grok.spec(), GROK_ADDED.as_slice()), (card, ANTIGRAVITY_ADDED.as_slice())] {
        for &name in names {
            let talk = thread_of(card, &[name]);
            for text in typed_forms(name) {
                assert_eq!(said(&talk, &[], &text), Said::Agent, "{}: {text:?} is a command that the agent says it has", card.display_name);
            }
        }
    }
}

#[test]
fn the_added_names_are_a_door_to_the_screen_in_the_menu_once_something_is_typed() {
    for (card, names) in [(VendorId::Grok.spec(), GROK_ADDED.as_slice()), (VendorId::Antigravity.spec(), ANTIGRAVITY_ADDED.as_slice())] {
        let talk = thread_of(card, &ADVERTISED);
        for &name in names {
            let rows = offers(&talk, &[], name, usize::MAX);
            assert!(
                rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name)),
                "{}: /{name} is a row that goes to its screen: {rows:?}",
                card.display_name
            );
        }
    }
}
