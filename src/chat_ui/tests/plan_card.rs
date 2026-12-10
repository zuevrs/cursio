//! b723 (the card's part): the plan of an agent in the card that asks to approve it is the card's WORDS, set as the Thread sets an answer, and not a block
//! of lines. Pure: the card is made from the ask as the window gets it, no window and no agent (the drawing is in `window_tests::plan_card`).

use crate::chat::{self, Ask, AskKind, ChatLog, Detail, Event, Item};
use crate::chat_ui::ask_card::{Foot, plan_said_above, spec_of};

const PLAN: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two";

/// The permission of Claude Code's `ExitPlanMode`: the three offers of the adapter, and the plan told twice, as lines and as a whole.
fn approve(plan: Option<&str>, details: Vec<Detail>) -> Ask {
    Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details,
        offers: vec!["Yes, and auto-accept edits".into(), "Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape {
            ways: vec!["allow_always".into(), "allow_once".into(), "reject_once".into()],
            plan: plan.map(str::to_string),
            ..chat::Shape::default()
        },
        answer: None,
    }
}

fn lines_of(plan: &str) -> Vec<Detail> {
    plan.lines().filter(|line| !line.trim().is_empty()).map(|line| Detail::Output(line.to_string())).collect()
}

#[test]
fn the_card_of_a_plan_has_the_plan_as_words_and_no_block_of_lines() {
    let spec = spec_of(&approve(Some(PLAN), lines_of(PLAN)), "switch_mode", None, None);
    assert_eq!(spec.plan.as_deref(), Some(PLAN), "the plan, whole and as written: its blank line is in it");
    assert!(spec.code.is_empty(), "the raw lines that told the same words are not drawn beside it: {:?}", spec.code);
    // The buttons are what they were: the card of a permission, with its question.
    assert!(matches!(spec.foot, Foot::Permit { .. }));
    assert_eq!(spec.question, "Approve Plan?");
}

#[test]
fn the_card_of_a_plan_is_one_card_whichever_fields_the_ask_has_the_plan_in() {
    // Claude's ask has the lines and the plan, Codex's only the plan: the card sets the same words from both.
    let claude = spec_of(&approve(Some(PLAN), lines_of(PLAN)), "switch_mode", None, None);
    let codex = spec_of(&approve(Some(PLAN), Vec::new()), "switch_mode", None, None);
    assert_eq!((claude.plan, claude.code), (codex.plan, codex.code));
}

