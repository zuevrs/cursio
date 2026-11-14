//! A list that an agent makes as long as it likes, in the card that asks: the card holds `MOST_ROWS` rows and no more (every row is an element that
//! is built, laid out and painted in each frame, and a message of ten megabytes holds a hundred thousand of them), the rows that it holds are the first
//! of the offers, each answers with the offer it stands for, and the card is made in the time that a card of three choices is.

use super::*;
use crate::chat::{Ask, AskKind, Shape};
use crate::testkit::mutate::within;

fn ask_of(what: AskKind, offers: usize, shape: Shape) -> Ask {
    Ask { id: 21, what, title: "Which one?".into(), details: Vec::new(), offers: (0..offers).map(|at| format!("Choice {at}")).collect(), shape, answer: None }
}

fn holds_the_first_of_them(spec: &Spec) {
    assert_eq!(spec.rows.len(), MOST_ROWS, "a card of a hundred thousand offers holds as many rows as the bound lets it");
    for (at, row) in spec.rows.iter().enumerate() {
        assert_eq!((row.offer, row.label.as_str()), (at, format!("Choice {at}").as_str()), "the rows are the first offers, each with its own place");
    }
}

#[test]
fn a_question_of_a_hundred_thousand_choices_holds_the_first_of_them_and_the_line_for_words_of_ones_own() {
    let shape = Shape { free: Some("Something else".into()), ..Shape::default() };
    let spec = within("a question card of a hundred thousand choices", 1, || spec_of(&ask_of(AskKind::Question, 100_000, shape), "other", None, None));
    holds_the_first_of_them(&spec);
    assert_eq!(spec.other_row(), Some(MOST_ROWS), "the line for words of one's own stands after the last row that is held");
    assert_eq!(spec.reach(), MOST_ROWS + 1);
}

#[test]
fn a_permission_that_the_card_cannot_tell_as_buttons_is_a_list_of_the_first_of_its_offers() {
    let shape = Shape { ways: vec!["other".to_string(); 100_000], ..Shape::default() };
    let spec = within("a permission card of a hundred thousand offers", 1, || spec_of(&ask_of(AskKind::Permission, 100_000, shape), "execute", None, None));
    assert!(spec.permission_list, "no offer of it allows, so it is a list");
    holds_the_first_of_them(&spec);
}

#[test]
fn a_list_that_is_within_the_bound_is_held_whole() {
    for n in [0, 1, 3, MOST_ROWS - 1, MOST_ROWS] {
        let spec = spec_of(&ask_of(AskKind::Question, n, Shape::default()), "other", None, None);
        assert_eq!(spec.rows.len(), n);
    }
    let spec = spec_of(&ask_of(AskKind::Question, MOST_ROWS + 1, Shape::default()), "other", None, None);
    assert_eq!(spec.rows.len(), MOST_ROWS);
}
