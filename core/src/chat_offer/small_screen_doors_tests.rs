//! Three small doors to an agent's own screen: pi's `/debug` and `/llama` and OpenCode's `/highlights` (`VendorSpec::screen_only` of the two cards). Typed in a Thread, pi's went to its model
//! as words, a turn that is billed, and OpenCode's ended the turn with no answer, so that the line showed as sent and nothing came back. Each is now said where the screen is. What the agent says it
//! has under a name, and a skill of that name, stay the agent's, and an agent whose card does not list the name still sends it as words. The whole lists are in `screen_lists_tests`.

use super::screen_lists_tests::{thread_of, typed_forms, ADVERTISED};
use super::*;
use crate::vendors::{VendorId, VendorSpec};

const PI_ADDED: [&str; 2] = ["debug", "llama"];
const OPENCODE_ADDED: [&str; 1] = ["highlights"];

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

/// The two cards and the names each was given.
fn added() -> [(&'static VendorSpec, &'static [&'static str]); 2] {
    [(Product::Pi.spec(), &PI_ADDED), (Product::OpenCode.spec(), &OPENCODE_ADDED)]
}

#[test]
fn a_typed_debug_or_llama_of_pi_and_highlights_of_opencode_is_said_where_the_screen_is() {
    for (card, names) in added() {
        let talk = thread_of(card, &ADVERTISED);
        for &name in names {
            assert!(card.screen_only.contains(&name), "{}: /{name} is on the card's list", card.display_name);
            for text in typed_forms(name) {
                assert_eq!(said(&talk, &[], &text), Said::Away(name), "{}: {text:?} is a command of its screen, and the Thread has none of it", card.display_name);
            }
            // The menu shows it as a door once something of it is typed.
            let rows = offers(&talk, &[], name, usize::MAX);
            assert!(rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name)), "{}: /{name} is a row of the menu: {rows:?}", card.display_name);
        }
    }
}

#[test]
fn what_the_agent_advertises_under_one_of_the_names_and_a_skill_of_it_stay_the_agents() {
    for (card, names) in added() {
        let advertising = thread_of(card, names);
        let plain = thread_of(card, &ADVERTISED);
        for &name in names {
            assert_eq!(said(&advertising, &[], &format!("/{name} now")), Said::Agent, "{}: the agent says it has /{name}", card.display_name);
            assert_eq!(said(&plain, &[skill(name)], &format!("/{name} now")), Said::Agent, "{}: a skill of the name /{name} is the person's own", card.display_name);
        }
    }
}

#[test]
fn an_agent_whose_card_does_not_list_the_name_still_sends_it_as_words() {
    // `llama` and `highlights` are on one card each; the others send them to the model as they always did.
    for product in [Product::Claude, Product::Codex, Product::Cursor, Product::Omp] {
        let talk = thread_of(product.spec(), &ADVERTISED);
        for name in ["llama", "highlights"] {
            assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "{}: /{name} is not a command of its screen", product.spec().display_name);
        }
    }
    // pi's `llama` is no OpenCode command and OpenCode's `highlights` is no pi command.
    assert_eq!(said(&thread_of(Product::OpenCode.spec(), &ADVERTISED), &[], "/llama now"), Said::Agent);
    assert_eq!(said(&thread_of(Product::Pi.spec(), &ADVERTISED), &[], "/highlights now"), Said::Agent);
}

/// The three words against every card, one row for each word: the agents whose own screens have it, as the cards list it. `/debug` is on four lists (pi's, OpenCode's, omp's and Cursor Agent's, each
/// from its own agent's screen: pi's usage page names it and its interactive mode runs it, though the table in its `slash-commands.md` does not have it), `/llama` on pi's alone (that table names it)
/// and `/highlights` on OpenCode's alone. A card that is given one of the words or loses it is a line of this table that somebody read the agent's own words for.
#[test]
fn the_three_words_are_said_where_the_screen_is_on_the_cards_of_the_agents_that_have_them_and_on_no_other_card() {
    let table: [(&str, &[VendorId]); 3] = [
        ("debug", &[VendorId::Pi, VendorId::OpenCode, VendorId::Omp, VendorId::Cursor]),
        ("llama", &[VendorId::Pi]),
        ("highlights", &[VendorId::OpenCode]),
    ];
    for (word, owners) in table {
        for card in crate::vendors::all().iter().map(|id| id.spec()) {
            let said_there = matches!(said(&thread_of(card, &ADVERTISED), &[], &format!("/{word} now")), Said::Away(name) | Said::Held(name) if name == word);
            assert_eq!(said_there, owners.contains(&card.id), "{}: /{word} is said where the screen is only on the cards of the agents that have it", card.display_name);
            assert_eq!(card.screen_only.contains(&word), said_there, "{}: /{word} is said where the screen is exactly when the card lists it", card.display_name);
        }
    }
}
