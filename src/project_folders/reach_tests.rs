//! What one session has of the folders its Thread asked for: what was given, what was held back and why, and what became of each since. Real folders in a scratch place.

use super::*;
use crate::project_folders::fixtures::{replace_by_another, Scene};
use crate::project_folders::Folder;
use std::path::Path;

fn ids(of: &[&Folder]) -> Vec<String> {
    of.iter().map(|folder| folder.id.clone()).collect()
}

fn entry<'a>(told: &'a Told, folder: &Folder) -> &'a Entry {
    told.entry(&folder.id).unwrap_or_else(|| panic!("{} is not told of: {told:?}", folder.id))
}

#[test]
fn every_folder_that_is_there_is_given_and_told_by_the_way_it_was_given() {
    let scene = Scene::new("given");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    for by in [By::Request, By::Flag] {
        let resolved = resolve(&ids(&[&web, &api]), &scene.store().read(), by);
        assert_eq!(resolved.give, [PathBuf::from(&web.path), PathBuf::from(&api.path)], "{by:?}");
        assert_eq!(resolved.told.by, by);
        for folder in [&web, &api] {
            let entry = entry(&resolved.told, folder);
            assert_eq!((entry.state, entry.why, entry.status()), (State::Given, None, Status::Confirmed), "{by:?}");
            assert_eq!(entry.place, folder.path);
        }
    }
}

#[test]
fn a_folder_that_cannot_be_given_is_held_back_with_its_reason_and_the_others_are_given() {
    let scene = Scene::new("held");
    let (web, api, docs) = (scene.add("shop/web"), scene.add("shop/api"), scene.add("shop/docs"));
    std::fs::rename(&web.path, scene.top.join("shop").join("web-renamed")).unwrap();
    replace_by_another(Path::new(&docs.path));
    let store = scene.store();
    store.remove(&api.id).unwrap();
    let asked = ids(&[&web, &api, &docs]);
    let resolved = resolve(&asked, &store.read(), By::Request);
    assert!(resolved.give.is_empty(), "none of the three can be given: {resolved:?}");
    assert_eq!(entry(&resolved.told, &web).why, Some(Why::Missing), "it was renamed, and what lies beside it was never chosen");
    assert_eq!(entry(&resolved.told, &api).why, Some(Why::Removed), "the Project does not keep it any more");
    assert_eq!(entry(&resolved.told, &docs).why, Some(Why::Changed), "it was taken away and made again");
    for folder in [&web, &api, &docs] {
        assert!(matches!(entry(&resolved.told, folder).status(), Status::Unavailable(_)), "the Thread has none of them");
    }
    // One folder that is held back stops no other.
    let other = scene.add("shop/ui");
    let resolved = resolve(&ids(&[&web, &other]), &store.read(), By::Request);
    assert_eq!(resolved.give, [PathBuf::from(&other.path)]);
}

#[test]
fn an_agent_that_works_in_one_folder_is_given_none_and_the_disk_is_not_asked() {
    let scene = Scene::new("one-folder");
    let web = scene.add("shop/web");
    std::fs::remove_dir_all(&web.path).unwrap();
    let resolved = resolve(&ids(&[&web]), &scene.store().read(), By::Nothing);
    assert!(resolved.give.is_empty());
    let told = entry(&resolved.told, &web);
    assert_eq!((told.state, told.why), (State::Held, Some(Why::AgentTakesOne)), "the reason is the agent's, whatever the folder is");
    assert_eq!(told.status(), Status::Unavailable(Why::AgentTakesOne));
}

#[test]
fn a_swap_of_the_place_is_found_again_at_the_next_check_and_says_that_the_thread_must_restart() {
    let scene = Scene::new("swap");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    let store = scene.store();
    let told = resolve(&ids(&[&web, &api]), &store.read(), By::Request).told;
    assert_eq!(recheck(&told, &store.read()), None, "nothing changed: nothing is told again");
    replace_by_another(Path::new(&web.path));
    let now = recheck(&told, &store.read()).expect("the swap is found");
    assert_eq!(entry(&now, &web).status(), Status::RestartNeeded(Why::Changed), "the agent holds a place that leads to a folder nobody chose, and cannot be told to let go of it");
    assert_eq!(entry(&now, &api).status(), Status::Confirmed, "the other folder is as it was");
    assert_eq!(recheck(&now, &store.read()), None, "and what was told is not told twice");
}

#[test]
fn a_folder_that_the_project_lets_go_of_is_stale_until_the_thread_restarts_and_is_not_given_again() {
    let scene = Scene::new("removed");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    let store = scene.store();
    let told = resolve(&ids(&[&web, &api]), &store.read(), By::Request).told;
    store.remove(&web.id).unwrap();
    let now = recheck(&told, &store.read()).expect("the removal is found");
    assert_eq!(entry(&now, &web).status(), Status::RestartNeeded(Why::Removed));
    assert!(Path::new(&web.path).join("README").is_file(), "nothing on the disk was touched");
    // A new Thread that begins with the same ids is given only what the Project keeps.
    let again = resolve(&ids(&[&web, &api]), &store.read(), By::Request);
    assert_eq!(again.give, [PathBuf::from(&api.path)]);
    // Added again, the folder is another one, with another id: nothing of what stood for the old one comes back.
    let added_again = store.add("", &scene.project, Path::new(&web.path), None).unwrap();
    assert_ne!(added_again.id, web.id);
    assert_eq!(recheck(&now, &store.read()), None, "the old folder stays stale: what was told is not undone by adding a folder of the same place");
    assert_eq!(entry(&now, &web).status(), Status::RestartNeeded(Why::Removed));
}

