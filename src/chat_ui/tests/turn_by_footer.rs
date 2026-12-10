//! Which rows the card at the end of a turn is of. A turn is what lies between two footers (`chat::run_of`): a message that the person sends into a turn that is at work is a part of it, and
//! what the agent did before the message is still what the card lists and what `Undo all` puts back (the checkpoint of the turn was taken when its first message began it); a turn that the agent
//! goes on with by itself after a footer has no message at all, and it is not the turn that the footer ended. Where no footer comes before a turn (the first of a Thread, and what was told again
//! from a session) the last message of the person begins it.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

/// A call that wrote `path` and added `lines` lines to it.
fn wrote(id: &str, path: &str, lines: usize) -> Item {
    let mut details = vec![Detail::File(path.into())];
    details.extend((0..lines).map(|n| Detail::Added(format!("line {n}"))));
    Item::Tool(Tool { id: id.into(), title: "Write".into(), kind: "edit".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// The files of the card of the turn that the footer at `footer` ends, with what went in.
fn card(items: &[Item], footer: usize) -> Vec<(String, usize)> {
    turn_edits(items, footer, "").into_iter().map(|file| (file.path, file.added)).collect()
}

/// A turn that is over, for another to come after it.
fn a_turn_before() -> Vec<Item> {
    vec![user("one"), wrote("0", "src/old.rs", 1), footer()]
}

#[test]
fn a_message_that_was_taken_into_the_turn_does_not_take_what_came_before_it_off_the_card() {
    let mut items = a_turn_before();
    items.extend([user("fix a"), wrote("1", "src/a.rs", 2), user("and b too"), wrote("2", "src/b.rs", 3), footer()]);
    let end = items.len() - 1;
    assert_eq!(card(&items, end), [("src/a.rs".to_string(), 2), ("src/b.rs".to_string(), 3)], "the card lists the work of the whole turn, as `Undo all` puts back the whole of it");
    assert_eq!(turn_counts(&items, end, ""), vec![("src/a.rs", 2, 0), ("src/b.rs", 3, 0)], "the count that tells whether the card changed says the same");
    assert!(cards::turn_touches_files(&items, end, ""));
    // Work that was all done before the message came is the turn's work still.
    let mut before_only = a_turn_before();
    before_only.extend([user("fix a"), wrote("1", "src/a.rs", 2), user("never mind"), footer()]);
    let end = before_only.len() - 1;
    assert!(cards::turn_touches_files(&before_only, end, ""), "a card for the work that came before the message");
    assert_eq!(card(&before_only, end), [("src/a.rs".to_string(), 2)]);
}

#[test]
fn a_turn_that_the_agent_goes_on_with_by_itself_has_a_card_of_its_own_work_and_the_turn_before_keeps_its_own() {
    let items = vec![user("fix a"), wrote("1", "src/a.rs", 2), footer(), wrote("2", "src/b.rs", 3), footer()];
    assert_eq!(card(&items, 2), [("src/a.rs".to_string(), 2)]);
    assert_eq!(card(&items, 4), [("src/b.rs".to_string(), 3)], "what the first turn did is not put on the card of the second");
    assert_eq!(turn_counts(&items, 4, ""), vec![("src/b.rs", 3, 0)]);
    // A turn of its own that changed nothing has no card, whatever the turn before it did.
    let quiet = vec![user("fix a"), wrote("1", "src/a.rs", 2), footer(), Item::Said("all well".into()), footer()];
    assert!(!cards::turn_touches_files(&quiet, 4, ""));
    assert!(card(&quiet, 4).is_empty());
}

#[test]
fn work_told_between_two_turns_is_not_put_on_the_card_of_the_turn_that_a_message_begins_after_it() {
    // The checkpoint of a turn is taken when its message begins it, so what was done before that is no part of what the card lists and `Undo all` puts back.
    let items = vec![user("a"), wrote("1", "src/a.rs", 1), footer(), wrote("2", "src/between.rs", 5), user("b"), wrote("3", "src/b.rs", 2), footer()];
    assert_eq!(card(&items, 6), [("src/b.rs".to_string(), 2)]);
}

#[test]
fn where_no_footer_comes_before_a_turn_the_last_message_of_the_person_begins_it() {
    // What was told again from a session has no footers: each message of the person begins a turn there.
    let told_again = vec![user("old"), wrote("1", "src/old.rs", 1), user("new"), wrote("2", "src/new.rs", 4), footer()];
    assert_eq!(card(&told_again, 4), [("src/new.rs".to_string(), 4)]);
    // The end of the items stands for the end of a turn, and the footer that is last of them is that turn's own.
    assert_eq!(card(&told_again, told_again.len() + 40), card(&told_again, 4));
    let two = vec![user("a"), wrote("1", "src/a.rs", 1), footer(), user("b"), wrote("2", "src/b.rs", 2), footer()];
    assert_eq!(card(&two, two.len() + 40), card(&two, 5), "the last turn of two");
    assert_eq!(card(&two, 5), [("src/b.rs".to_string(), 2)]);
}

#[test]
fn the_plan_of_a_turn_that_took_a_message_in_is_the_plan_it_began_with() {
    let plan = Item::Plan(vec![crate::acp::Step { what: "Fix the parser".into(), status: crate::acp::StepStatus::Doing }]);
    let mut items = a_turn_before();
    items.extend([user("fix it"), plan, wrote("1", "src/parser.rs", 1), user("and the lexer"), wrote("2", "src/lexer.rs", 1), footer()]);
    let end = items.len() - 1;
    assert_eq!(govern::plan_words(&items, end, &[]), vec!["Fix the parser".to_string()], "a change after the message is read against the plan that the turn began with");
}
