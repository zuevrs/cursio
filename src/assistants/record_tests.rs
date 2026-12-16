//! What an assistant is, how one is made, and that it is still there after a restart.

use super::file::{self, Doc, Found, Loaded};
use super::id::{AssistantId, ProjectId};
use super::names::NameFault;
use super::record::{Allowed, Draft, Scope, Seat};
use super::snapshot::Snapshot;
use super::store::Store;
use super::{Fault, MOST_ASSISTANTS};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn place(tag: &str) -> PathBuf {
    file::place_in(&crate::testkit::scratch::fresh(&format!("assistants-{tag}")))
}

fn store_at(path: &Path) -> Store {
    Store::at(path.to_path_buf()).with_clock(|| 1_000)
}

fn seat(agent: &str) -> Seat {
    Seat { agent: agent.to_string(), model: None }
}

fn allowed(root: &str) -> Allowed {
    Allowed { project: ProjectId::of("", Path::new(root)), root: root.to_string(), folder: None, since: 0 }
}

fn personal(name: &str) -> Draft {
    Draft { name: name.into(), role: "reviews diffs".into(), scope: Scope::Personal, host: String::new(), talks: seat("claude"), works: None, allowed: Vec::new() }
}

fn of_project(name: &str, root: &str) -> Draft {
    let one = allowed(root);
    Draft { scope: Scope::Project { project: one.project.clone() }, allowed: vec![one], ..personal(name) }
}

fn empty() -> Snapshot {
    Snapshot::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

#[test]
fn a_store_that_was_never_written_to_lists_nothing_and_reading_makes_nothing() {
    let path = place("never");
    let read = store_at(&path).read();
    assert!(read.all().is_empty(), "no assistant comes with the program");
    assert!(read.active().next().is_none() && read.unread().is_empty());
    assert_eq!(read.found(), &Found::Nothing);
    assert!(!path.exists());
}

#[test]
fn the_store_of_a_person_reads_the_file_under_the_data_folder_and_reading_makes_no_file() {
    let here = Store::here().read();
    assert_eq!(here.all(), Store::at(file::place()).read().all());
    assert!(matches!(here.found(), Found::Nothing | Found::Read), "{:?}", here.found());
}

#[test]
fn an_assistant_is_made_only_when_asked_and_a_personal_one_is_allowed_in_no_folder() {
    let path = place("made");
    let store = store_at(&path);
    let own = store.create(personal("Planner")).unwrap();
    let read = store.read();
    assert_eq!(read.all().len(), 1, "one asked for, one made");
    let one = read.get(&own).unwrap();
    assert_eq!((one.name.as_str(), one.scope.clone(), one.revision, one.made, one.changed), ("Planner", Scope::Personal, 1, 1_000, 1_000));
    assert!(one.allowed.is_empty(), "the person's own is not given all of their folders");
    assert!(one.is_active() && one.works.is_none());
    let in_a_project = store.create(of_project("Planner", "/work/a")).unwrap();
    let read = store.read();
    assert_eq!(read.get(&in_a_project).unwrap().allowed.len(), 1);
    assert_eq!(read.get(&in_a_project).unwrap().scope.project(), Some(&allowed("/work/a").project));
    assert_eq!(read.get(&own).unwrap().allowed.len(), 0, "the one is not the other's");
}

#[test]
fn an_id_is_shaped_so_and_is_made_of_nothing_about_the_assistant() {
    // One draft, made in two stores at the same moment: the two assistants are the same in everything that they say of themselves, and have two ids.
    let (one, other) = (store_at(&place("id-a")), store_at(&place("id-b")));
    let (first, second) = (one.create(personal("Planner")).unwrap(), other.create(personal("Planner")).unwrap());
    assert_ne!(first, second);
    for id in [&first, &second] {
        assert_eq!(AssistantId::parse(id.as_str()).as_ref(), Some(id));
        assert_eq!(id.as_str().len(), "asst-".len() + 32);
    }
    // The same name and role in three scopes: three assistants.
    let mut snapshot = empty();
    let ids: BTreeSet<_> = [personal("Reviewer"), of_project("Reviewer", "/work/a"), of_project("Reviewer", "/work/b")].into_iter().map(|draft| snapshot.create(draft, 1).unwrap()).collect();
    assert_eq!(ids.len(), 3);
    for bad in ["", "asst-", "asst-ABCDEF0123456789ABCDEF0123456789", "asst-0123", "bind-0123456789abcdef0123456789abcdef", "0123456789abcdef0123456789abcdef"] {
        assert!(AssistantId::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn what_was_made_is_there_after_a_restart() {
    let path = place("restart");
    let id = store_at(&path).create(personal("Planner")).unwrap();
    // A new handle on the same file, as a window that is opened again has: it reads the file and holds nothing from before.
    let again = store_at(&path).read();
    assert_eq!(again.all().len(), 1);
    let one = again.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.role.as_str(), one.talks.agent.as_str()), ("Planner", "reviews diffs", "claude"));
    assert_eq!(file::load(&path).doc.revision, 1, "one write so far");
}

#[test]
fn the_row_has_the_keys_that_are_listed_and_so_no_credential() {
    let path = place("keys");
    let store = store_at(&path);
    let mut draft = personal("Planner");
    draft.works = Some(Seat { agent: "codex".into(), model: Some("a-model".into()) });
    draft.allowed = vec![allowed("/work/a")];
    let id = store.create(draft).unwrap();
    let row = serde_json::to_value(store.read().get(&id).unwrap()).unwrap();
    let keys = |value: &serde_json::Value| -> BTreeSet<String> { value.as_object().unwrap().keys().cloned().collect() };
    let listed = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|name| name.to_string()).collect() };
    assert_eq!(
        keys(&row),
        listed(&["id", "name", "role", "scope", "host", "talks", "works", "allowed", "made", "changed", "revision"]),
        "a new field of a row is a new line of this list, said on purpose"
    );
    assert_eq!(keys(&row["works"]), listed(&["agent", "model"]));
    assert_eq!(keys(&row["allowed"][0]), listed(&["project", "root", "since"]));
}

