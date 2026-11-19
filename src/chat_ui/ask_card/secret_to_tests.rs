//! The card of a secret that Cursio writes itself (`Shape::path`, the tool `request_secret`, b2752): it is the masked line of any secret, and its note says
//! where the line goes and that the agent is not shown it, in the place of the words of a secret that goes to the agent, which would be false here.

use super::*;

/// A value that nothing else in a Thread looks like. It is made up for this file.
const SECRET: &str = "sk-test-Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

fn asking(shape: chat::Shape) -> Ask {
    Ask { id: 22, what: AskKind::Question, title: "OPENAI_API_KEY".into(), details: vec![], offers: vec![], shape, answer: None }
}

fn written_to(file: &str) -> chat::Shape {
    chat::Shape { free: Some("Type the answer\u{2026}".into()), secret: true, path: Some(file.into()), ..chat::Shape::default() }
}

#[test]
fn a_secret_that_cursio_writes_says_where_it_goes_and_not_the_words_of_a_secret_that_goes_to_the_agent() {
    let spec = spec_of(&asking(written_to(".env")), "", None, None);
    assert!(spec.secret, "it is the masked line of any secret");
    assert_eq!(spec.notes, ["What you type is written to .env in this folder. The agent is not shown it.".to_string()], "said once, under the question: {spec:?}");
    assert!(!spec.notes.iter().any(|note| note == SECRET_NOTE), "the words of a secret that goes to the agent are not true here");
    assert_eq!((spec.rows.len(), spec.other.as_deref()), (0, Some("Type the answer\u{2026}")), "it is still the one line to write");
}

#[test]
fn the_note_names_the_file_that_the_request_named_and_a_card_with_none_keeps_the_old_words() {
    for file in [".env", ".env.local", ".env.test"] {
        let spec = spec_of(&asking(written_to(file)), "", None, None);
        assert_eq!(spec.notes, [format!("What you type is written to {file} in this folder. The agent is not shown it.")]);
    }
    let to_the_agent = chat::Shape { path: None, ..written_to(".env") };
    assert_eq!(spec_of(&asking(to_the_agent), "", None, None).notes, [SECRET_NOTE.to_string()]);
}

#[test]
fn a_file_on_a_card_that_is_not_a_line_of_a_secret_changes_nothing() {
    // The flag that makes it a secret is not there: no mask, and no note.
    let not_secret = chat::Shape { secret: false, ..written_to(".env") };
    let spec = spec_of(&asking(not_secret), "", None, None);
    assert!(!spec.secret && spec.notes.is_empty(), "{spec:?}");
    // A question with rows and no line to write hides nothing and says nothing, as it did.
    let rows_only = Ask { offers: vec!["Yes".into(), "No".into()], ..asking(chat::Shape { secret: true, path: Some(".env".into()), ..chat::Shape::default() }) };
    let spec = spec_of(&rows_only, "", None, None);
    assert!(!spec.secret && spec.notes.is_empty(), "{spec:?}");
}

#[test]
fn what_was_kept_of_a_secret_is_never_carried_into_the_card_that_writes_it_either() {
    let hostile = chat::Shape { typed: Some(SECRET.into()), picked: vec![0], ..written_to(".env") };
    let spec = spec_of(&asking(hostile), "", None, None);
    assert_eq!((spec.typed.as_deref(), spec.picked.is_empty()), (None, true));
    assert!(!format!("{spec:?}").contains(SECRET), "a spec is printed by assertions and by logs: no copy of the value in it");
}
