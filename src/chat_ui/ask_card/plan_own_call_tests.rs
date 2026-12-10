//! The approval of a plan that an agent asks in its own words and not as a permission (Cursor Agent's `create_plan`, and the plan that Antigravity wrote as a file): the ask is of the kind
//! `Plan` and carries the plan whole (`acp::engine` tells it), and its card is the card of every plan: the head that says the plan, `Implement` and `Keep planning`. The pure part, as
//! `plan_ready_tests` is for the permission that carries a plan.

use super::plan_ready::{applies, dress};
use super::{Foot, spec_of};
use crate::chat::{self, Ask, AskKind};

const PLAN: &str = "1. read it\n2. change it\n\nRisks:\n- one\n- two\n";

/// The ask of the kind `Plan` with the offers of the agent, and the plan told or not.
fn plan_ask(offers: &[&str], plan: Option<&str>) -> Ask {
    Ask {
        id: 7,
        what: AskKind::Plan,
        title: "Refactor tabs layout".into(),
        details: Vec::new(),
        offers: offers.iter().map(|offer| offer.to_string()).collect(),
        shape: chat::Shape { plan: plan.map(str::to_string), ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn a_plan_that_comes_by_the_agents_own_call_has_the_card_of_every_plan_and_sends_what_the_agent_offered() {
    let ask = plan_ask(&["Accept the plan", "Not this plan"], Some(PLAN));
    let mut spec = spec_of(&ask, "other", None, None);
    assert_eq!(spec.plan.as_deref(), Some(PLAN), "the plan is the card's body, as the agent wrote it");
    assert!(applies(&ask, &spec.foot));
    let was = spec.foot.clone();
    dress(&mut spec, &ask, 2);
    assert_eq!(spec.question, "Plan ready \u{b7} 2 steps \u{b7} 2 risks");
    let (Foot::Permit { allow, reject, .. }, Foot::Permit { allow: allow_was, reject: reject_was, .. }) = (&spec.foot, &was) else { panic!("buttons: {:?}", spec.foot) };
    assert_eq!((allow.label.as_str(), reject.as_ref().map(|verb| verb.label.as_str())), ("Implement", Some("Keep planning")));
    // What each button sends is the offer of the agent in its place.
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (0, Some(1)));
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (allow_was.offer, reject_was.as_ref().map(|verb| verb.offer)));
}

#[test]
fn a_plan_with_one_button_has_no_keep_planning_to_say_and_a_plan_that_was_not_told_is_the_card_it_was() {
    // Antigravity asks nothing of the agent: its card has `Proceed` only, and what the person types instead is the answer.
    let ask = plan_ask(&["Proceed"], Some(PLAN));
    let mut spec = spec_of(&ask, "other", None, None);
    assert!(applies(&ask, &spec.foot));
    dress(&mut spec, &ask, 2);
    let Foot::Permit { allow, reject, .. } = &spec.foot else { panic!("buttons: {:?}", spec.foot) };
    assert_eq!((allow.label.as_str(), reject.is_none()), ("Implement", true));
    // An ask of the same kind that carries no plan is the card that it was.
    let bare = plan_ask(&["Accept", "No"], None);
    let spec = spec_of(&bare, "other", None, None);
    assert!(!applies(&bare, &spec.foot));
    assert_eq!(spec.question, "Accept \u{201c}Refactor tabs layout\u{201d}?");
    assert_eq!(spec.plan, None);
    // And one that was answered has no field to be answered in.
    let mut answered = plan_ask(&["Accept", "No"], Some(PLAN));
    answered.answer = Some(chat::Answer { label: Some("Plan accepted".into()), ok: true });
    assert!(!applies(&answered, &spec_of(&answered, "other", None, None).foot));
}