#[test]
fn what_cannot_be_kept_is_refused_with_its_reason_and_nothing_is_written() {
    let path = place("refused");
    let store = store_at(&path);
    let refused = |draft: Draft| store.create(draft).unwrap_err();
    assert_eq!(refused(personal("   ")), Fault::Name(NameFault::Empty));
    assert!(matches!(refused(Draft { role: "one\ntwo".into(), ..personal("A") }), Fault::Text(words) if words.contains("role")));
    assert!(matches!(refused(Draft { talks: seat("  "), ..personal("A") }), Fault::Text(words) if words.contains("agent")));
    assert!(matches!(refused(Draft { talks: Seat { agent: "claude".into(), model: Some("m".repeat(500)) }, ..personal("A") }), Fault::Text(words) if words.contains("model")));
    assert!(matches!(refused(Draft { host: "a\u{200b}b".into(), ..personal("A") }), Fault::Text(_)));
    assert!(!path.exists(), "a draft that is refused leaves no file");
    // A blank model is no model: the agent chooses.
    let id = store.create(Draft { talks: Seat { agent: " claude ".into(), model: Some("  ".into()) }, ..personal("A") }).unwrap();
    assert_eq!(store.read().get(&id).unwrap().talks, seat("claude"));
}

#[test]
fn no_more_are_made_than_are_kept() {
    let mut snapshot = empty();
    for n in 0..MOST_ASSISTANTS {
        snapshot.create(personal(&format!("Assistant {n}")), 1).unwrap();
    }
    assert_eq!(snapshot.create(personal("One more"), 1), Err(Fault::Full { what: "assistants", most: MOST_ASSISTANTS }));
    assert_eq!(snapshot.all().len(), MOST_ASSISTANTS);
}

#[test]
fn a_projects_assistant_is_allowed_in_that_project_and_in_no_other() {
    let mut snapshot = empty();
    let one = allowed("/work/a");
    let other = allowed("/work/b");
    let scope = Scope::Project { project: one.project.clone() };
    let with = |allowed: Vec<Allowed>| Draft { scope: scope.clone(), allowed, ..personal("A") };
    for bad in [vec![], vec![other.clone()], vec![one.clone(), other.clone()]] {
        assert!(matches!(snapshot.create(with(bad), 1), Err(Fault::Scope(_))));
    }
    assert!(snapshot.create(with(vec![one.clone()]), 1).is_ok());
    // A Project that is named twice is one Project said twice, not two.
    let twice = Draft { allowed: vec![one.clone(), one], ..personal("B") };
    assert!(matches!(snapshot.create(twice, 1), Err(Fault::Scope(_))));
}

#[test]
fn rows_that_cannot_be_read_are_kept_as_found_and_the_others_are_used() {
    let path = place("unread");
    let store = store_at(&path);
    let id = store.create(personal("Planner")).unwrap();
    let good = serde_json::to_value(store.read().get(&id).unwrap()).unwrap();
    // A hand edit and a build that is newer than this one: a row with no name, a row that is no object, and the good row twice.
    let broken = json!({ "id": "asst-0123456789abcdef0123456789abcdef", "scope": { "kind": "personal" } });
    let mut doc = file::load(&path).doc;
    doc.assistants = vec![good.clone(), broken.clone(), json!("not a row"), good.clone()];
    file::save(&path, &doc).unwrap();
    let read = store.read();
    assert_eq!(read.all().len(), 1, "the good row is used once");
    assert_eq!(read.unread(), [broken.clone(), json!("not a row"), good.clone()]);
    // A change that is made by this build writes the rows that were not read as they were.
    store.create(personal("Second")).unwrap();
    let written = file::load(&path).doc;
    assert_eq!(written.unread, [broken, json!("not a row"), good]);
    assert_eq!(written.assistants.len(), 2);
}

#[test]
fn a_key_of_a_row_that_this_build_does_not_know_is_written_back_as_it_was() {
    let path = place("added");
    let store = store_at(&path);
    let id = store.create(personal("Planner")).unwrap();
    let mut doc = file::load(&path).doc;
    doc.assistants[0]["added_later"] = json!({ "deep": [1, 2, 3] });
    file::save(&path, &doc).unwrap();
    store.create(personal("Second")).unwrap();
    let written = file::load(&path).doc;
    assert_eq!(written.assistants[0]["added_later"], json!({ "deep": [1, 2, 3] }));
    assert_eq!(store.read().get(&id).unwrap().other["added_later"], json!({ "deep": [1, 2, 3] }));
}
