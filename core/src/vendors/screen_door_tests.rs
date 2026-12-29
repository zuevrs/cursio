//! What a card says of the screen of its agent, read across all the cards at once, so that a card that is written without a part of it is a red test with its name in it.
//!
//! Two tables walk every card. The word that takes a first message on the command line is said in `initial_prompt_flag`, and `agents::first_words_flag` (for the line that reads a long message from a
//! file) reads it from the card: the walk holds the two equal. And the door to the screen: an agent whose card has a program for its screen (`tui_binary`) goes back to a session there by words of its
//! card (`session.resume_words`, with the card a `Product`), or it is on a list that says why it does not yet.

use super::*;
use crate::sessions::Product;

/// The cards of which the two places do not say the same, each with what the card says and what `first_words_flag` says of its program. The list only shrinks: a card that is made to agree is taken
/// off it (a row that still is on it while the two agree is a red test), and no row is ever added to hide a card that was written wrong.
///
/// Mended to the new fact: `agents::first_words_flag` reads the card of the program, so no card is on the list. Devin and Antigravity were the two (their cards say a first message goes after `--`,
/// `devin -- "query"`: the real help of 3000.14.30821 says `[PATH]... [-- <PROMPT>...]`, and a bare word is a path; and after `-i`, `agy -i "query"`), and the list of programs in `agents.rs` had no word
/// for either, so a long first message for them was typed whole and not read from a file. Their rows went with the gap, and the walk below stays: it is red, with the name of the card, if the two places
/// are ever made to say two things again.
const DISAGREE: &[(VendorId, Option<&str>, Option<&str>)] = &[];

