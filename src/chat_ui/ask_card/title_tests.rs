//! The quiet title line over the question of a card: what the agent called the question when that tells something, `Questions` when the agent only says that it needs the
//! person, and nothing for the cards that are not questions (a permission, a sign-in, a plan).

use super::*;
use crate::chat::{Ask, AskKind, Shape};

fn question(head: Option<&str>, offers: &[&str], free: bool) -> Spec {
    let shape = Shape { head: head.map(str::to_string), free: free.then(|| "Other".to_string()), ..Shape::default() };
    let ask = Ask { id: 5, what: AskKind::Question, title: "Which parser?".into(), details: Vec::new(), offers: offers.iter().map(|word| word.to_string()).collect(), shape, answer: None };
    spec_of(&ask, "other", None, None)
}

#[test]
fn a_question_with_no_label_of_its_own_is_titled_questions() {
    assert_eq!(title_words(&question(None, &["nom", "pest"], false)).as_deref(), Some("Questions"));
    assert_eq!(title_words(&question(None, &[], true)).as_deref(), Some("Questions"), "a card that is only a line to write is a question too");
}

#[test]
fn the_words_of_an_agent_that_only_says_it_needs_input_are_the_cards_own() {
    for words in ["Need input", "needs input", "Input needed:", " Question ", "Questions", "A question.", "Need your input", "Questions for you"] {
        assert_eq!(title_words(&question(Some(words), &["nom"], false)).as_deref(), Some("Questions"), "{words:?} says nothing that `Questions` does not");
    }
}

#[test]
fn a_label_that_tells_something_stays_as_the_agent_put_it() {
    for words in ["Scope", "Goal", "Which crate", "Input for the parser"] {
        assert_eq!(title_words(&question(Some(words), &["nom"], false)).as_deref(), Some(words));
    }
}

#[test]
fn a_card_that_is_not_a_question_has_no_title_of_the_cards_own() {
    let permission = Ask {
        id: 6,
        what: AskKind::Permission,
        title: "Run cargo test?".into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: Shape { head: Some("Need input".into()), ..Shape::default() },
        answer: None,
    };
    assert_eq!(title_words(&spec_of(&permission, "execute", None, None)), None, "a permission says its question and nothing over it");
    // A permission that the agent labelled is the same: the card of Allow and Reject does not carry the label at all (`spec_of`), so it has no line over its question either.
    let labelled = Ask { shape: Shape { head: Some("Scope".into()), ..Shape::default() }, ..permission };
    assert_eq!(title_words(&spec_of(&labelled, "execute", None, None)), None, "a permission has no title line, labelled or not");
    // The select of an extension comes as a permission whose offers are choices: it is a question in the words of its title, and keeps the agent's label.
    let select = Ask { offers: vec!["Light".into(), "Dark".into()], ..labelled };
    assert_eq!(title_words(&spec_of(&select, "execute", None, None)).as_deref(), Some("Scope"), "the agent's own label is kept where it gave one");
}

#[test]
fn a_choice_that_already_says_it_is_recommended_gets_no_second_word() {
    assert!(says_recommended("Hand-written (Recommended)"));
    assert!(says_recommended("recommended: nom"));
    assert!(!says_recommended("Use the pest crate"));
}