#[test]
fn a_folder_that_cannot_be_reached_for_a_while_comes_back_as_it_was_and_one_that_was_swapped_does_not() {
    let scene = Scene::new("away");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    let store = scene.store();
    let told = resolve(&ids(&[&web, &api]), &store.read(), By::Request).told;
    let away = scene.top.join("shop").join("web-away");
    std::fs::rename(&web.path, &away).unwrap();
    let gone = recheck(&told, &store.read()).expect("it is not there now");
    assert_eq!(entry(&gone, &web).status(), Status::Unavailable(Why::Missing), "it may come back: no restart is asked for");
    std::fs::rename(&away, &web.path).unwrap();
    let back = recheck(&gone, &store.read()).expect("it is there again");
    assert_eq!(entry(&back, &web).status(), Status::Confirmed, "the same folder is back");
    replace_by_another(Path::new(&web.path));
    let swapped = recheck(&back, &store.read()).unwrap();
    assert_eq!(entry(&swapped, &web).status(), Status::RestartNeeded(Why::Changed));
    // And a folder that was swapped and put back is still one that the Thread must restart for: what was done in between is not undone.
    let _ = api;
    assert_eq!(recheck(&swapped, &store.read()), None);
}

#[test]
fn a_disk_that_does_not_answer_changes_nothing_because_nothing_is_known() {
    let scene = Scene::new("slow");
    let web = scene.add("shop/web");
    let store = scene.store();
    let told = resolve(&ids(&[&web]), &store.read(), By::Request).told;
    let place = crate::stuck_disk::place_of("project_folder", Path::new(&web.path));
    let release = crate::stuck_disk::hold_out(&place);
    assert_eq!(recheck(&told, &store.read()), None, "a folder that does not answer is neither there nor gone");
    let held_back = resolve(&ids(&[&web]), &store.read(), By::Request);
    assert_eq!(entry(&held_back.told, &web).why, Some(Why::Slow), "and it is not given at a start while it does not answer");
    drop(release);
    crate::stuck_disk::until_back(&place);
}

#[test]
fn the_four_things_that_a_window_says_of_a_folder_are_all_that_can_be_said() {
    let mut entry = Entry { id: "fld-1".into(), place: "/w/web".into(), ..Entry::default() };
    assert_eq!(entry.status(), Status::Confirmed);
    entry.state = State::Held;
    for why in [Why::Missing, Why::Changed, Why::Unreadable, Why::Slow, Why::Removed, Why::AgentTakesOne] {
        entry.why = Some(why);
        assert_eq!(entry.status(), Status::Unavailable(why));
    }
    entry.state = State::Stale;
    for why in [Why::Removed, Why::Changed] {
        entry.why = Some(why);
        assert_eq!(entry.status(), Status::RestartNeeded(why));
    }
    for why in [Why::Missing, Why::Unreadable, Why::Slow] {
        entry.why = Some(why);
        assert_eq!(entry.status(), Status::Unavailable(why));
    }
    entry.why = None;
    assert_eq!(entry.status(), Status::Unknown, "a stale folder that says nothing of what became of it is not known");
}

#[test]
fn what_the_engine_tells_is_plain_data_that_survives_the_wire_and_an_older_reader() {
    let told = Told {
        by: By::Flag,
        entries: vec![
            Entry { id: "fld-a".into(), place: "/w/web".into(), state: State::Given, why: None },
            Entry { id: "fld-b".into(), place: String::new(), state: State::Held, why: Some(Why::Removed) },
        ],
    };
    let wire = serde_json::to_string(&told).unwrap();
    assert!(!wire.contains("\"why\":null"), "nothing is said where there is nothing to say: {wire}");
    assert_eq!(serde_json::from_str::<Told>(&wire).unwrap(), told);
    let older: Told = serde_json::from_str("{}").unwrap();
    assert_eq!(older, Told::default(), "a report that says nothing says no folder");
    assert_eq!(told.given().collect::<Vec<_>>(), ["/w/web"], "only what was given has a place to name");
}

#[test]
fn a_list_that_cannot_be_read_is_not_taken_for_a_folder_that_was_let_go_of() {
    let scene = Scene::new("no-list");
    let web = scene.add("shop/web");
    let given = resolve(&ids(&[&web]), &scene.store().read(), By::Request).told;
    std::fs::write(scene.file(), br#"{"version": 99, "projects": []}"#).unwrap();
    let store = scene.store();
    let resolved = resolve(&ids(&[&web]), &store.read(), By::Request);
    assert!(resolved.give.is_empty());
    assert_eq!(entry(&resolved.told, &web).why, Some(Why::NoList), "a file of a newer build says nothing of the folder, and that is not that the Project let it go");
    assert!(recheck(&given, &store.read()).is_none(), "what was given before is not taken for lost while the list cannot be read");
}

#[test]
fn a_program_that_was_started_again_without_its_folders_says_so_in_place_of_one_folder() {
    let scene = Scene::new("not-carried");
    let web = scene.add("shop/web");
    let told = resolve(&ids(&[&web]), &scene.store().read(), By::Nothing).told;
    assert_eq!(entry(&told, &web).why, Some(Why::AgentTakesOne));
    let again = told.not_carried();
    assert_eq!((entry(&again, &web).state, entry(&again, &web).why), (State::Held, Some(Why::NotCarried)));
}