#[test]
fn the_card_and_the_list_of_programs_say_the_same_word_for_a_first_message_on_every_card_but_the_ones_listed() {
    let mut wrong = Vec::new();
    for id in VendorId::ALL {
        let spec = id.spec();
        let (card, list) = (spec.initial_prompt_flag, crate::agents::first_words_flag(spec.tui_binary));
        match DISAGREE.iter().find(|(listed, ..)| *listed == id) {
            Some(&(_, said_by_card, said_by_list)) => {
                if (card, list) != (said_by_card, said_by_list) {
                    wrong.push(format!("{}: the table says the card has {said_by_card:?} and the list {said_by_list:?}; they are {card:?} and {list:?}", spec.key));
                }
                if card == list {
                    wrong.push(format!("{}: the card and the list agree now ({card:?}); take its row off DISAGREE", spec.key));
                }
            }
            None if card != list => wrong.push(format!("{}: the card says {card:?} and `agents::first_words_flag({:?})` says {list:?}", spec.key, spec.tui_binary)),
            None => {}
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A row is a card there is, and each is once.
    for (at, (id, ..)) in DISAGREE.iter().enumerate() {
        assert!(VendorId::ALL.contains(id) && !DISAGREE[..at].iter().any(|(earlier, ..)| earlier == id), "{id:?}");
    }
}

// ---- the door of every card -------------------------------------------------------------------------------------------------------------------

/// The cards whose agent has a screen of its own and no door to it yet, each with the reason in words. The list only shrinks: a card that is given its door is taken off it (a row that is still here
/// while the card has one is a red test), and no row is added to hide a card that was written without one. A new card has a door (`session.resume_words`, and the card a `Product`, which is a list of
/// sessions that is read or asked for), or is on this list with its reason, or `every_card_with_a_screen_has_a_door_or_a_row_that_says_why_it_has_none` is red with its name.
///
/// Mended to the new fact (the door of Hermes Agent, built with the `--resume SESSION` of its own `--help` and the id that a Thread's `session/new` gives): no card is on the list today. Hermes Agent
/// was the one, with the reason that the id of a Thread's session (`local-<64 hex>`) was not known to be the id that its screen takes; what it says of itself holds `acpSessionId`,
/// `currentHermesSessionId` and `rootHermesSessionId` as one word (`_meta.hermes.sessionProvenance`), so the id of the Thread is the id to type. SEEN since on a real 0.23.2 (2026-11-21, a
/// private home): `hermes --resume local-<64 hex>` of such an id opens that conversation on its own screen, and `session/list` answers with the sessions that a protocol run began (the ones
/// that its screen began are not in that list: `hermes_sessions.rs` adds them). NOT seen: whether the id still takes `--resume` after Hermes has compressed a long conversation
/// (`sessionProvenance` also holds a `compressionDepth` and a `parentHermesSessionId`, which were 0 and none in the one `session/new` that was kept).
const NO_DOOR: &[(VendorId, &str)] = &[];

/// What is wrong with the door of a card, in a line that names it, or nothing when it is right. `program` is what its screen is run as (`tui_binary`), `product` whether its agent is one to go back to
/// (`Product::try_from`), `words` its `session.resume_words`, and `owed` the reason that `NO_DOOR` gives for it, when it has a row.
fn fault_of(key: &str, program: &str, product: bool, words: &[&str], owed: Option<&str>) -> Option<String> {
    // An agent with no program for a screen has nothing to go to.
    if program.is_empty() {
        return None;
    }
    let door = product && !words.is_empty();
    match (door, owed) {
        (true, None) => None,
        (true, Some(_)) => Some(format!("{key}: it has a door now ({}): take its row off NO_DOOR", words.join(" "))),
        (false, Some(why)) if why.trim().is_empty() => Some(format!("{key}: its row in NO_DOOR gives no reason")),
        (false, Some(_)) => None,
        (false, None) => Some(format!(
            "{key}: its screen `{program}` has no door (it is not a product that goes back to a session by the words of its card) and no row in NO_DOOR says why"
        )),
    }
}

/// What is wrong with the doors of `cards`, one line for each card that is wrong.
fn faults_of(cards: &[VendorId]) -> Vec<String> {
    cards
        .iter()
        .filter_map(|&id| {
            let spec = id.spec();
            let owed = NO_DOOR.iter().find(|(listed, _)| *listed == id).map(|(_, why)| *why);
            fault_of(spec.key, spec.tui_binary, Product::try_from(id).is_ok(), spec.session.resume_words, owed)
        })
        .collect()
}

#[test]
fn every_card_with_a_screen_has_a_door_or_a_row_that_says_why_it_has_none() {
    let wrong = faults_of(&VendorId::ALL);
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A row is a card there is, once, and the list does not grow: Hermes Agent was the one card on it when it was made (it has its door now), and a card that is written with no door is not added to it to pass.
    for (at, (id, _)) in NO_DOOR.iter().enumerate() {
        assert!(VendorId::ALL.contains(id) && !NO_DOOR[..at].iter().any(|(earlier, _)| earlier == id), "{id:?}");
    }
    // Mended to the new fact (the door of Hermes Agent): the one row that was left is gone, so the list is empty.
    assert!(NO_DOOR.is_empty(), "the list only shrinks: a card with no door is given one, and it is no row's job to excuse it");
}

#[test]
fn a_card_with_neither_a_door_nor_a_row_is_a_red_test_with_its_name_in_it() {
    // The rule, on a card that no registry has: it names the card, and says which of the two it lacks.
    let lacks = fault_of("quasar", "quasar", false, &[], None).expect("a screen with no door and no row is a fault");
    assert!(lacks.starts_with("quasar:") && lacks.contains("no door") && lacks.contains("NO_DOOR"), "{lacks}");
    // A product with no words is no door either, and neither are words on a card that is not a product.
    assert!(fault_of("quasar", "quasar", true, &[], None).is_some());
    assert!(fault_of("quasar", "quasar", false, &["quasar", "--resume"], None).is_some());
    // A door is right, and a row with a reason is right while it has none.
    assert_eq!(fault_of("quasar", "quasar", true, &["quasar", "--resume"], None), None);
    assert_eq!(fault_of("quasar", "quasar", false, &[], Some("not looked at yet")), None);
    // A row that gives no reason is a fault, and so is one that stays after the door was built.
    assert!(fault_of("quasar", "quasar", false, &[], Some("  ")).is_some_and(|line| line.starts_with("quasar:")));
    assert!(fault_of("quasar", "quasar", true, &["quasar", "--resume"], Some("not looked at yet")).is_some_and(|line| line.contains("take its row off")));
    // An agent with no program for a screen has nothing to go to.
    assert_eq!(fault_of("quasar", "", false, &[], None), None);
}

#[test]
fn the_tenth_card_is_a_test_fixture_that_is_walked_with_the_others_inside_with_tenth_and_has_a_door_of_its_own() {
    // The fixture is no card of any build: `VendorId::ALL` does not have it and no row of NO_DOOR names it. It is among the cards for the length of `with_tenth`, and the walk is made
    // again there, so that the one table is read by the card that one more agent costs (`one_card_tests`): it goes back to a session by words of its own, as every card does.
    assert!(!VendorId::ALL.contains(&VendorId::Tenth));
    assert!(NO_DOOR.iter().all(|(id, _)| *id != VendorId::Tenth));
    with_tenth(|| {
        let cards = all();
        assert!(cards.contains(&VendorId::Tenth) && cards.len() == VendorId::ALL.len() + 1, "{cards:?}");
        let wrong = faults_of(cards);
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(VendorId::Tenth.spec().session.resume_words, ["tenth-agent", "--resume"]);
    });
}
