//! The folders of the Projects on the disk: what a change leaves, what two writers leave, and what is never touched.

use super::*;
use crate::project_folders::file::{self, Found};
use crate::project_folders::fixtures::Scene;
use crate::project_folders::{labels, shown, MOST_FOLDERS};

#[test]
fn a_project_that_was_given_no_folder_is_as_it_always_was() {
    let scene = Scene::new("none");
    let store = scene.store();
    let seen = store.read();
    assert!(seen.folders_of("", &scene.project).is_empty());
    assert!(seen.folders_for("", &scene.project).is_empty());
    assert_eq!(seen.found(), &Found::Nothing);
    assert!(seen.projects().is_empty());
    assert!(!scene.file().exists(), "asking makes no file");
}

#[test]
fn a_folder_that_is_added_is_in_the_file_and_is_read_back_with_what_the_system_calls_it() {
    let scene = Scene::new("add");
    let added = scene.add("shop/web");
    assert!(is_id(&added.id), "{}", added.id);
    assert_eq!(added.since, 1_000, "the clock of the store says when");
    let seen = scene.store().read();
    assert_eq!(seen.folders_of("", &scene.project), [added.clone()]);
    assert_eq!(seen.revision(), 1);
    assert_eq!(seen.projects().len(), 1);
    assert_eq!(seen.projects()[0].root, scene.project.to_str().unwrap());
    assert_eq!(seen.folder(&added.id).map(|(project, folder)| (project.root.clone(), folder.path.clone())), Some((scene.project.to_str().unwrap().to_string(), added.path.clone())));
}

#[test]
fn the_same_folder_name_in_two_projects_is_two_folders_with_two_ids() {
    let scene = Scene::new("same-name");
    let second = scene.top.join("other").join("app");
    std::fs::create_dir_all(&second).unwrap();
    let store = scene.store();
    let (web_a, web_b) = (scene.folder("a/web"), scene.folder("b/web"));
    let one = store.add("", &scene.project, &web_a, None).unwrap();
    let two = store.add("", &second, &web_b, None).unwrap();
    assert_ne!(one.id, two.id);
    let seen = store.read();
    assert_eq!(seen.folders_of("", &scene.project), [one.clone()]);
    assert_eq!(seen.folders_of("", &second), [two.clone()], "a folder is kept for the Project that it was chosen for and for no other");
    assert_eq!(labels(&[&one, &two]), [shown(&one.path), shown(&two.path)], "two folders that end in the same word are told apart by their places");
}

#[test]
fn a_folder_that_is_taken_away_is_one_entry_and_nothing_on_the_disk_is_touched() {
    let scene = Scene::new("remove");
    let web = scene.add("shop/web");
    let api = scene.add("shop/api");
    let store = scene.store();
    assert_eq!(store.remove(&web.id).unwrap().map(|gone| gone.id), Some(web.id.clone()));
    assert_eq!(scene.kept(), [api.clone()]);
    assert!(Path::new(&web.path).join("README").is_file(), "the files of the folder are where they were");
    let revision = store.read().revision();
    assert_eq!(store.remove(&web.id).unwrap(), None, "a folder that another window took away already is gone: the same answer");
    assert_eq!(store.read().revision(), revision, "and nothing is written for it");
    assert_eq!(store.remove(&api.id).unwrap().map(|gone| gone.id), Some(api.id));
    assert!(store.read().projects().is_empty(), "a Project that keeps none is no row: it is as it was before");
}

#[test]
fn a_folder_that_a_rule_refuses_writes_nothing() {
    let scene = Scene::new("refused");
    let store = scene.store();
    assert_eq!(store.add("", &scene.project, &scene.project, None), Err(Fault::Refused(Refused::ProjectItself)));
    assert_eq!(store.add("", &scene.project, &scene.top.join("nowhere"), None), Err(Fault::Refused(Refused::Missing)));
    assert_eq!(store.add("", &scene.top.join("no-project"), &scene.folder("shop/web"), None), Err(Fault::Refused(Refused::ProjectMissing)));
    assert!(!scene.file().exists(), "nothing was written");
}

#[test]
fn a_project_of_another_computer_is_given_no_folder_from_here_and_its_folders_are_never_those_of_this_one() {
    let scene = Scene::new("computers");
    let store = scene.store();
    let web = scene.folder("shop/web");
    assert_eq!(store.add("studio", &scene.project, &web, None), Err(Fault::Refused(Refused::OtherComputer)), "a folder of this disk is not one of another Computer's");
    // A row that a hand wrote for another Computer says what it says for that Computer, and nothing for this one.
    let at = scene.file();
    let mut doc = file::Doc::empty();
    doc.projects.push(serde_json::json!({ "computer": "studio", "root": scene.project.to_str().unwrap(), "folders": [{ "id": format!("{ID_WORD}{:032x}", 7), "path": web.to_str().unwrap() }] }));
    file::save(&at, &doc).unwrap();
    let seen = store.read();
    assert!(seen.folders_of("", &scene.project).is_empty(), "this Computer's Project has none");
    assert_eq!(seen.folders_of("studio", &scene.project).len(), 1);
    assert!(crate::project_folders::start::ids_for(&seen, "studio", &scene.project, crate::project_folders::start::Start::Thread).is_empty(), "a Computer's folders are not asked for from here");
}

