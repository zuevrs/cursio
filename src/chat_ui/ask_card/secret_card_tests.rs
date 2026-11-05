//! The card of a question that asks for a secret (`build151` t2, b871): what the program tells of it becomes a masked line and a note, and no value that the
//! program kept, or that anything else put in the question's words, is carried into the card's spec.

use super::*;

/// A value that nothing else in a Thread looks like.
const SECRET: &str = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

fn asking(shape: chat::Shape) -> Ask {
    Ask { id: 21, what: AskKind::Question, title: "Enter your GitHub token".into(), details: vec![], offers: vec![], shape, answer: None }
}

fn a_line(secret: bool) -> chat::Shape {
    chat::Shape { free: Some("Type the answer\u{2026}".into()), secret, ..chat::Shape::default() }
}

#[test]
fn a_line_that_asks_for_a_secret_is_a_masked_line_with_a_note_that_says_where_the_value_goes() {
    let spec = spec_of(&asking(a_line(true)), "", None, None);
    assert!(spec.secret);
    assert_eq!(spec.notes, [SECRET_NOTE.to_string()], "said once, under the question");
    assert_eq!((spec.rows.len(), spec.other.as_deref()), (0, Some("Type the answer\u{2026}")), "it is still the one line to write");
    assert_eq!(SECRET_NOTE, "What you type goes to the agent and is kept nowhere else.");
}

#[test]
fn a_line_that_asks_for_nothing_secret_is_as_it_was() {
    let spec = spec_of(&asking(a_line(false)), "", None, None);
    assert!(!spec.secret && spec.notes.is_empty(), "{spec:?}");
}

#[test]
fn only_a_line_to_write_can_be_a_secret() {
    // A flag on a question that has no line to write (a mistake of some other program) hides nothing and says nothing.
    let rows_only = Ask { offers: vec!["Yes".into(), "No".into()], ..asking(chat::Shape { secret: true, ..chat::Shape::default() }) };
    let spec = spec_of(&rows_only, "", None, None);
    assert!(!spec.secret && spec.notes.is_empty(), "{spec:?}");
    // A permission is never a secret, whatever its shape says.
    let permission = Ask { what: AskKind::Permission, offers: vec!["Allow".into(), "Reject".into()], ..asking(a_line(true)) };
    assert!(!spec_of(&permission, "execute", None, None).secret);
}

#[test]
fn what_was_kept_of_a_secret_is_never_carried_into_the_card() {
    let hostile = chat::Shape { typed: Some(SECRET.into()), picked: vec![0], ..a_line(true) };
    let spec = spec_of(&asking(hostile), "", None, None);
    assert_eq!((spec.typed.as_deref(), spec.picked.is_empty()), (None, true));
    assert!(!format!("{spec:?}").contains(SECRET), "a spec is printed by assertions and by logs: no copy of the value in it");
    assert!(!Draft::seeded(&spec, 0).other, "a secret never seeds the row for words as if it had been typed");
}
