//! Where background work can be added, and what it is called (`making_of`, `name_of`): a Project counts only once the assistant has had its own Thread there, and the name of what is added is the first words
//! of what it does. Plain records of the test's own; no window, no agent.

use super::*;
use crate::assistants::record::Draft;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::assistants::{of_project, place, seat, store_at};
use crate::workspace::assistants_tests::tie;

#[test]
fn work_can_be_added_only_in_a_project_where_the_assistant_has_had_its_own_thread() {
    let home = TestHome::new("making-of");
    let root = std::fs::canonicalize(home.project()).expect("the project is there");
    let people = store_at(&place("making-of"));
    let mira = people.create(Draft { works: Some(seat("codex")), ..of_project("Mira", &root.to_string_lossy()) }).expect("Mira is made");
    let nora = people.create(of_project("Nora", &root.to_string_lossy())).expect("Nora is made");
    let project = ProjectId::of("", &root);

    assert_eq!(making_of(&people.read(), &mira, None), Making::NoProject, "with no Project there is nothing to make it in");
    assert_eq!(making_of(&people.read(), &mira, Some(&project)), Making::NotYet, "before the first Thread nothing is guessed");

    tie(&people, &mira, &root, "claude", "mira-thread");
    assert_eq!(making_of(&people.read(), &mira, Some(&project)), Making::Ready(project.clone()), "after it, it can be made");
    assert_eq!(making_of(&people.read(), &nora, Some(&project)), Making::NotYet, "and another assistant of the same Project has still not talked there");
    let elsewhere = ProjectId::of("", std::path::Path::new("/no/such/project"));
    assert_eq!(making_of(&people.read(), &mira, Some(&elsewhere)), Making::NotYet, "and in a Project where it has not talked, it still cannot");
}

#[test]
fn a_name_is_the_first_words_of_what_it_does_on_one_line_and_no_word_is_cut_in_half() {
    assert_eq!(name_of("  Look at\nwhat  changed\tand say.  "), "Look at what changed and say.", "one line, with single blanks");
    assert_eq!(name_of(""), "");

    let long = "Look at what changed since yesterday and say whether any of it needs a person to read it before noon";
    let name = name_of(long);
    assert!(long.starts_with(&name) && name.chars().count() <= MOST_NAME, "it is the start of what was said and not too long: {name:?}");
    assert!(long[name.len()..].starts_with(' '), "and it ends where a word ends: {name:?}");

    assert_eq!(name_of(&"x".repeat(200)).chars().count(), MOST_NAME, "a single long word has no end of a word to stop at, so it is cut at a letter");
    let family = "\u{1F469}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    assert_eq!(name_of(&family.repeat(40)), family.repeat(8), "a cut never tears one: eight whole families are 56 of the 60 letters");
}
