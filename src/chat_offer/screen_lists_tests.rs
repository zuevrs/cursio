//! The commands that only an agent's own screen has, as its card lists them (`VendorSpec::screen_only`), typed in a Thread of that agent. The agent's program draws a screen for
//! each of them and a Thread has none, so a line that begins with one is no words for the model: the Thread says where the screen is, and the line leaves the field as a sent
//! one does (omp's keeps its words there, since nothing was done with them). What the agent says it has under a name, and a skill of that name, stay the agent's.

use super::*;
use crate::vendors::{VendorId, VendorSpec};

/// What a stand-in agent says it has: none of it is a name on any card's list (a test that needs an advertised name of a list says so).
const ADVERTISED: [&str; 2] = ["review", "pr-comments"];

/// A Thread of the agent of `card`, ready, with one message that the agent has taken and `advertised` as the commands it says it has. The screen is there wherever the
/// machine is, which is the stand-in's fact (the tests of the menu say it the same way), so that no test reads the home of whoever runs it.
fn thread_of(card: &VendorSpec, advertised: &[&str]) -> Talk {
    Talk {
        who: card.display_name.into(),
        ready: true,
        settings: Vec::new(),
        commands: advertised.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect(),
        last_user: Some(1),
        working: false,
        screen: true,
        git: false,
    }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

fn cards() -> Vec<&'static VendorSpec> {
    crate::vendors::all().iter().map(|id| id.spec()).collect()
}

/// The cards that list commands of their agent's own screen.
fn cards_with_a_list() -> Vec<&'static VendorSpec> {
    cards().into_iter().filter(|card| !card.screen_only.is_empty()).collect()
}

/// A name as a person types it in a Thread: alone, with words after it, and in capitals.
fn typed_forms(name: &str) -> [String; 3] {
    [format!("/{name}"), format!("/{name} what is this"), format!("/{}", name.to_uppercase())]
}

/// What a name of the card's list is when it is typed: omp keeps the words in the field, every other agent's is said where it is.
fn answer(card: &VendorSpec, name: &'static str) -> Said {
    if card.id == VendorId::Omp { Said::Held(name) } else { Said::Away(name) }
}

#[test]
fn no_name_that_a_card_lists_is_said_to_its_agent_as_words() {
    let cards = cards_with_a_list();
    assert!(!cards.is_empty(), "omp's card lists its screen's commands at the least");
    for card in cards {
        let talk = thread_of(card, &ADVERTISED);
        for name in card.screen_only {
            for text in typed_forms(name) {
                assert_eq!(said(&talk, &[], &text), answer(card, name), "{}: {text:?} is a command of its screen, and the Thread has none of it", card.display_name);
            }
        }
    }
}

#[test]
fn a_card_lists_a_name_once_and_never_one_that_is_answered_before_its_list_is_read() {
    for card in cards() {
        // A list that no Thread reads is a fault: the Thread reads the list of the agent that Cursio knows, and Grok is a vendor with no screen and none.
        assert!(card.screen_only.is_empty() || Product::named(card.display_name).is_some(), "{}: a list that no Thread reads", card.display_name);
        for (at, name) in card.screen_only.iter().enumerate() {
            let who = card.display_name;
            assert!(!name.is_empty() && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-'), "{who}: /{name} is spelled as a screen spells it: lower case, no slash");
            assert!(!card.screen_only[..at].contains(name), "{who}: /{name} is listed twice");
            assert!(!TERMINAL_ONLY.contains(name), "{who}: /{name} is on the common list already, which every agent has");
            // The window's own command of the name is answered first (`said`), so a name that the window runs would never be read from the list: only `/compact`, which the
            // window leaves to the agent, is looked up on the card.
            assert!(Builtin::named(name).is_none_or(Builtin::is_said), "{who}: /{name} is a command of the window's own");
        }
    }
    assert!(VendorId::Grok.spec().screen_only.is_empty(), "Grok has no screen to go to");
}

#[test]
fn what_an_agent_advertises_under_a_name_of_its_card_is_still_the_agents() {
    for card in cards_with_a_list() {
        let names = card.screen_only;
        let advertising = thread_of(card, names);
        let plain = thread_of(card, &[]);
        for name in names {
            let text = format!("/{name} now");
            assert_eq!(said(&advertising, &[], &text), Said::Agent, "{}: the agent says it has /{name}", card.display_name);
            assert_eq!(said(&plain, &[skill(name)], &text), Said::Agent, "{}: a skill of the name /{name} is the person's own", card.display_name);
            let rows = offers(&advertising, &[], name, usize::MAX);
            assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == *name)), "{}: no second row for /{name}: {rows:?}", card.display_name);
        }
    }
}

#[test]
fn a_name_of_a_card_is_a_door_to_its_screen_once_something_is_typed_and_never_in_a_bare_slash() {
    for card in cards_with_a_list() {
        let talk = thread_of(card, &ADVERTISED);
        assert!(offers(&talk, &[], "", usize::MAX).iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "{}: a bare slash lists none of them", card.display_name);
        for name in card.screen_only {
            let rows = offers(&talk, &[], name, usize::MAX);
            let door = door_of(&talk);
            assert!(
                rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == *name && away.terminal && away.door == door)),
                "{}: /{name} is a row that goes to its screen: {rows:?}",
                card.display_name
            );
        }
    }
}

#[test]
fn a_name_on_one_agents_card_is_no_other_agents_screen_command() {
    for card in cards_with_a_list() {
        for other in cards().into_iter().filter(|other| other.id != card.id) {
            let talk = thread_of(other, &ADVERTISED);
            // A name that the other agent's own card lists, the common list has, or omp's own windows answer is answered there; the rest is words for its model.
            let theirs = card.screen_only.iter().filter(|name| !other.screen_only.contains(name) && !TERMINAL_ONLY.contains(name) && Sheet::named(&talk, name).is_none());
            for name in theirs {
                assert_eq!(said(&talk, &[], &format!("/{name} x")), Said::Agent, "{}: /{name} is on the card of {}, not on this one", other.display_name, card.display_name);
            }
        }
    }
}
