//! The approval of a plan that an agent asks in its own words and not as a permission (Cursor Agent's `create_plan`, and the plan that Antigravity wrote as a file): the ask is of the kind
//! `Plan` and carries the plan whole (`acp::engine` tells it), and its card is the card of every plan: the same head and the same buttons as the permission that carries a plan has, each
//! sending the offer of the agent in its place. The pure part, as `plan_ready_tests` is for the permission that carries a plan; no word of the window is pinned here, the card of the kind
//! `Plan` is compared with the card of its twin.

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

/// The same ask as a permission that carries the plan (the way Claude Code asks), with a way for each offer: the card that every plan has.
fn twin(ask: &Ask, ways: &[&str]) -> Ask {
    Ask { what: AskKind::Permission, shape: chat::Shape { ways: ways.iter().map(|way| way.to_string()).collect(), ..ask.shape.clone() }, ..ask.clone() }
}

#[test]
fn a_plan_that_comes_by_the_agents_own_call_has_the_card_of_every_plan_and_sends_what_the_agent_offered() {
    let ask = plan_ask(&["Accept the plan", "Not this plan"], Some(PLAN));
    let permission = twin(&ask, &["allow_once", "reject_once"]);
    let (mut own, mut other) = (spec_of(&ask, "other", None, None), spec_of(&permission, "other", None, None));
    assert_eq!(own.plan.as_deref(), Some(PLAN), "the plan is the card's body, as the agent wrote it");
    assert!(applies(&ask, &own.foot) && applies(&permission, &other.foot));
    let was = own.foot.clone();
    dress(&mut own, &ask, 2);
    dress(&mut other, &permission, 2);
    // The head and the words of the buttons are those of the card of every plan, whichever way the agent asks.
    assert_eq!(own.question, other.question);
    let (Foot::Permit { allow, reject, .. }, Foot::Permit { allow: allow_of, reject: reject_of, .. }) = (&own.foot, &other.foot) else { panic!("buttons: {:?} {:?}", own.foot, other.foot) };
    assert_eq!((&allow.label, reject.as_ref().map(|verb| &verb.label)), (&allow_of.label, reject_of.as_ref().map(|verb| &verb.label)));
    // What each button sends is the offer of the agent in its place, as it was before the card was dressed.
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (0, Some(1)));
    let Foot::Permit { allow: allow_was, reject: reject_was, .. } = &was else { panic!("buttons: {was:?}") };
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (allow_was.offer, reject_was.as_ref().map(|verb| verb.offer)));
}

#[test]
fn a_plan_with_one_button_has_no_way_to_say_no_and_a_plan_that_was_not_told_is_the_card_it_was() {
    // Antigravity asks nothing of the agent: its card has one button, and what the person types instead is the answer.
    let ask = plan_ask(&["Proceed"], Some(PLAN));
    let mut spec = spec_of(&ask, "other", None, None);
    assert!(applies(&ask, &spec.foot));
    dress(&mut spec, &ask, 2);
    let Foot::Permit { allow, reject, .. } = &spec.foot else { panic!("buttons: {:?}", spec.foot) };
    assert_eq!((allow.offer, reject.is_none()), (0, true));
    // An ask of the same kind that carries no plan is the card that it was: no plan in its body, and none waits in the field.
    let bare = plan_ask(&["Accept", "No"], None);
    let spec = spec_of(&bare, "other", None, None);
    assert!(!applies(&bare, &spec.foot));
    assert_eq!((spec.plan, spec.plan_at), (None, None));
    // And one that was answered has no field to be answered in.
    let mut answered = plan_ask(&["Accept", "No"], Some(PLAN));
    answered.answer = Some(chat::Answer { label: Some("Plan accepted".into()), ok: true });
    assert!(!applies(&answered, &spec_of(&answered, "other", None, None).foot));
}
