//! The approval of a plan answered in the field (b2058, `N02`), the pure part: which asks are the approval of a plan (`applies`), what the head says of a plan (`facts`,
//! `head`), and the words that the buttons of the card take (`dress`). The drawing and the keys are `window_tests::plan_answer`.

use super::plan_ready::{Facts, applies, dress, facts, head, implement_words};
use super::{Always, Foot, quiet_words, spec_of};
use crate::chat::{self, Ask, AskKind, Detail};

const NUMBERED: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n3. Run the tests\n";

const HEADED: &str = "# Plan\n\n## Step 1: Read it\n\n- read parse.rs\n\n## Step 2: Split it\n\n- split parse\n\n## Step 3: Test\n\n1. run the tests\n2. run clippy\n\n## Risks\n\n- A public name moves\n- The tests are slow\n- Nothing else\n";

/// The permission of Claude Code's `ExitPlanMode`: the three offers of the adapter, and the plan told whole.
fn approve(plan: Option<&str>) -> Ask {
    Ask {
        id: 4,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: vec![Detail::Output("a line".into())],
        offers: vec!["Yes, and auto-accept edits".into(), "Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { ways: vec!["allow_always".into(), "allow_once".into(), "reject_once".into()], plan: plan.map(str::to_string), ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn a_plan_of_numbered_steps_says_its_steps_and_no_risks() {
    assert_eq!(facts(NUMBERED), Facts { steps: 3, risks: 0 });
}

#[test]
fn a_plan_whose_steps_are_headings_says_the_headings_and_the_risks_under_its_heading_of_risks() {
    // The numbered lines inside the third step are its own and are not steps, and the items under `Risks` are the risks, not steps.
    assert_eq!(facts(HEADED), Facts { steps: 3, risks: 3 });
}

#[test]
fn a_list_of_risks_after_a_list_of_steps_is_counted_whether_it_stands_under_a_heading_or_a_word_with_a_colon() {
    assert_eq!(facts("1. read it\n2. change it\n\nRisks:\n- one\n- two\n"), Facts { steps: 2, risks: 2 });
    assert_eq!(facts("1. read it\n2. change it\n\n**Risks**\n\n- one\n"), Facts { steps: 2, risks: 1 });
    assert_eq!(facts("1. read it\n2. change it\n\n## Risks and open questions\n\n1. one\n2. two\n3. three\n"), Facts { steps: 2, risks: 3 });
}

#[test]
fn words_that_are_no_steps_say_no_count() {
    assert_eq!(facts("I will look at the parser and then change it."), Facts::default());
    assert_eq!(facts(""), Facts::default());
}

#[test]
fn what_a_fence_holds_is_no_heading_and_no_step_and_no_risk() {
    let plan = "1. read it\n2. change it\n\n```\n3. not a step\n## Risks\n- not a risk\n```\n";
    assert_eq!(facts(plan), Facts { steps: 2, risks: 0 });
}

#[test]
fn the_head_says_the_plan_and_after_it_in_one_line_how_many_steps_and_risks_and_one_in_the_singular() {
    assert_eq!(head(Facts { steps: 8, risks: 3 }), "Plan ready \u{b7} 8 steps \u{b7} 3 risks");
    assert_eq!(head(Facts { steps: 1, risks: 1 }), "Plan ready \u{b7} 1 step \u{b7} 1 risk");
    assert_eq!(head(Facts { steps: 0, risks: 2 }), "Plan ready \u{b7} 2 risks");
    assert_eq!(head(Facts { steps: 5, risks: 0 }), "Plan ready \u{b7} 5 steps");
    assert_eq!(head(Facts::default()), "Plan ready", "a count of nothing is not said");
}

#[test]
fn only_a_permission_that_carries_a_plan_with_buttons_and_no_answer_is_answered_in_the_field() {
    let spec = spec_of(&approve(Some(NUMBERED)), "switch_mode", None, None);
    assert!(applies(&approve(Some(NUMBERED)), &spec.foot), "the approval of a plan");
    assert!(!applies(&approve(None), &spec.foot), "a permission with no plan is a permission");
    assert!(!applies(&approve(Some("  \n")), &spec.foot), "words that are nothing but blanks are no plan");
    let mut answered = approve(Some(NUMBERED));
    answered.answer = Some(chat::Answer { label: Some("No, keep planning".into()), ok: false });
    assert!(!applies(&answered, &spec.foot), "an answered ask has no field to be answered in");
    let mut question = approve(Some(NUMBERED));
    question.what = AskKind::Question;
    assert!(!applies(&question, &spec.foot), "a question is not a permission");
    assert!(!applies(&approve(Some(NUMBERED)), &Foot::Pick), "a card with rows to pick has no buttons to say");
}

#[test]
fn the_card_of_a_plan_takes_the_words_of_the_field_and_keeps_the_offers_it_sends() {
    let ask = approve(Some(NUMBERED));
    let mut spec = spec_of(&ask, "switch_mode", None, None);
    let was = spec.foot.clone();
    dress(&mut spec, &ask, 5);
    assert_eq!(spec.plan_at, Some(5), "the row of the Thread that holds the plan, for the arrow's `Copy plan`");
    assert_eq!(spec.question, "Plan ready \u{b7} 3 steps");
    assert_eq!((spec.title.as_deref(), spec.notes.len()), (None, 0), "no other words in the head");
    assert_eq!(spec.plan.as_deref(), Some(NUMBERED), "the plan is still the card's own body, as the agent told it");
    let (Foot::Permit { allow, reject, always }, Foot::Permit { allow: allow_was, reject: reject_was, always: always_was }) = (&spec.foot, &was) else { panic!("a permission: {:?}", spec.foot) };
    assert_eq!(allow.label, "Implement");
    assert_eq!(reject.as_ref().map(|verb| verb.label.as_str()), Some("Keep planning"));
    // What each button sends is what it sent, and the agent's second yes (the one that is no `Allow once`) is still there, as it was; its words on the button are `implement_words`.
    assert_eq!(allow.offer, allow_was.offer);
    assert_eq!(reject.as_ref().map(|verb| verb.offer), reject_was.as_ref().map(|verb| verb.offer));
    assert_eq!(always, always_was);
}

/// The quiet button as the agent offers it: its own words, with the offer that sends them.
fn yes_of(said: &str) -> Always {
    Always { scope: said.into(), offer: Some(0), covers: None }
}

#[test]
fn the_second_yes_of_a_plan_says_implement_and_what_the_agent_says_it_does_besides_and_keeps_the_whole_offer_for_its_tip() {
    let ask = approve(Some(NUMBERED));
    let mut spec = spec_of(&ask, "switch_mode", None, None);
    dress(&mut spec, &ask, 5);
    let Foot::Permit { allow, always: Some(always), .. } = &spec.foot else { panic!("the agent's second yes is on the card: {:?}", spec.foot) };
    let words = implement_words(always).expect("a yes with words after it");
    assert!(words.label.starts_with(allow.label.as_str()), "it begins with the card's word for approving the plan: {}", words.label);
    assert!(words.label.ends_with("auto-accept edits"), "and says what the agent says it does besides: {}", words.label);
    assert_ne!(words.label, allow.label, "it is not the other button's words");
    assert_eq!(words.tip, always.scope, "the agent's whole offer is the tip");
}

#[test]
fn words_that_are_no_yes_with_something_after_it_are_left_to_the_plain_button() {
    for said in ["Always allow", "Allow for this session", "Yes", "Yes,", "Yes.", "Yes, and", "yes and ", "Yesterday it ran", "", "  "] {
        assert_eq!(implement_words(&yes_of(said)), None, "{said:?}");
    }
    // The window's own quiet button is a sentence of ours, with no offer of the agent's behind it.
    assert_eq!(implement_words(&Always { scope: "Yes, and auto-accept edits".into(), offer: None, covers: None }), None);
}

#[test]
fn the_and_that_joins_the_yes_to_what_is_done_is_not_said_whatever_its_case_and_its_commas() {
    let said = |said: &str| implement_words(&yes_of(said)).map(|words| words.label);
    assert_eq!(said("Yes, and auto-accept edits"), said("yes and auto-accept edits"));
    assert_eq!(said("Yes, and auto-accept edits"), said("YES,  AND,  auto-accept edits."));
    assert_eq!(said("Yes, auto-accept edits"), said("Yes, and auto-accept edits"), "an offer that has no `and` says what is done all the same");
    assert!(said("Yes, auto-accept edits").is_some_and(|label| label.ends_with("auto-accept edits")));
}

#[test]
fn what_the_agent_does_besides_is_cut_where_it_is_long_and_the_tip_has_all_of_it() {
    let said = "Yes, and clear the context and auto-accept every edit that the plan makes";
    let words = implement_words(&yes_of(said)).expect("a yes with words after it");
    assert!(words.label.ends_with('\u{2026}'), "a cut says it is a cut: {}", words.label);
    assert!(words.label.chars().count() < said.chars().count(), "the button is shorter than the offer: {}", words.label);
    assert_eq!(words.tip, said);
}

#[test]
fn the_quiet_button_of_the_card_of_a_plan_has_the_implement_words_and_that_of_any_other_card_is_as_it_was() {
    let ask = approve(Some(NUMBERED));
    let plain = spec_of(&ask, "switch_mode", None, None);
    let mut dressed = plain.clone();
    dress(&mut dressed, &ask, 5);
    let Foot::Permit { always: Some(always), .. } = &dressed.foot else { panic!("the agent's second yes is on the card: {:?}", dressed.foot) };
    let others = ["Keep planning", "Implement"];
    let words = implement_words(always).expect("a yes with words after it");
    assert_eq!(quiet_words(&dressed, always, &others, Some(600.0)), words);
    assert_eq!(quiet_words(&dressed, always, &others, None), words, "the room it has does not change the words, which wrap where they do not fit");
    // The same offer on a card that is no plan's is the quiet button any permission has.
    assert_ne!(quiet_words(&plain, always, &others, Some(600.0)), words);
}
