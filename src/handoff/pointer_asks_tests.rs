//! The first message of a Thread that was continued (`first_prompt`) is a pointer to an earlier brief, not something that a person asked
//! (`build80_thread_first_seams`, u2). A Thread that has gone on with another agent and then with a third has that pointer in its rows, and the
//! brief of the second switch must not count it among the asks or list it among the last of them: it stands for the asks above it.

use super::*;
use std::path::Path;

fn asked(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn brief_of(items: &[Item]) -> Brief {
    Brief::from(&View { origin: Origin::default(), items, changed: &[] })
}

fn pointer() -> String {
    first_prompt("Alpha", "/work/app", Where::File(Path::new("/data/handoffs/one.md")))
}

#[test]
fn a_pointer_to_an_earlier_brief_is_not_counted_among_what_the_person_asked() {
    let items = [asked("Refactor the parser"), Item::Said("Done.".to_string()), asked(&pointer()), Item::Said("Carrying on.".to_string()), asked("Now the lexer")];
    let brief = brief_of(&items);
    assert_eq!(brief.asks, 2, "two things were asked, and the pointer is not one of them");
    assert_eq!(brief.goal, "Refactor the parser", "the goal is the first thing that was asked");
    assert_eq!(brief.asked, ["Refactor the parser", "Now the lexer"], "the last asks do not hold the pointer");
}

#[test]
fn a_pointer_with_the_brief_inside_it_is_left_out_the_same_way() {
    let inline = first_prompt("Alpha", "/work/app", Where::Inline("# Handoff brief\n\n## Goal\n\nRefactor the parser\n"));
    let items = [asked("Refactor the parser"), asked(&inline), asked("Now the lexer")];
    let brief = brief_of(&items);
    assert_eq!((brief.asks, brief.asked.len()), (2, 2), "{:?}", brief.asked);
    assert!(brief.asked.iter().all(|ask| !ask.contains("You are continuing work")), "{:?}", brief.asked);
}

#[test]
fn a_pointer_that_is_the_first_thing_a_log_has_stays_what_it_was_for_the_goal() {
    // A Thread that holds no rows of the work before it (they were never there) has nothing else that says where the work came from.
    let items = [asked(&pointer()), Item::Said("Carrying on.".to_string())];
    let brief = brief_of(&items);
    assert_eq!(brief.asks, 1);
    assert!(brief.goal.starts_with("You are continuing work that was started in Alpha"), "{}", brief.goal);
}

#[test]
fn what_a_person_typed_is_still_what_was_asked_even_if_it_begins_like_a_pointer() {
    let items = [asked("Refactor the parser"), asked("You are continuing work that was started in the old way, so go on")];
    let brief = brief_of(&items);
    assert_eq!(brief.asks, 2);
    assert_eq!(brief.asked.len(), 2);
}
