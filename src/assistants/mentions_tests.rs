//! What an `@` offers of the assistants: those that can be handed something from this folder, the two of one name told apart, the one that was named in full and cannot be chosen with its reason,
//! and nobody for a name that an assistant had once.

use super::agent::{Facts, Next, Part, Why};
use super::boundary::Denied;
use super::boundary;
use super::fixtures::{health, personal, place, seat, signed_in, store_at};
use super::id::AssistantId;
use super::mentions::{Unusable, choices};
use super::record::{Draft, Scope};
use super::sheet::Reach;
use super::store::Store;
use std::path::{Path, PathBuf};

/// The assistant of the Project at `root`, whose folder is named as the system really has it.
fn project_assistant(store: &Store, name: &str, root: &Path) -> AssistantId {
    let one = boundary::grant("", root, 1).unwrap();
    store.create(Draft { scope: Scope::Project { project: one.project.clone() }, allowed: vec![one], ..personal(name) }).unwrap()
}

/// Two Project folders, each with a `src`, and a store with: a personal assistant allowed in the first, the first's own and the second's own.
fn world(tag: &str) -> (Store, PathBuf, PathBuf) {
    let top = crate::testkit::scratch::fresh(&format!("assistants-mentions-{tag}"));
    let (one, two) = (top.join("one"), top.join("two"));
    for root in [&one, &two] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let store = store_at(&place(&format!("mentions-{tag}")));
    let personal_one = store.create(personal("Reviewer")).unwrap();
    store.allow_folder(&personal_one, 1, &one).unwrap();
    project_assistant(&store, "Tester", &one);
    project_assistant(&store, "Writer", &two);
    (store, one, two)
}

fn ready(one: &super::record::Assistant) -> super::agent::Standing {
    one.standing(Part::Talks, &Facts::default())
}

