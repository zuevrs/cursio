//! What is typed in the two lines of new background work and not added (`Unsent`, `whose_of`): it waits for the assistant, the Project and the binding of its own Thread that it was typed for, is given
//! back to those once and to nothing else, and is gone when a person cancels. Plain values of the test's own; no window, no agent.

use super::*;
use crate::assistants::opening::start_over;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::assistants::{of_project, place, store_at};
use crate::workspace::assistants_tests::tie;
use std::path::Path;

fn assistant() -> AssistantId {
    AssistantId::fresh(|_| false).expect("an id")
}

fn binding() -> BindingId {
    BindingId::fresh(|_| false).expect("an id")
}

fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

fn whose(assistant: &AssistantId, project: &ProjectId, binding: &BindingId) -> Whose {
    Whose { assistant: assistant.clone(), project: project.clone(), binding: binding.clone() }
}

fn words(when: &str, what: &str) -> Option<(String, String)> {
    Some((when.to_string(), what.to_string()))
}

#[test]
fn what_was_typed_comes_back_once_for_the_same_assistant_project_and_binding_and_for_nothing_else() {
    let (mira, nora) = (assistant(), assistant());
    let (one, two) = (project("/projects/one"), project("/projects/two"));
    let (first, second) = (binding(), binding());
    let mut unsent = Unsent::default();
    unsent.set_aside(whose(&mira, &one, &first), "every 2h", "Look at the build");

    for (other, why) in [
        (whose(&nora, &one, &first), "another assistant"),
        (whose(&mira, &two, &first), "another Project"),
        (whose(&mira, &one, &second), "a Thread that was begun over again"),
    ] {
        assert_eq!(unsent.take(&other), None, "not given to {why}");
    }
    assert_eq!(unsent.take(&whose(&mira, &one, &first)), words("every 2h", "Look at the build"), "what it was typed for has it, as it was typed");
    assert_eq!(unsent.take(&whose(&mira, &one, &first)), None, "and only once");
}

#[test]
fn empty_lines_keep_nothing_and_let_go_of_what_was_kept_and_one_line_of_two_is_enough() {
    let (mira, one, first) = (assistant(), project("/projects/one"), binding());
    let key = whose(&mira, &one, &first);
    let mut unsent = Unsent::default();

    unsent.set_aside(key.clone(), "every 2h", "Look at the build");
    unsent.set_aside(key.clone(), "  ", "");
    assert_eq!(unsent.take(&key), None, "lines that were emptied are not brought back as they were");
    unsent.set_aside(key.clone(), "", "   ");
    assert_eq!(unsent.take(&key), None, "and lines that say nothing keep nothing");

    unsent.set_aside(key.clone(), "", "Look at the build");
    assert_eq!(unsent.take(&key), words("", "Look at the build"), "one line is enough, and the other stays empty");

    unsent.set_aside(key.clone(), "every 1h", "first words");
    unsent.set_aside(key.clone(), "every 2h", "later words");
    assert_eq!(unsent.take(&key), words("every 2h", "later words"), "what was typed last is what is kept");
}

#[test]
fn no_more_than_the_most_is_kept_and_the_oldest_goes_first() {
    let (mira, one) = (assistant(), project("/projects/one"));
    let keys: Vec<Whose> = (0..=MOST_UNSENT).map(|_| whose(&mira, &one, &binding())).collect();
    let mut unsent = Unsent::default();
    for (at, key) in keys.iter().enumerate() {
        unsent.set_aside(key.clone(), "every 2h", &format!("brief {at}"));
    }
    assert_eq!(unsent.take(&keys[0]), None, "the oldest was let go of to make room");
    for (at, key) in keys.iter().enumerate().skip(1) {
        assert_eq!(unsent.take(key), words("every 2h", &format!("brief {at}")), "number {at} is kept");
    }
}

#[test]
fn cancelling_lets_go_of_what_was_kept_for_that_assistant_in_every_project_and_for_no_other() {
    let (mira, nora) = (assistant(), assistant());
    let (one, two) = (project("/projects/one"), project("/projects/two"));
    let (mira_one, mira_two, nora_one) = (whose(&mira, &one, &binding()), whose(&mira, &two, &binding()), whose(&nora, &one, &binding()));
    let mut unsent = Unsent::default();
    for key in [&mira_one, &mira_two, &nora_one] {
        unsent.set_aside(key.clone(), "every 2h", "Look at the build");
    }

    unsent.forget(&mira);
    assert_eq!((unsent.take(&mira_one), unsent.take(&mira_two)), (None, None), "none of Mira's is left, in either Project");
    assert_eq!(unsent.take(&nora_one), words("every 2h", "Look at the build"), "and what was kept for Nora is not touched");
}

#[test]
fn automation_drafts_use_a_project_key_until_a_thread_binding_takes_over() {
    let home = TestHome::new("whose-of");
    let root = std::fs::canonicalize(home.project()).expect("the project is there");
    let people = store_at(&place("whose-of"));
    let mira = people.create(of_project("Mira", &root.to_string_lossy())).expect("Mira is made");
    let nora = people.create(of_project("Nora", &root.to_string_lossy())).expect("Nora is made");
    let at = ProjectId::of("", &root);
    let binding_of = |who: &AssistantId| people.read().binding_of(who, Part::Talks, &at).map(|one| one.id.clone());

    assert_eq!(whose_of(&people.read(), &mira, None), None, "with no Project there are no lines");
    // Before the first Thread, an Automation gets a stable draft key without creating a binding.
    let draft = whose_of(&people.read(), &mira, Some(&at)).expect("Mira has a Project grant");
    assert_eq!(draft, whose(&mira, &at, &draft.binding));
    assert_eq!(whose_of(&people.read(), &mira, Some(&at)), Some(draft.clone()));
    assert_eq!(binding_of(&mira), None);

    tie(&people, &mira, &root, "claude", "mira-thread");
    let first = binding_of(&mira).expect("Mira's Thread is tied");
    assert_ne!(first, draft.binding);
    assert_eq!(whose_of(&people.read(), &mira, Some(&at)), Some(whose(&mira, &at, &first)), "once it is, the lines are for that binding");
    assert_eq!(making_of(&people.read(), &mira, Some(&at)), Making::Ready(at.clone()), "exactly where work can be added");
    let other = whose_of(&people.read(), &nora, Some(&at)).expect("Nora has her own grant");
    assert_eq!(other, whose(&nora, &at, &other.binding));
    assert_ne!(other.binding, draft.binding);
    let elsewhere = project("/no/such/project");
    assert_eq!(whose_of(&people.read(), &mira, Some(&elsewhere)), None, "no grant in that Project");

    // The Thread is begun over again: the lines of the Thread before it are not the lines of this one.
    let mut unsent = Unsent::default();
    unsent.set_aside(whose(&mira, &at, &first), "every 2h", "Look at the build");
    start_over(&people, &mira, &first).expect("the Thread is closed");
    let closed = whose_of(&people.read(), &mira, Some(&at)).expect("closing the Thread keeps the grant");
    assert_ne!(closed.binding, first);
    assert_eq!(unsent.take(&closed), None, "the closed Thread keeps its own draft");
    tie(&people, &mira, &root, "claude", "mira-thread-again");
    let second = binding_of(&mira).expect("Mira's new Thread is tied");
    assert_ne!(first, second, "it is another binding");
    let now = whose_of(&people.read(), &mira, Some(&at)).expect("the new Thread has lines");
    assert_eq!(now, whose(&mira, &at, &second));
    assert_eq!(unsent.take(&now), None, "what was typed for the Thread before it is not given to this one");
}