#[test]
fn two_stores_of_one_file_see_each_others_changes_and_lose_none() {
    let scene = Scene::new("two-writers");
    let (one, two) = (scene.store(), scene.store());
    let a = one.add("", &scene.project, &scene.folder("shop/web"), None).unwrap();
    let b = two.add("", &scene.project, &scene.folder("shop/api"), None).unwrap();
    let ids: Vec<String> = one.read().folders_of("", &scene.project).iter().map(|folder| folder.id.clone()).collect();
    assert_eq!(ids, [a.id, b.id], "the second change was made to the newest copy, not to the one that its store read earlier");
    assert_eq!(one.read().revision(), 2);
}

#[test]
fn folders_added_at_the_same_moment_by_many_threads_are_all_kept() {
    let scene = Scene::new("crowd");
    let places: Vec<PathBuf> = (0..MOST_FOLDERS).map(|n| scene.folder(&format!("crowd/f{n}"))).collect();
    let (store, project) = (scene.store(), scene.project.clone());
    std::thread::scope(|scope| {
        for place in &places {
            let (store, project) = (store.clone(), project.clone());
            scope.spawn(move || store.add("", &project, place, None).expect("every folder is kept"));
        }
    });
    let kept = scene.kept();
    assert_eq!(kept.len(), places.len(), "no change was written over by another: {kept:?}");
    let mut paths: Vec<&str> = kept.iter().map(|folder| folder.path.as_str()).collect();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), places.len());
    assert_eq!(store.read().revision(), places.len() as u64);
}

#[test]
fn a_file_of_a_newer_build_refuses_a_change_and_is_left_untouched() {
    let scene = Scene::new("newer");
    let at = scene.file();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let newer = serde_json::json!({ "version": 9, "projects": [] }).to_string();
    std::fs::write(&at, &newer).unwrap();
    let store = scene.store();
    assert_eq!(store.add("", &scene.project, &scene.folder("shop/web"), None), Err(Fault::Newer(9)));
    assert_eq!(store.remove("fld-0"), Err(Fault::Newer(9)));
    assert_eq!(std::fs::read_to_string(&at).unwrap(), newer);
    assert!(store.read().projects().is_empty(), "and none of it is read");
}

#[test]
fn a_file_that_cannot_be_read_is_kept_and_the_next_change_starts_from_nothing() {
    let scene = Scene::new("broken");
    let at = scene.file();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, "{ half a file").unwrap();
    let added = scene.add("shop/web");
    assert_eq!(scene.kept(), [added]);
    let kept = at.with_file_name("project_folders.json.bad");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "{ half a file", "what was there is not lost");
}

#[test]
fn rows_and_keys_that_this_build_does_not_know_are_written_back_as_they_were() {
    let scene = Scene::new("unknown");
    let web = scene.folder("shop/web");
    let at = scene.file();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let elsewhere = scene.top.join("elsewhere").join("app");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(
        &at,
        serde_json::json!({
            "version": 1, "revision": 5, "future": [1],
            "projects": [
                { "root": elsewhere.to_str().unwrap(), "folders": [], "note": "kept", "folders_note": { "a": 1 } },
                { "no_root_at_all": true }
            ]
        })
        .to_string(),
    )
    .unwrap();
    scene.store().add("", &scene.project, &web, None).unwrap();
    let again: serde_json::Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    assert_eq!(again["future"], serde_json::json!([1]));
    assert_eq!(again["revision"], 6);
    assert_eq!(again["unread"], serde_json::json!([{ "no_root_at_all": true }]), "a row that is no Project is kept apart and never takes the others with it");
    let rows = again["projects"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["note"], "kept");
    assert_eq!(rows[0]["folders_note"], serde_json::json!({ "a": 1 }));
}

#[cfg(unix)]
#[test]
fn a_project_is_found_by_a_link_to_its_folder_too() {
    let scene = Scene::new("project-link");
    let added = scene.add("shop/web");
    let alias = scene.top.join("app-link");
    crate::project_folders::fixtures::link(&scene.project, &alias);
    let seen = scene.store().read();
    assert!(seen.folders_of("", &alias).is_empty(), "the words of the place do not say it");
    assert_eq!(seen.folders_for("", &alias), [added], "the place that the link leads to does");
}

#[test]
fn ids_have_one_shape_and_a_person_cannot_make_one_by_typing() {
    assert!(is_id(&format!("{ID_WORD}{:032x}", 255)));
    for not in ["", "fld-", "fld-xyz", &format!("{ID_WORD}{:031x}", 1), &format!("{ID_WORD}{:033x}", 1), &format!("{ID_WORD}{}", "A".repeat(32)), "asst-00000000000000000000000000000001", "../fld-00000000000000000000000000000001"] {
        assert!(!is_id(not), "{not}");
    }
    let scene = Scene::new("ids");
    let first = scene.add("shop/web");
    let second = scene.add("shop/api");
    assert_ne!(first.id, second.id);
}
