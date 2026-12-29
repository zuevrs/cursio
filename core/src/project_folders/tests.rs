//! The names and the shape of what the Projects keep.

use super::*;

fn folder(path: &str) -> Folder {
    Folder { id: format!("fld-{path}"), path: path.to_string(), ..Folder::default() }
}

#[test]
fn a_folder_is_called_by_its_last_word_and_two_that_end_alike_by_their_places() {
    let (web, api, docs) = (folder("/w/shop/web"), folder("/w/shop/api"), folder("/w/docs/web"));
    assert_eq!(labels(&[&web, &api]), ["web", "api"]);
    assert_eq!(labels(&[&web, &api, &docs]), ["/w/shop/web", "api", "/w/docs/web"]);
    assert_eq!(labels(&[&folder("/")]), ["/"], "the root has no last word and is called as it is");
}

#[test]
fn a_place_under_the_home_folder_is_shown_with_a_tilde() {
    let home = crate::testkit::home::ThrowawayHome::new("project-folders-shown");
    let inside = home.path().join("work").join("web");
    assert_eq!(shown(&inside.to_string_lossy()), "~/work/web");
    assert_eq!(shown(&home.path().to_string_lossy()), "~");
    assert_eq!(shown("/elsewhere/web"), "/elsewhere/web");
}

#[test]
fn a_project_is_found_by_its_computer_and_its_folder() {
    let project = Project { computer: String::new(), root: "/w/shop/app".into(), ..Project::default() };
    assert!(project.is_of("", Path::new("/w/shop/app")));
    assert!(!project.is_of("studio", Path::new("/w/shop/app")), "the same place on another Computer is another Project");
    assert!(!project.is_of("", Path::new("/w/shop/app2")), "a name that only begins alike is not it");
}

#[test]
fn a_row_with_keys_that_this_build_does_not_know_keeps_them_when_it_is_written_again() {
    // The row as this build writes it (a folder always has the moment it was chosen), with the keys of a later build in it.
    let row = serde_json::json!({ "root": "/w/app", "folders": [{ "id": "fld-1", "path": "/w/web", "since": 0, "later": { "x": 1 } }], "label": "kept" });
    let project: Project = serde_json::from_value(row.clone()).unwrap();
    assert_eq!(serde_json::to_value(&project).unwrap(), row);
    assert_eq!(project.folders[0].other["later"], serde_json::json!({ "x": 1 }));
}

#[test]
fn nothing_is_written_for_what_is_empty() {
    let written = serde_json::to_value(Folder { id: "fld-1".into(), path: "/w/web".into(), ..Folder::default() }).unwrap();
    assert!(written.get("chosen").is_none() && written.get("folder").is_none(), "{written}");
    let project = serde_json::to_value(Project { root: "/w/app".into(), ..Project::default() }).unwrap();
    assert!(project.get("computer").is_none(), "this Computer is the one that is not named: {project}");
}
