//! What the row of a helper that waits carries to answer it (`helper_answers::read`): a way to deny and a way to allow once for an approval (their words are asked of the table, not
//! spelled here), a chip for each choice of a question that one press answers, and nothing to press for what asks for more than a press; and which helper a question belongs to
//! (`subagent_card::is_under`), where several of them ask.

use super::*;
use crate::chat::{Ask, AskKind, Item, Shape, Tool, ToolState};
use crate::chat_tools::{SUBAGENT, Tree};
use crate::chat_ui::ask_card::{Act, spec_of};
use crate::chat_ui::helper_answers::{Answer, read};
use crate::chat_ui::subagent_card::is_under;

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn permission(offers: &[&str], ways: &[&str]) -> Ask {
    Ask {
        id: 40,
        what: AskKind::Permission,
        title: "Run cargo test".into(),
        details: vec![],
        offers: strings(offers),
        shape: Shape { ways: strings(ways), ..Shape::default() },
        answer: None,
    }
}

fn question(offers: &[&str], shape: Shape) -> Ask {
    Ask { id: 41, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: strings(offers), shape, answer: None }
}

#[test]
fn an_approval_is_denied_or_allowed_once_and_never_allowed_for_good_from_the_row() {
    let ask = permission(&["Allow once", "Allow always", "Reject"], &["allow_once", "allow_always", "reject_once"]);
    let told = read(&ask, &spec_of(&ask, "execute", None, None));
    assert!(!told.question.is_empty() && !told.question.contains('\n'), "the row says the question in one line: {:?}", told.question);
    assert_eq!(
        told.answers,
        [
            Answer { label: tr!("Deny").to_string(), act: Act::Reject, lead: false },
            Answer { label: tr!("Allow once").to_string(), act: Act::Allow, lead: true },
        ]
    );
}

#[test]
fn an_agent_that_offers_only_a_yes_has_only_that_button() {
    let ask = permission(&["Allow once"], &["allow_once"]);
    assert_eq!(read(&ask, &spec_of(&ask, "execute", None, None)).answers, [Answer { label: tr!("Allow once").to_string(), act: Act::Allow, lead: true }]);
}

#[test]
fn a_question_that_one_press_answers_has_a_chip_for_each_choice() {
    let ask = question(&["Hand-written", "nom"], Shape { pick: Some(1), ..Shape::default() });
    let spec = spec_of(&ask, "", None, None);
    let told = read(&ask, &spec);
    assert!(told.question.contains("Which parser?"), "{:?}", told.question);
    assert_eq!(told.answers.iter().map(|answer| answer.label.as_str()).collect::<Vec<_>>(), ["Hand-written", "nom"]);
    assert_eq!(told.answers.iter().map(|answer| answer.act).collect::<Vec<_>>(), [Act::Row(0), Act::Row(1)]);
    // The chip that leads is the choice that the card marks as the agent's own.
    assert_eq!(told.answers.iter().map(|answer| answer.lead).collect::<Vec<_>>(), spec.rows.iter().map(|row| row.best).collect::<Vec<_>>());
}

#[test]
fn a_question_with_many_choices_shows_the_first_four_and_leaves_the_rest_to_its_card() {
    let ask = question(&["a", "b", "c", "d", "e", "f"], Shape::default());
    let told = read(&ask, &spec_of(&ask, "", None, None));
    assert_eq!(told.answers.len(), 4);
    assert_eq!(told.answers.last().map(|answer| answer.act), Some(Act::Row(3)));
}

#[test]
fn what_asks_for_more_than_a_press_is_answered_in_the_card_and_not_in_the_row() {
    let several = question(&["a", "b"], Shape { multi: true, ..Shape::default() });
    assert!(read(&several, &spec_of(&several, "", None, None)).answers.is_empty(), "several picks are sent together, by the card's own button");
    let set = question(&["a", "b"], Shape { step: Some((0, 2)), ..Shape::default() });
    assert!(read(&set, &spec_of(&set, "", None, None)).answers.is_empty(), "a set of questions is paged through in the card");
}

#[test]
fn a_plan_to_accept_is_no_approval_of_a_call_and_has_no_button_in_the_row() {
    let plan = Ask { id: 42, what: AskKind::Plan, title: "Ship the parser".into(), details: vec![], offers: strings(&["Yes", "No"]), shape: Shape::default(), answer: None };
    assert!(read(&plan, &spec_of(&plan, "", None, None)).answers.is_empty(), "its own buttons say what it does, in the Thread's card");
}

#[test]
fn a_long_question_is_cut_and_the_row_stays_one_line() {
    let mut ask = question(&["a", "b"], Shape::default());
    ask.title = "x".repeat(400);
    let told = read(&ask, &spec_of(&ask, "", None, None));
    assert!(told.question.chars().count() <= 140, "{} letters", told.question.chars().count());
}

fn call(id: &str, kind: &str, parent: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: id.into(),
        kind: kind.into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: None,
        args: None,
        purpose: None,
    })
}

#[test]
fn a_question_is_a_helpers_when_its_call_is_the_helper_or_stands_under_it_at_any_depth() {
    let items = [
        Item::User { text: "go".into(), queued: false, files: Vec::new() },
        call("h1", SUBAGENT, None),
        call("c1", "execute", Some("h1")),
        call("s1", SUBAGENT, Some("h1")),
        call("s1:deep", "read", Some("s1")),
        call("h2", SUBAGENT, None),
    ];
    let tree = Tree::of(&items);
    for (at, of, wanted) in [
        (1, "h1", true),
        (1, "c1", true),
        (1, "s1", true),
        (1, "s1:deep", true),
        (1, "h2", false),
        (1, "nobody", false),
        (5, "c1", false),
        (5, "h2", true),
        (0, "h1", false),
    ] {
        assert_eq!(is_under(&items, &tree, at, of), wanted, "the call {of:?} against the helper at {at}");
    }
}
