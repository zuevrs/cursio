//! What a new assistant needs before it is made, and the one Project that an assistant with none is allowed after it was made: real folders in a scratch place, stand-in agents, nothing
//! started.

use super::Fault;
use super::fixtures::{place, store_at};
use super::record::Scope;
use super::sheet::{Fields, Form, Missing, Reach, allow, save};
use std::path::PathBuf;

fn folders(tag: &str) -> (PathBuf, PathBuf) {
    let top = crate::testkit::scratch::fresh(&format!("assistants-allow-{tag}"));
    let (one, two) = (top.join("one").join("cursio"), top.join("two").join("cursio"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root).unwrap();
    }
    (one, two)
}

fn fields(reach: Reach, folders: &[&PathBuf]) -> Fields {
    Fields { name: "ada".into(), agent: "claude".into(), folders: folders.iter().map(|folder| (*folder).clone()).collect(), ..Fields::empty(reach, None) }
}

#[test]
fn a_new_assistant_of_either_kind_needs_a_project_and_a_changed_one_does_not() {
    let (one, _) = folders("missing");
    for reach in [Reach::Personal, Reach::Project] {
        assert_eq!(fields(reach, &[]).missing_in(&Form::New), Some(Missing::Project), "{reach:?}: one that is allowed nowhere cannot be opened");
        assert_eq!(fields(reach, &[&one]).missing_in(&Form::New), None, "{reach:?}");
    }
    let id = super::id::AssistantId::parse(&format!("asst-{}", "0".repeat(32))).expect("the shape of an id");
    let edit = Form::Edit { id, seen: 1 };
    assert_eq!(fields(Reach::Personal, &[]).missing_in(&edit), None, "taking every Project back is something a person may mean");
    let nameless = Fields { name: String::new(), ..fields(Reach::Personal, &[]) };
    assert_eq!(nameless.missing_in(&Form::New), Some(Missing::Name), "the name is asked for first, as before");
}

#[test]
fn one_project_is_allowed_to_an_assistant_that_has_none_and_nothing_else_of_it_changes() {
    let (one, two) = folders("allow");
    let store = store_at(&place("allow"));
    let id = save(&store, &Form::New, &fields(Reach::Personal, &[]), "").unwrap();
    let before = store.read().get(&id).unwrap().clone();
    assert!(before.allowed.is_empty());

    assert_eq!(allow(&store, &id, &two).unwrap(), id);
    let after = store.read().get(&id).unwrap().clone();
    assert_eq!(after.allowed.len(), 1, "exactly the one that was named");
    assert_eq!(PathBuf::from(&after.allowed[0].root), std::fs::canonicalize(&two).unwrap_or(two.clone()), "and it is the second folder of the same name, not the first");
    assert_eq!((&after.name, &after.role, &after.talks, &after.scope), (&before.name, &before.role, &before.talks, &before.scope));
    assert!(store.read().usable_in("", &two).len() == 1 && store.read().usable_in("", &one).is_empty(), "the other folder of the same name is no leave");
}

#[test]
fn allowing_the_same_project_twice_is_one_grant_and_asks_nothing_more() {
    let (one, _) = folders("twice");
    let store = store_at(&place("twice"));
    let id = save(&store, &Form::New, &fields(Reach::Personal, &[]), "").unwrap();
    allow(&store, &id, &one).unwrap();
    let once = store.read().get(&id).unwrap().revision;
    allow(&store, &id, &one).unwrap();
    assert_eq!(store.read().get(&id).unwrap().allowed.len(), 1);
    assert_eq!(store.read().get(&id).unwrap().revision, once, "what is so already is not written again");
}

#[test]
fn a_projects_own_assistant_and_one_that_was_put_away_are_not_allowed_anything() {
    let (one, two) = folders("refused");
    let store = store_at(&place("refused"));
    let own = save(&store, &Form::New, &fields(Reach::Project, &[&one]), "").unwrap();
    assert!(matches!(allow(&store, &own, &two), Err(Fault::Scope(_))), "its one Project is for good");
    assert!(matches!(store.read().get(&own).unwrap().scope, Scope::Project { .. }));
    assert_eq!(store.read().get(&own).unwrap().allowed.len(), 1);

    let named = Fields { name: "ben".into(), ..fields(Reach::Personal, &[]) };
    let away = save(&store, &Form::New, &named, "").unwrap();
    let seen = store.read().get(&away).unwrap().revision;
    store.archive(&away, seen).unwrap();
    assert!(matches!(allow(&store, &away, &one), Err(Fault::Archived(_))));
}

#[test]
fn a_folder_that_is_gone_is_refused_and_writes_nothing() {
    let (one, _) = folders("gone");
    let store = store_at(&place("gone"));
    let id = save(&store, &Form::New, &fields(Reach::Personal, &[]), "").unwrap();
    let before = store.read().get(&id).unwrap().revision;
    std::fs::remove_dir_all(&one).unwrap();
    assert!(matches!(allow(&store, &id, &one), Err(Fault::Place(_))));
    assert_eq!(store.read().get(&id).unwrap().revision, before);
}
