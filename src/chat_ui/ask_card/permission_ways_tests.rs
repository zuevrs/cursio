//! What the card makes of every captured ask of an agent (`src/vendors/traces/`, one request in each): every option that the agent offered is a button or a row, none is left out, and each button
//! sends the option whose own kind says what the button does. Gemini CLI, Grok and Droid also have the three whole recordings of `real_asks_tests`; Antigravity's ask has two options only, and so
//! no `Always allow`.

use super::{Foot, spec_of};
use crate::chat::{self, Ask, AskKind};

fn captures() -> [(&'static str, &'static str); 8] {
    [
        ("antigravity_tools", crate::testkit::tree::read("core/src/vendors/traces/antigravity/antigravity_tools.jsonl")),
        ("gemini_tools", crate::testkit::tree::read("core/src/vendors/traces/gemini/gemini_tools.jsonl")),
        ("gemini_question", crate::testkit::tree::read("core/src/vendors/traces/gemini/gemini_question.jsonl")),
        ("gemini_question_stop", crate::testkit::tree::read("core/src/vendors/traces/gemini/gemini_question_stop.jsonl")),
        ("grok_tools", crate::testkit::tree::read("core/src/vendors/traces/grok/grok_tools.jsonl")),
        ("grok_helper", crate::testkit::tree::read("core/src/vendors/traces/grok/grok_helper.jsonl")),
        ("grok_loop_fire", crate::testkit::tree::read("core/src/vendors/traces/grok/grok_loop_fire.jsonl")),
        ("grok_question", crate::testkit::tree::read("core/src/vendors/traces/grok/grok_question.jsonl")),
    ]
}

/// The asks that a capture holds, as the Thread tells them: the options in the agent's words and order, each with the protocol's kind of it.
fn asks_in(capture: &str) -> Vec<Ask> {
    capture
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|frame| frame["method"] == "session/request_permission")
        .map(|request| {
            let options = request["params"]["options"].as_array().expect("its options");
            let words = |key: &str| -> Vec<String> { options.iter().map(|option| option[key].as_str().expect("a word").to_string()).collect() };
            Ask {
                id: 1,
                what: AskKind::Permission,
                title: request["params"]["toolCall"]["title"].as_str().unwrap_or("a call").to_string(),
                details: Vec::new(),
                offers: words("name"),
                shape: chat::Shape { ways: words("kind"), ..chat::Shape::default() },
                answer: None,
            }
        })
        .collect()
}

#[test]
fn every_option_of_a_captured_ask_is_on_its_card_and_each_button_sends_the_option_that_does_what_it_says() {
    for (name, capture) in captures() {
        let asks = asks_in(capture);
        assert!(!asks.is_empty(), "{name} holds no ask");
        for ask in asks {
            let ways = &ask.shape.ways;
            let spec = spec_of(&ask, "other", None, None);
            match &spec.foot {
                Foot::Permit { allow, reject, always } => {
                    assert_eq!(ways[allow.offer], "allow_once", "{name}: `Allow` sends the option that allows once");
                    if let Some(reject) = reject {
                        assert!(ways[reject.offer].starts_with("reject_"), "{name}: `Reject` sends an option that says no: {}", ways[reject.offer]);
                    }
                    let always_offer = always.as_ref().and_then(|always| always.offer);
                    if let Some(offer) = always_offer {
                        assert_eq!(ways[offer], "allow_always", "{name}: the quiet `Always allow` sends the option that allows for good");
                    }
                    // Nothing that the agent offered is left out: every option is one of the buttons.
                    let shown = 1 + usize::from(reject.is_some()) + usize::from(always_offer.is_some());
                    assert_eq!(shown, ask.offers.len(), "{name}: {:?}", ask.offers);
                }
                // What the buttons cannot tell is a list of rows, in the agent's order, one for each option.
                _ => {
                    assert!(spec.permission_list, "{name}: no buttons and no list");
                    let rows: Vec<usize> = spec.rows.iter().map(|row| row.offer).collect();
                    assert_eq!(rows, (0..ask.offers.len()).collect::<Vec<_>>(), "{name}");
                }
            }
        }
    }
}

#[test]
fn an_agent_that_offers_no_option_that_allows_for_good_gets_no_always_allow_of_the_agents_to_say() {
    // Antigravity's captured ask has `Allow` and `Deny` and nothing else.
    let asks = asks_in(captures()[0].1);
    let spec = spec_of(&asks[0], "other", None, None);
    let Foot::Permit { allow, reject, always } = &spec.foot else { panic!("two buttons: {:?}", spec.foot) };
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (0, Some(1)));
    assert!(always.is_none(), "the agent has no option that allows for good, and none is made up");
}
