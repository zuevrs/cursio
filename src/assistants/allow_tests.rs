//! What a new assistant needs before it is made, and the one Project that an assistant with none is allowed after it was made: real folders in a scratch place, stand-in agents, nothing
//! started.

use super::Fault;
use super::fixtures::{place, store_at};
use super::record::Scope;
use super::id::AssistantId;
use super::sheet::{Fields, Form, Missing, Reach, allow, consequences, may_settle_home, save, settle_home};
use super::store::is_home;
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

// MENDED TO THE NEW FACT: a new personal assistant needed a Project, for one that was allowed nowhere could not be opened. It needs none now: where none is chosen it works in a folder of its own
// (`settle_home`), so it can be talked to with no Project, and a Project's own assistant still needs its Project.
#[test]
fn a_new_personal_assistant_needs_no_project_and_a_projects_own_needs_its_one() {
    let (one, _) = folders("missing");
    assert_eq!(fields(Reach::Personal, &[]).missing(), None, "a personal one with no Project works in a folder of its own");
    assert_eq!(fields(Reach::Project, &[]).missing(), Some(Missing::Project), "a Project's own needs the Project that it belongs to");
    for reach in [Reach::Personal, Reach::Project] {
        assert_eq!(fields(reach, &[&one]).missing(), None, "{reach:?}");
    }
    let nameless = Fields { name: String::new(), ..fields(Reach::Personal, &[]) };
    assert_eq!(nameless.missing(), Some(Missing::Name), "the name is asked for first, as before");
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

#[test]
fn a_personal_assistant_with_no_project_gets_a_folder_of_its_own_that_the_sheet_does_not_show_and_a_change_leaves() {
    let (one, _) = folders("home");
    let store = store_at(&place("home"));
    let id = save(&store, &Form::New, &fields(Reach::Personal, &[]), "").unwrap();
    assert!(store.read().get(&id).unwrap().allowed.is_empty(), "saving allows it nowhere: its folder is made when it is asked for");

    assert!(settle_home(&store, &id).unwrap(), "a folder is made for it");
    let kept = store.read().get(&id).unwrap().clone();
    assert_eq!(kept.allowed.len(), 1, "allowed in that folder and in no other");
    assert!(is_home(&kept.allowed[0].root), "and it is said to be the folder of its own: {}", kept.allowed[0].root);
    let home = PathBuf::from(&kept.allowed[0].root);
    assert!(home.is_dir() && std::fs::read_dir(&home).unwrap().next().is_none(), "it is there, and empty");
    let real_one = std::fs::canonicalize(&one).unwrap();
    assert!(!home.starts_with(&real_one) && !real_one.starts_with(&home), "it lies in none of the person's folders");
    assert!(store.read().usable_in("", &home).len() == 1 && store.read().usable_in("", &one).is_empty(), "it may be used there and in no Project");
    assert!(!settle_home(&store, &id).unwrap(), "asked again, it has one: nothing is made");
    assert_eq!(store.read().get(&id).unwrap().revision, kept.revision, "and nothing is written");

    // The sheet of a change is made without it, and a change of the Projects leaves it where it is.
    let sheet = Fields::of(&kept);
    assert!(sheet.folders.is_empty(), "the sheet shows no Project: {:?}", sheet.folders);
    let edit = Form::Edit { id: id.clone(), seen: kept.revision };
    assert!(consequences(&store.read(), &edit, &sheet).is_empty(), "keeping what it has says nothing of its folder");
    let with_one = Fields { folders: vec![one.clone()], ..sheet };
    save(&store, &edit, &with_one, "").unwrap();
    let after = store.read().get(&id).unwrap().clone();
    assert_eq!(after.allowed.len(), 2, "the Project is allowed and its folder of its own stays");
    assert!(after.allowed.iter().any(|have| is_home(&have.root)));
    let again = Form::Edit { id: id.clone(), seen: after.revision };
    save(&store, &again, &Fields { folders: Vec::new(), ..with_one }, "").unwrap();
    let last = store.read().get(&id).unwrap().clone();
    assert!(last.allowed.len() == 1 && is_home(&last.allowed[0].root), "the Project is taken back and its folder of its own stays: {:?}", last.allowed);
}

#[test]
fn a_folder_of_its_own_is_made_only_for_a_personal_assistant_in_use_that_is_allowed_nowhere() {
    let (one, _) = folders("home-kinds");
    let store = store_at(&place("home-kinds"));
    let own = save(&store, &Form::New, &fields(Reach::Project, &[&one]), "").unwrap();
    assert!(!settle_home(&store, &own).unwrap(), "a Project's own has its Project");
    let in_a_project = save(&store, &Form::New, &Fields { name: "ben".into(), ..fields(Reach::Personal, &[&one]) }, "").unwrap();
    assert!(!settle_home(&store, &in_a_project).unwrap(), "one that is allowed in a Project needs none");
    let away = save(&store, &Form::New, &Fields { name: "cy".into(), ..fields(Reach::Personal, &[]) }, "").unwrap();
    let seen = store.read().get(&away).unwrap().revision;
    store.archive(&away, seen).unwrap();
    assert!(!settle_home(&store, &away).unwrap(), "one that was put away is not given anything");
    assert!(store.read().get(&away).unwrap().allowed.is_empty());
    let nobody = AssistantId::parse(&format!("asst-{}", "9".repeat(32))).expect("the shape of an id");
    assert!(matches!(settle_home(&store, &nobody), Err(Fault::Unknown(_))), "and none that is not there");
}

// An older assistant whose person took its Project back is allowed nowhere. The folder of its own is the one place it is given then: the Project stays taken back, and the assistant is given no
// second folder of its own once it has one.
#[test]
fn a_folder_of_its_own_brings_back_no_project_that_was_taken_back() {
    let (one, _) = folders("home-taken");
    let store = store_at(&place("home-taken"));
    let id = save(&store, &Form::New, &fields(Reach::Personal, &[&one]), "").unwrap();
    let held = store.read().get(&id).unwrap().clone();
    let project = held.allowed[0].project.clone();
    assert!(!may_settle_home(&held), "allowed in a Project, it has a place to work");

    let edit = Form::Edit { id: id.clone(), seen: held.revision };
    save(&store, &edit, &Fields { folders: Vec::new(), ..Fields::of(&held) }, "").unwrap();
    let nowhere = store.read().get(&id).unwrap().clone();
    assert!(nowhere.allowed.is_empty() && may_settle_home(&nowhere), "taken back, it is allowed nowhere and may be given a folder of its own");

    assert!(settle_home(&store, &id).unwrap(), "a folder is made for it");
    let kept = store.read().get(&id).unwrap().clone();
    assert!(kept.allowed.len() == 1 && is_home(&kept.allowed[0].root), "allowed in that folder and in no other: {:?}", kept.allowed);
    assert!(!kept.allowed.iter().any(|have| have.project == project), "the Project that was taken back is not allowed again");
    assert!(store.read().usable_in("", &one).is_empty(), "and it may not be used there");
    assert!(!may_settle_home(&kept), "it has a place to work now: no second folder is made");
}

#[test]
fn a_folder_of_its_own_is_told_by_where_it_lies_and_is_named_by_the_name_without_its_separators() {
    let store = store_at(&place("home-name"));
    let id = AssistantId::parse(&format!("asst-{}", "1".repeat(32))).expect("the shape of an id");
    for (name, leaf) in [("Ada", "Ada"), ("a/b", "ab"), ("..", "Assistant"), ("   ", "Assistant"), ("Ünï", "Ünï"), ("", "Assistant")] {
        let home = store.home_of(&id, name);
        assert!(is_home(&home.to_string_lossy()), "{name:?} gives a folder of its own: {home:?}");
        assert_eq!(home.file_name().and_then(|found| found.to_str()), Some(leaf), "{name:?}");
        assert_eq!(home.parent().and_then(|up| up.file_name()).and_then(|found| found.to_str()), Some(id.as_str()), "one folder under its id, whatever the name has in it");
    }
    for root in ["/home/me/Projects/cursio", "/x/assistant-homes/Ada", "/x/assistant-homes", ""] {
        assert!(!is_home(root), "{root:?} is no folder of its own");
    }
}