fn names(rows: &[super::mentions::Choice]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn an_empty_word_lists_the_assistants_that_can_be_handed_something_here_and_no_other() {
    let (store, one, two) = world("here");
    let read = store.read();
    let here = choices(&read, "", &one.join("src"), "", ready);
    assert_eq!(names(&here), ["Reviewer", "Tester"], "the personal one that was allowed here, and this Project's own; the other Project's is not for this folder");
    let there = choices(&read, "", &two, "", ready);
    assert_eq!(names(&there), ["Writer"], "the personal one was never allowed in the second Project");
    assert!(choices(&read, "", &one, "", ready).iter().all(|row| row.unusable.is_none()));
}

#[test]
fn a_start_of_a_name_narrows_the_list_as_a_person_types_it() {
    let (store, one, _) = world("typed");
    let read = store.read();
    assert_eq!(names(&choices(&read, "", &one, "re", ready)), ["Reviewer"]);
    assert_eq!(names(&choices(&read, "", &one, "RE", ready)), ["Reviewer"], "case does not count");
    assert_eq!(names(&choices(&read, "", &one, "t", ready)), ["Tester"]);
    assert!(choices(&read, "", &one, "zzz", ready).is_empty());
}

#[test]
fn a_name_typed_in_full_lists_the_one_that_cannot_be_used_here_with_the_reason_and_a_start_of_it_does_not() {
    let (store, one, two) = world("full");
    let read = store.read();
    assert!(choices(&read, "", &one, "wri", ready).is_empty(), "the other Project's assistant is not listed for a start of its name");
    let named = choices(&read, "", &one, "Writer", ready);
    assert_eq!(names(&named), ["Writer"]);
    assert_eq!(named[0].unusable, Some(Unusable::Folder(Denied::NotAllowed)));
    assert!(named[0].unusable.as_ref().unwrap().words().contains("not allowed"), "{:?}", named[0].unusable);
    let rest = choices(&read, "", &two, "Reviewer", ready);
    assert_eq!(rest[0].unusable, Some(Unusable::Folder(Denied::NotAllowed)), "the personal one that was never allowed in this Project");
}

#[test]
fn an_agent_that_cannot_be_used_is_listed_greyed_for_its_whole_name_with_the_one_thing_to_do() {
    let (store, one, _) = world("agent");
    let read = store.read();
    let off = Facts { switched_off: true, ..Facts::default() };
    let rows = choices(&read, "", &one, "", |assistant| assistant.standing(Part::Talks, &off));
    assert!(rows.is_empty(), "a start of a name lists only what can be chosen");
    let rows = choices(&read, "", &one, "tester", |assistant| assistant.standing(Part::Talks, &off));
    match rows[0].unusable.as_ref() {
        Some(Unusable::Agent(stop)) => assert_eq!((&stop.why, stop.next), (&Why::SwitchedOff, Next::TurnOn)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_of_one_name_that_can_both_be_reached_are_both_listed_and_told_apart() {
    let (store, one, _) = world("twins");
    let twin = project_assistant(&store, "Reviewer", &one);
    let read = store.read();
    let rows = choices(&read, "", &one, "reviewer", ready);
    assert_eq!(rows.len(), 2, "none is taken for the person");
    assert!(rows.iter().all(|row| row.twin));
    assert!(rows.iter().any(|row| row.reach == Reach::Personal) && rows.iter().any(|row| row.reach == Reach::Project && row.id == twin && row.place == "one"));
    assert_eq!(names(&choices(&read, "", &one, "tes", ready)), ["Tester"]);
    assert!(choices(&read, "", &one, "tes", ready).iter().all(|row| !row.twin), "a name of one is not marked");
}

#[test]
fn a_name_that_an_assistant_had_once_lists_nobody_to_choose_and_says_who_is_called_what_now() {
    let (store, one, _) = world("renamed");
    let read = store.read();
    let tester = read.all().iter().find(|one| one.name == "Tester").unwrap();
    store.rename(&tester.id, "Checker", tester.revision).unwrap();
    let read = store.read();
    let rows = choices(&read, "", &one, "Tester", ready);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].unusable, Some(Unusable::Renamed { now: "Checker".into() }));
    assert!(rows[0].unusable.as_ref().unwrap().words().contains("Checker"));
    assert_eq!(names(&choices(&read, "", &one, "che", ready)), ["Checker"]);
}

#[test]
fn an_assistant_that_was_put_away_is_not_offered_and_one_of_another_computer_is_not_for_this_one() {
    let (store, one, _) = world("away");
    let read = store.read();
    let tester = read.all().iter().find(|one| one.name == "Tester").unwrap();
    store.archive(&tester.id, tester.revision).unwrap();
    store.create(Draft { host: "other-computer".into(), ..personal("Remote") }).unwrap();
    let read = store.read();
    assert_eq!(names(&choices(&read, "", &one, "", ready)), ["Reviewer"]);
    assert!(choices(&read, "", &one, "tester", ready).is_empty(), "a name that nobody has now and nobody had once");
    let named = choices(&read, "", &one, "remote", ready);
    assert_eq!(named[0].unusable, Some(Unusable::Folder(Denied::OtherComputer)));
}

#[test]
fn three_stand_in_agents_make_the_same_rows_and_each_names_its_own_card() {
    let top = crate::testkit::scratch::fresh("assistants-mentions-three");
    let one = top.join("one");
    std::fs::create_dir_all(&one).unwrap();
    let store = store_at(&place("mentions-three"));
    for (name, key) in [("Ada", "claude"), ("Bea", "codex"), ("Cy", "omp")] {
        let id = store.create(Draft { talks: seat(key), ..personal(name) }).unwrap();
        store.allow_folder(&id, 1, &one).unwrap();
    }
    let healths: Vec<_> = ["claude", "codex", "omp"].iter().map(|key| health(key, signed_in())).collect();
    let read = store.read();
    let rows = choices(&read, "", &one, "", |one| {
        let own = healths.iter().find(|health| health.vendor.spec().key == one.talks.agent);
        one.standing(Part::Talks, &Facts { health: own, ..Facts::default() })
    });
    assert_eq!(names(&rows), ["Ada", "Bea", "Cy"]);
    let agents: Vec<&str> = rows.iter().map(|row| row.agent.as_str()).collect();
    assert_eq!(agents, ["claude", "codex", "omp"].map(super::lines::agent_name));
    assert!(rows.iter().all(|row| row.unusable.is_none()));
}

#[test]
fn cyrillic_case_resolves_the_same_id_and_keeps_distinct_prefix_matches() {
    let (store, one, _) = world("cyrillic");
    let short = project_assistant(&store, "Алёна", &one);
    let long = project_assistant(&store, "Алёна Тест", &one);
    let read = store.read();
    let rows = choices(&read, "", &one, "аЛЁНА", ready);
    assert_eq!(rows.iter().map(|row| &row.id).collect::<Vec<_>>(), [&short, &long]);
    assert!(rows.iter().all(|row| !row.twin));
    assert!(choices(&read, "", &one, "АлёнаX", ready).is_empty());
}

#[test]
fn explicit_row_survives_dismissal_but_never_redirects_to_the_other_reviewer() {
    use super::handover::{Parcel, confirm, show};

    let (store, one, two) = world("dispatch");
    let project = project_assistant(&store, "Reviewer", &one);
    let read = store.read();
    let rows = choices(&read, "", &one, "rev", ready);
    let parcel = Parcel { words: "check changes".into(), selection: "selected".into(), files: Vec::new() };
    let resolve = |row: &super::mentions::Choice, folder: &Path| {
        let fresh = choices(&store.read(), "", folder, &row.name, ready);
        let id = row.destination.resolve(row.id.as_str(), fresh.iter().map(|other| {
            (other.id.as_str(), &other.destination, other.unusable.is_none())
        }))?;
        AssistantId::parse(id)
    };
    assert_eq!(rows.len(), 2);
    for row in rows.iter().rev() {
        let id = resolve(row, &one).unwrap();
        let preview = show(&read, &id, "", &one, parcel.clone(), &Facts::default()).unwrap();
        drop(preview);
        let reopened = show(&read, &resolve(row, &one).unwrap(), "", &one, parcel.clone(), &Facts::default()).unwrap();
        let target = confirm(&store.read(), &reopened, "", &one, &Facts::default()).unwrap();
        assert_eq!(target.to, row.id);
        assert_eq!(target.message, parcel.message());
        assert!(resolve(row, &two).is_none());
    }
    let chosen = rows.iter().find(|row| row.id == project).unwrap();
    let preview = show(&read, &project, "", &one, parcel.clone(), &Facts::default()).unwrap();
    store.archive(&project, read.get(&project).unwrap().revision).unwrap();
    assert!(resolve(chosen, &one).is_none());
    assert!(confirm(&store.read(), &preview, "", &one, &Facts::default()).is_err());
    let other = rows.iter().find(|row| row.id != project).unwrap();
    assert_eq!(resolve(other, &one).as_ref(), Some(&other.id));
    store.restore(&project, store.read().get(&project).unwrap().revision, None).unwrap();
    assert!(resolve(chosen, &one).is_none());
    let recovered = choices(&store.read(), "", &one, "rev", ready);
    let renewed = recovered.iter().find(|row| row.id == project).unwrap();
    assert_eq!(resolve(renewed, &one), Some(project));
    assert_eq!(preview.parcel, parcel);
}

#[test]
fn equal_project_leaf_names_distinguish_the_disabled_destination() {
    let (store, one, two) = world("same-leaf");
    let here = project_assistant(&store, "Echo", &one.join("src"));
    let there = project_assistant(&store, "Echo", &two.join("src"));
    let prefix = choices(&store.read(), "", &one.join("src"), "Ech", ready);
    assert_eq!(prefix.len(), 1);
    assert!(prefix[0].twin);
    let rows = choices(&store.read(), "", &one.join("src"), "Echo", ready);
    assert_eq!(rows.len(), 2);
    assert_eq!((&rows[0].id, &rows[1].id), (&here, &there));
    assert_ne!(rows[0].place, rows[1].place);
    assert!(rows[0].unusable.is_none());
    assert!(matches!(rows[1].unusable, Some(Unusable::Folder(_))));
}
