//! What a card says of the screen of its agent, read across all the cards at once: the word that takes a first message on the command line, which a card says in `initial_prompt_flag` and the
//! list of programs of `agents::first_words_flag` says again for the line that reads a long message from a file. The two are one fact in two places, and a table walks every card so that a
//! card that says one and not the other is a red test with its name in it.

use super::*;

/// The cards of which the two places do not say the same, each with what the card says and what `first_words_flag` says of its program. The list only shrinks: a card that is made to agree is taken
/// off it (a row that still is on it while the two agree is a red test), and no row is ever added to hide a card that was written wrong.
///
/// Devin and Antigravity are the two today. Their cards say a first message goes after the program (`devin "query"`: plain) and after `-i` (`agy -i "query"`), and the list of programs in `agents.rs`
/// has no word for either, so a long first message for them is typed whole and not read from a file.
const DISAGREE: &[(VendorId, Option<&str>, Option<&str>)] = &[(VendorId::Devin, Some(""), None), (VendorId::Antigravity, Some("-i "), None)];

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
