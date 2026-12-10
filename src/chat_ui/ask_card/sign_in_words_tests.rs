//! The card that asks to sign in, for every agent that has a card in `vendors` (`build240`, his A712: «и вот такие смущают сообщения как у pi»): the title is a
//! fact, with no question mark and no full stop, and the one button says `Sign in`, whatever the agent is called and however many ways it offers. The engine's
//! own title is pinned for each agent by name in `acp/auth.rs` (`{who} is not signed in`); what the window makes of it is pinned here, so that an agent that is
//! added to `vendors` gets the same card and a new word of the card cannot be right for pi alone.

use super::*;
use crate::chat::{Ask, AskKind};

/// The ask that the engine puts up for an agent called `who` that offers `ways`, each with a line of its own about it.
fn signing_in(who: &str, ways: &[&str]) -> Ask {
    Ask {
        id: 7,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: vec![Detail::Output("No API key found for the default provider.".to_string())],
        offers: ways.iter().map(|way| way.to_string()).collect(),
        shape: chat::Shape { notes: ways.iter().map(|way| format!("runs {way}")).collect(), sign_in: true, ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn the_card_that_asks_to_sign_in_is_a_fact_and_one_button_that_says_sign_in_for_every_agent_with_a_card() {
    for vendor in crate::testkit::vendors::all() {
        let who = vendor.spec().display_name;
        for ways in [&["Sign in in a terminal"][..], &["Sign in in a terminal", "API key"][..]] {
            let spec = spec_of(&signing_in(who, ways), "", None, None);
            assert!(spec.sign_in, "{who}: {spec:?}");
            assert_eq!(spec.question, format!("{who} is not signed in"), "{who}: the fact, as it was said");
            assert!(!spec.question.contains('?') && !spec.question.ends_with('.'), "{who}: the title is no question and has no full stop: {}", spec.question);
            assert!(spec.notes.is_empty(), "{who}: the title and the button say it, and no line says it again: {:?}", spec.notes);
            assert_eq!(send_label(&spec), SIGN_IN, "{who}: the button that sends says Sign in");
            if let [_] = ways {
                match &spec.foot {
                    Foot::Permit { allow, reject: None, always: None } => assert_eq!(allow.label, SIGN_IN, "{who}: the one way is the one button"),
                    other => panic!("{who}: one way is one button and no button that lets it be, not {other:?}"),
                }
                assert!(spec.rows.is_empty(), "{who}: {spec:?}");
            } else {
                assert_eq!(spec.rows.len(), ways.len(), "{who}: several ways are rows to choose from");
            }
        }
    }
}

#[test]
fn the_pill_of_a_shut_sign_in_card_says_the_fact_and_every_other_pill_keeps_its_count() {
    // One way is a button (`Foot::Permit`) and several are rows (`Foot::Pick`): neither is an approval or a question that somebody asked, so neither is counted.
    for ways in [&["Sign in in a terminal"][..], &["Sign in in a terminal", "API key"][..]] {
        let spec = spec_of(&signing_in("pi", ways), "", None, None);
        assert_eq!(pill_words(&spec), "Not signed in", "{} way(s) to sign in", ways.len());
    }
    // What is not a sign-in is worded as it was: a permission counts approvals, a question counts questions, and what waits behind is in the count.
    let asking = |what, offers: &[&str], behind| Ask {
        id: 3,
        what,
        title: "Run it".to_string(),
        details: Vec::new(),
        offers: offers.iter().map(|offer| offer.to_string()).collect(),
        shape: chat::Shape { behind, ..chat::Shape::default() },
        answer: None,
    };
    assert_eq!(pill_words(&spec_of(&asking(AskKind::Permission, &["Allow once", "Reject"], 0), "execute", None, None)), "Approvals (1)");
    assert_eq!(pill_words(&spec_of(&asking(AskKind::Question, &["Yes", "No"], 0), "", None, None)), "Questions (1)");
    assert_eq!(pill_words(&spec_of(&asking(AskKind::Permission, &["Allow once", "Reject"], 2), "execute", None, None)), "Approvals (3)");
}
