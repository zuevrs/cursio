//! What a row of a Thread takes: every row of the list takes the room of the largest variant of `Item`, so what a card carries
//! must not be the room of a said line.

use super::*;
use std::mem::size_of;

#[test]
fn a_row_does_not_take_the_room_of_a_question_card() {
    // An `Ask` carries the whole shape of its card and is boxed. Before it was, every row of every Thread was as large as the card (the next in size, a call, is
    // about half of it), which is the one thing here that a Thread of thousands of rows pays for in every row it has.
    let card = size_of::<Ask>();
    let row = size_of::<Item>();
    assert!(card > size_of::<Tool>() + 100, "the card is {card} bytes and a call {}: the box is for the one that is far larger than the rest", size_of::<Tool>());
    assert!(row < card, "a row is {row} bytes, a card {card}: the card is held through its box");
    assert!(row <= size_of::<Tool>() + 8, "a row is {row} bytes and the largest of what is left, a call, {}", size_of::<Tool>());
}

#[test]
fn a_box_is_what_a_row_holds_of_a_card_and_it_is_cloned_and_compared_as_the_card_is() {
    let card = Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which?".into(),
        details: Vec::new(),
        offers: vec!["A".into(), "B".into()],
        shape: Shape::default(),
        answer: None,
    };
    let row = Item::Ask(Box::new(card.clone()));
    assert_eq!(row.clone(), row);
    let Item::Ask(held) = &row else { panic!("an ask") };
    assert_eq!(**held, card, "the card in the box is the card");
    assert_eq!(size_of::<Box<Ask>>(), size_of::<usize>(), "and the row holds only a pointer to it");
}