/// The permission of Droid's spec mode: the call is titled with the name of its tool, and the agent offers five ways: yes once, yes with three levels of what it may run alone, no.
fn droid_asks(title: &str) -> Ask {
    let offers = ["Allow", "Allow & auto-run (low)", "Allow & auto-run (medium)", "Allow & auto-run (high)", "No, keep iterating on spec"];
    let ways = ["allow_once", "allow_always", "allow_always", "allow_always", "reject_once"];
    Ask {
        id: 7,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: offers.iter().map(|offer| offer.to_string()).collect(),
        shape: chat::Shape { ways: ways.iter().map(|way| way.to_string()).collect(), plan: Some(PLAN.into()), ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn the_plan_that_droid_asks_to_approve_is_a_card_of_the_plan_with_every_offer_a_row_and_its_question_in_words() {
    let spec = spec_of(&droid_asks("ExitSpecMode"), "switch_mode", None, None);
    assert_eq!(spec.plan.as_deref(), Some(PLAN), "the plan, as the agent wrote it");
    // Three ways to say yes are more than the two buttons have: none of them is left out, and each row answers with its own offer.
    assert!(spec.permission_list, "a list, not the buttons");
    assert_eq!(spec.rows.iter().map(|row| row.offer).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    assert!(!spec.question.contains("ExitSpecMode"), "the name of the tool is no question: {:?}", spec.question);
    assert!(spec.question.ends_with('?'), "{:?}", spec.question);
    // Where the agent gives words for the call, they are the question.
    assert_eq!(spec_of(&droid_asks("Approve Spec"), "switch_mode", None, None).question, "Approve Spec?");
}

#[test]
fn an_ask_with_no_plan_or_one_of_no_words_is_the_card_that_it_was() {
    let none = spec_of(&approve(None, lines_of(PLAN)), "switch_mode", None, None);
    assert_eq!(none.plan, None);
    assert_eq!(none.code, lines_of(PLAN), "the lines are drawn as before where the agent told no plan");
    let blank = spec_of(&approve(Some("  \n\n"), lines_of(PLAN)), "switch_mode", None, None);
    assert_eq!(blank.plan, None, "words that are nothing but blanks are no plan");
    assert_eq!(blank.code, lines_of(PLAN));
    // An ask to accept a plan that was told no words of it (the plan is the message above) is the card that it was.
    let mut cursor = approve(None, Vec::new());
    cursor.what = AskKind::Plan;
    assert_eq!(spec_of(&cursor, "", None, None).plan, None);
}

#[test]
fn the_plan_has_the_characters_that_turn_a_line_round_taken_out_as_every_text_of_a_card_has() {
    let spec = spec_of(&approve(Some("1. Read \u{202e}txt.seton\n2. Done"), Vec::new()), "switch_mode", None, None);
    assert_eq!(spec.plan.as_deref(), Some("1. Read txt.seton\n2. Done"));
}

#[test]
fn a_plan_that_the_agent_said_just_before_it_asked_is_known_from_the_conversation() {
    let mut log = ChatLog::default();
    log.apply(Event::User { text: "plan it".into(), queued: false, files: Vec::new() });
    log.apply(Event::Said { text: format!("{PLAN}\n"), fresh: true });
    let ask = approve(Some(PLAN), Vec::new());
    log.apply(Event::Ask { id: 7, what: ask.what, title: ask.title.clone(), details: ask.details.clone(), offers: ask.offers.clone(), shape: ask.shape.clone() });
    let ix = log.items.iter().rposition(|item| matches!(item, Item::Ask(_))).expect("the ask is an item");
    assert!(plan_said_above(&log.items, ix, PLAN), "Codex says its plan and then asks: the card has no need to say it again");
    // Said as the end of a longer message, it is the same.
    let mut led = ChatLog::default();
    led.apply(Event::Said { text: format!("Here is what I will do.\n\n{PLAN}"), fresh: true });
    assert!(plan_said_above(&led.items, 1, PLAN));
    // What was said before the person spoke again, or is not the plan, is not it: the card sets the plan.
    let mut other = ChatLog::default();
    other.apply(Event::Said { text: "I will look at the parser and then change it.".into(), fresh: true });
    assert!(!plan_said_above(&other.items, 1, PLAN));
}

/// The card that asks to go on with a plan that an agent saved as a file (Antigravity's `plan` mode, `acp/engine/plan_file.rs`): the plan is the message above, and the card is the question with ONE
/// button, the word that was offered, and no way to say no (a person who wants another plan says so in words).
#[test]
fn the_card_that_asks_to_go_on_with_a_plan_from_a_file_has_one_button_of_the_offered_word_and_no_body() {
    let ask = Ask { id: 9, what: AskKind::Plan, title: "Plan: hello.txt".into(), details: Vec::new(), offers: vec!["Proceed".into()], shape: chat::Shape::default(), answer: None };
    let spec = spec_of(&ask, "other", None, None);
    assert_eq!(spec.question, "Accept \u{201c}Plan: hello.txt\u{201d}?");
    assert_eq!(spec.plan, None, "the plan is the message above the card, and the card says no body of it");
    let Foot::Permit { allow, reject, always } = spec.foot else {
        panic!("a plan to accept is a card with buttons: {:?}", spec.foot);
    };
    assert_eq!((allow.label.as_str(), allow.offer), ("Proceed", 0));
    assert_eq!((reject, always), (None, None), "one button, and the first offer is what it sends");
}
