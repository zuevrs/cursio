//! The keys of a card as caps on what they press (`design58_rail_modern_look`, way A): `R` in the reply field, `E` on Seen, the numbers on the answers and `Esc` once a key
//! was pressed in the card. What a card answers to is what the line of words under the field said, `r reply \u{b7} e seen`, `1\u{2013}3 answer`, `y/n answer`, `esc close`;
//! the line is gone and each key stands on its thing. One test for the rule.

use super::*;
use crate::menu::{Kind as MenuKind, Menu};

fn card(agent: Agent, menu: Option<Menu>) -> Card {
    Card { agent, menu, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() }
}

fn menu(kind: MenuKind, options: usize) -> Menu {
    Menu { kind, question: None, options: (1..=options).map(|ix| format!("Answer {ix}")).collect(), cursor: None, more: false }
}

#[test]
fn the_keys_of_a_card_are_caps_on_what_they_press_and_esc_is_there_only_once_a_key_was_pressed() {
    use keycaps::{Answers, Caps, answer_key, caps_of};
    // A card that is done has the reply and Seen; one that works has the reply only; neither has an answer to key.
    let done = card(agent(1, Look::Done), None);
    let working = card(agent(2, Look::Working), None);
    let failed = card(agent(3, Look::Error), None);
    assert_eq!(caps_of(&done, false), Caps { reply: Some("R"), seen: Some("E"), answers: Answers::None, esc: false });
    assert_eq!(caps_of(&working, false), Caps { reply: Some("R"), seen: None, answers: Answers::None, esc: false });
    assert_eq!(caps_of(&failed, false).seen, Some("E"), "what failed is marked seen too");
    // `Esc` is the way out of a card that a key opened: a card that a pointer opened has no keys yet and does not say so.
    for card in [&done, &working, &failed] {
        assert!(caps_of(card, true).esc && !caps_of(card, false).esc);
    }
    // A card that asks for a choice keys its answers and not its reply: a list by its numbers, a question that wants a letter by `Y` and `N`.
    let list = card(agent(4, Look::Waiting), Some(menu(MenuKind::List, 3)));
    assert_eq!(caps_of(&list, false), Caps { reply: None, seen: None, answers: Answers::Numbers(3), esc: false });
    assert_eq!((0..4).map(|ix| answer_key(Answers::Numbers(3), ix)).collect::<Vec<_>>(), [Some("1".into()), Some("2".into()), Some("3".into()), None]);
    let letters = card(agent(5, Look::Waiting), Some(menu(MenuKind::YesNo, 2)));
    assert_eq!(caps_of(&letters, false).answers, Answers::YesNo);
    assert_eq!((answer_key(Answers::YesNo, 0), answer_key(Answers::YesNo, 1)), (Some("Y".into()), Some("N".into())));
    // Only nine digits are keys: a longer list keys its first nine.
    let long = card(agent(6, Look::Waiting), Some(menu(MenuKind::List, 12)));
    assert_eq!(caps_of(&long, false).answers, Answers::Numbers(9));
    assert_eq!(answer_key(Answers::Numbers(9), 8), Some("9".into()));
    assert_eq!(answer_key(Answers::Numbers(9), 9), None);
    // A prompt for words has the reply (the field takes them) and the one way back.
    let prompt = card(agent(7, Look::Waiting), Some(menu(MenuKind::Text, 1)));
    assert_eq!(caps_of(&prompt, false), Caps { reply: Some("R"), seen: None, answers: Answers::Numbers(1), esc: false });
    // What a Thread offers is numbered as a list is; where the question takes words as well, the key of the field is there too.
    let offered = card(agent(8, Look::Waiting), Some(menu(MenuKind::Offered, 2)));
    assert_eq!(caps_of(&offered, false), Caps { reply: None, seen: None, answers: Answers::Numbers(2), esc: false });
    let or_words = card(agent(9, Look::Waiting), Some(menu(MenuKind::OfferedOrWords, 2)));
    assert_eq!(caps_of(&or_words, false), Caps { reply: Some("R"), seen: None, answers: Answers::Numbers(2), esc: false });
}
