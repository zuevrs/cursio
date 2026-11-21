//! The card of helpers as data (b2057): which calls make a card, how a helper stands, which rows of a card are in sight and which are folded under one, and what its head
//! says. No window: a card is read from the items, and what it draws is in `window_tests/helper_group.rs`.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_tools::{SUBAGENT, Tree};
use crate::chat_ui::helper_group::{FROM, IN_SIGHT, Mood, PILE, arrange, group_of, groups, head_words, later_members};
use crate::chat_ui::rich::begins_a_helper;

fn call(id: &str, title: &str, kind: &str, parent: Option<&str>, agent: Option<&str>, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: agent.map(str::to_string),
        args: None,
        purpose: None,
    })
}

/// A call that started a helper, still at work.
fn helper(id: &str) -> Item {
    call(id, &format!("Helper {id}"), SUBAGENT, None, Some("explore"), ToolState::Running)
}

/// A call of the agent's own.
fn read(id: &str) -> Item {
    call(id, "Read src/a.rs", "read", None, None, ToolState::Done)
}

/// A call that a helper made.
fn step_of(id: &str, parent: &str) -> Item {
    call(id, "Read src/b.rs", "read", Some(parent), None, ToolState::Done)
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn groups_of(items: &[Item]) -> Vec<Vec<usize>> {
    groups(items, &Tree::of(items), 0, items.len())
}

#[test]
fn a_card_needs_three_helpers_and_two_are_two_rows() {
    assert_eq!((FROM, IN_SIGHT), (3, 4));
    assert_eq!(groups_of(&[user(), helper("a"), helper("b"), helper("c")]), vec![vec![1, 2, 3]]);
    assert_eq!(groups_of(&[user(), helper("a"), helper("b")]), Vec::<Vec<usize>>::new(), "two helpers keep the rows that they had");
    assert_eq!(groups_of(&[user(), helper("a")]), Vec::<Vec<usize>>::new());
}

#[test]
fn what_the_helpers_do_themselves_does_not_break_a_group() {
    let items = [user(), helper("a"), step_of("a1", "a"), helper("b"), step_of("b1", "b"), step_of("a2", "a"), helper("c")];
    assert_eq!(groups_of(&items), vec![vec![1, 3, 6]], "the calls that are steps of a helper are inside it, and between the helpers they are nothing");
}

#[test]
fn an_answer_a_call_of_the_agent_or_the_person_ends_a_group() {
    let items = [user(), helper("a"), helper("b"), said("two so far"), helper("c"), helper("d"), helper("e")];
    assert_eq!(groups_of(&items), vec![vec![4, 5, 6]], "what the agent says between ends the first two, which are too few for a card");
    let items = [user(), helper("a"), helper("b"), helper("c"), read("r"), helper("d"), helper("e"), helper("f")];
    assert_eq!(groups_of(&items), vec![vec![1, 2, 3], vec![5, 6, 7]], "a call of the agent's own is a place of its own between two cards");
    let items = [user(), helper("a"), helper("b"), user(), helper("c")];
    assert_eq!(groups_of(&items), Vec::<Vec<usize>>::new(), "a group never goes over the message of a person");
}

#[test]
fn a_thought_and_a_blank_are_no_break() {
    let items = [user(), helper("a"), Item::Thought("hm".into()), helper("b"), said("  \n"), helper("c")];
    assert_eq!(groups_of(&items), vec![vec![1, 3, 5]]);
}

#[test]
fn the_card_is_the_row_of_the_first_and_the_others_have_none() {
    let items = [user(), helper("a"), helper("b"), helper("c"), said("done")];
    let tree = Tree::of(&items);
    assert_eq!(group_of(&items, &tree, 1), Some(vec![1, 2, 3]));
    assert_eq!((group_of(&items, &tree, 2), group_of(&items, &tree, 3), group_of(&items, &tree, 0), group_of(&items, &tree, 4)), (None, None, None, None));
    assert_eq!(later_members(&items, &tree, 0), vec![false, false, true, true, false], "the second and the third helper are inside the first one's card");
    assert_eq!(later_members(&items, &tree, 1), vec![false, true, true, false], "a tail that begins later is read with the places it begins at");
}

#[test]
fn each_turn_has_the_cards_of_its_own_helpers() {
    let items = [user(), helper("a"), helper("b"), helper("c"), user(), helper("d"), helper("e"), helper("f")];
    let tree = Tree::of(&items);
    assert_eq!(group_of(&items, &tree, 1), Some(vec![1, 2, 3]));
    assert_eq!(group_of(&items, &tree, 5), Some(vec![5, 6, 7]));
    assert_eq!(later_members(&items, &tree, 4), vec![false, false, true, true]);
}

#[test]
fn a_stage_that_codex_tells_of_a_helper_that_began_is_no_helper() {
    let tool = |title: &str| match call("x", title, SUBAGENT, None, None, ToolState::Running) {
        Item::Tool(tool) => tool,
        _ => unreachable!(),
    };
    assert!(begins_a_helper(&tool("Task")), "a call that says only that it started one is one");
    assert!(begins_a_helper(&tool("Read the parser")));
    assert!(begins_a_helper(&tool("Start subagent worker")));
    assert!(!begins_a_helper(&tool("Interact with subagent worker")), "what it came to is not a helper");
    assert!(!begins_a_helper(&tool("Complete subagent worker")));
    let read = match read("r") {
        Item::Tool(tool) => tool,
        _ => unreachable!(),
    };
    assert!(!begins_a_helper(&read));
}

#[test]
fn a_helper_stands_as_its_call_says_and_what_a_session_told_again_is_not_known() {
    assert_eq!(Mood::of(ToolState::Running, false, false), Mood::Working);
    assert_eq!(Mood::of(ToolState::Done, false, false), Mood::Done);
    assert_eq!(Mood::of(ToolState::Failed, false, false), Mood::Failed);
    assert_eq!(Mood::of(ToolState::Stopped, false, false), Mood::Stopped);
    assert_eq!(Mood::of(ToolState::Running, false, true), Mood::Stopped, "this window sent its stop");
    assert_eq!(Mood::of(ToolState::Running, true, false), Mood::Unreadable, "a call told again that was never told to end: its state is not known");
    assert_eq!(Mood::of(ToolState::Done, true, false), Mood::Done, "one that was told to end is as it was told");
}

#[test]
fn the_ones_that_work_and_the_ones_that_failed_are_always_in_sight_and_the_rest_fills_what_is_left() {
    use Mood::{Done, Failed, Working};
    assert_eq!(arrange(&[Done, Done, Working, Done, Done, Working], IN_SIGHT), (vec![2, 5, 0, 1], vec![3, 4]), "two work, two of the four done are in sight, the others fold");
    assert_eq!(arrange(&[Working; 6], IN_SIGHT), (vec![0, 1, 2, 3, 4, 5], Vec::new()), "six at work are all in sight: the card is as long as the work");
    assert_eq!(arrange(&[Failed, Done, Done, Done, Done, Done], IN_SIGHT), (vec![0, 1, 2, 3], vec![4, 5]), "a failure is in sight, and the rest fill what is left");
    assert_eq!(arrange(&[Done, Done, Done], IN_SIGHT), (vec![0, 1, 2], Vec::new()), "a card of three that are over folds nothing");
    assert_eq!(arrange(&[Done; 6], IN_SIGHT), (vec![0, 1, 2, 3], vec![4, 5]));
}

#[test]
fn the_head_says_started_while_any_works_and_ran_when_none_does() {
    let working = head_words(6, 2, 0, 0, None);
    assert_eq!((working.title.as_str(), working.states.len(), working.note.as_deref()), ("Started 6 helpers", 0, Some("2 working")));
    let over = head_words(6, 0, 0, 0, None);
    assert_eq!((over.title.as_str(), over.note), ("Ran 6 helpers", None));
    assert_eq!(head_words(1, 1, 0, 0, None).title, "Started 1 helper");
}

#[test]
fn a_failure_is_in_the_head_at_once_even_while_the_others_work() {
    let words = head_words(6, 3, 1, 0, Some("12s"));
    assert_eq!(words.title, "Started 6 helpers");
    assert_eq!(words.states, vec!["1 failed".to_string()]);
    assert_eq!(words.note.as_deref(), Some("3 working \u{b7} 12s"), "how many work and for how long, after the title");
    assert_eq!(words.said(), "Started 6 helpers 1 failed 3 working \u{b7} 12s");
    let over = head_words(6, 0, 2, 0, Some("40s"));
    assert_eq!((over.title.as_str(), over.states, over.note.as_deref()), ("Ran 6 helpers", vec!["2 failed".to_string()], Some("40s")));
}

#[test]
fn a_state_that_cannot_be_read_says_so_and_is_not_guessed() {
    let words = head_words(3, 0, 0, 1, None);
    assert_eq!(words.states, vec!["status unavailable".to_string()]);
    assert_eq!(words.title, "Ran 3 helpers", "none of them is known to work");
}

#[test]
fn the_pile_of_marks_is_no_wider_than_the_room_of_the_sign() {
    // Three faces side by side were 30 points wide in a room of 16: they stood out of it on both sides and lay over the first letter of the title.
    let room = crate::chat_ui::thread_card::SIGN;
    for helpers in [FROM, FROM + 1, 12] {
        assert!(crate::mark::stack::width(PILE, helpers) <= room, "{helpers} helpers: the pile is {} wide in a room of {room}", crate::mark::stack::width(PILE, helpers));
    }
    assert_eq!(crate::mark::stack::shown(12), 3, "the pile has three cards however many helpers there are");
}
