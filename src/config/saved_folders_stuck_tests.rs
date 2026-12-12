//! The layout file names every project, copy and folder the window had, and it is read before there is a window to say what it waits for: the disk is asked about all of them together and for a moment in all
//! (`projects::mains_within`), and a folder that did not answer in it stays as it was saved (`State::migrate_projects_by`) where the others are brought to their projects as ever.

use super::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

fn at(text: &str) -> PathBuf {
    PathBuf::from(text)
}

#[test]
fn a_saved_folder_that_the_disk_did_not_answer_stays_as_saved_and_the_others_are_brought_to_their_projects() {
    let (on_the_share, copy, app, other) = (at("/share/proj/sub"), at("/work/app-worktrees/fix"), at("/work/app"), at("/work/other"));
    let mut state = State {
        projects: vec![on_the_share.clone(), copy.clone(), other.clone()],
        folded: vec![on_the_share.clone(), copy.clone()],
        locked: vec![on_the_share.clone()],
        strip_scope: Some(on_the_share.clone()),
        project_colours: [(on_the_share.to_string_lossy().into_owned(), "teal".to_string()), (copy.to_string_lossy().into_owned(), "plum".to_string())].into(),
        ..State::default()
    };
    // The disk had its answer for the copy and for the other project in the moment it was given, and had none for the folder on the share.
    let mains: HashMap<PathBuf, PathBuf> = [(copy, app.clone()), (other.clone(), other.clone())].into();
    state.migrate_projects_by(None, &mains, None);
    assert_eq!(state.projects, vec![on_the_share.clone(), app.clone(), other]);
    assert_eq!(state.folded, vec![on_the_share.clone(), app.clone()]);
    assert_eq!(state.locked, vec![on_the_share.clone()]);
    assert_eq!(state.strip_scope, Some(on_the_share.clone()));
    let coloured: Vec<&str> = state.project_colours.keys().map(String::as_str).collect();
    assert_eq!(coloured, vec!["/share/proj/sub", "/work/app"], "the colour of a folder that was not answered is kept under the name it had");
}

#[test]
fn the_home_folder_is_no_project_as_it_is_spelled_or_as_the_disk_has_it() {
    let (home, real) = (at("/home/me"), at("/data/home/me"));
    let projects = || State { projects: vec![at("/home/me"), at("/data/home/me"), at("/work/app")], ..State::default() };
    // The disk said where home is: both spellings are it.
    let mut told = projects();
    let mains: HashMap<PathBuf, PathBuf> = [(home.clone(), real.clone()), (real.clone(), real.clone()), (at("/work/app"), at("/work/app"))].into();
    told.migrate_projects_by(Some(&home), &mains, Some(&real));
    assert_eq!(told.projects, vec![at("/work/app")]);
    // It said nothing: the folder is home as it is spelled, and what the disk would have said of the other spelling is not known.
    let mut silent = projects();
    silent.migrate_projects_by(Some(&home), &HashMap::new(), None);
    assert_eq!(silent.projects, vec![at("/data/home/me"), at("/work/app")]);
}

#[test]
fn the_disk_is_asked_about_every_folder_together_and_says_the_project_of_each_and_where_home_is() {
    let base = crate::os_fs::canonical(&crate::testkit::scratch::fresh("saved-mains")).unwrap();
    let app = base.join("app");
    std::fs::create_dir_all(app.join(".git")).unwrap();
    std::fs::write(app.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let (inside, copy, home) = (app.join("src"), base.join("app-worktrees/old-task"), base.join("home"));
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let (mains, real_home) = crate::projects::mains_within(&[inside.clone(), copy.clone()], Some(&home), Duration::from_secs(5));
    assert_eq!(mains.get(&inside).map(PathBuf::as_path), Some(app.as_path()), "a folder inside a project is the project");
    assert_eq!(mains.get(&copy).map(PathBuf::as_path), Some(app.as_path()), "an archived copy is the project it was made of");
    assert_eq!(real_home.as_deref(), Some(home.as_path()));
    assert_eq!(crate::projects::mains_within(&[], None, Duration::from_secs(5)), (HashMap::new(), None::<PathBuf>));
}
