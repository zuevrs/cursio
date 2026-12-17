//! The projects that `This project` can name, on Windows, where one folder is spelled in more than one way: git says the front project's folder as it was typed to the shell (`C:/projects/alpha`),
//! the list that the window keeps has it as the person wrote it (`C:\PROJECTS\ALPHA`), and the system takes the two for one folder. A project is listed once, and a project that was chosen is
//! still the one that is chosen where the list says it in other letters. Nothing is written and no disk is asked.

#![cfg(windows)]

use super::project_choice::{FOLDER, front};
use super::your_projects::known;
use super::*;
use project_scope::Scope;
use std::path::PathBuf;

const BETA: &str = "C:/projects/beta";
const GAMMA: &str = "C:/projects/gamma";

fn config() -> Config {
    Config::parse("[notifications]\nenabled = true\nbell = true\n").expect("a config")
}

/// The roots of the projects that the strip can name, in the order that it lists them.
fn choices(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<PathBuf> {
    cx.update(|cx| view.read(cx).scope_choices().iter().map(|one| one.root.clone()).collect())
}

/// What `This project` is on: the choice, and the folder of the project it means.
fn scoped(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Scope, Option<PathBuf>) {
    cx.update(|cx| (view.read(cx).scope, view.read(cx).scoped().map(|one| one.root.clone())))
}

#[gpui_kit::test]
fn the_front_project_is_listed_once_where_the_window_lists_it_in_other_letters(cx: &mut TestAppContext) {
    // Why the folders are not just compared: `Path` itself tells these two spellings of alpha apart (the letters of a name), so a strip that compared them would name the project twice.
    assert_ne!(PathBuf::from(FOLDER), PathBuf::from(r"C:\PROJECTS\ALPHA"));
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config());
    front(cx, handle, &view, true);
    known(cx, handle, &view, &[PathBuf::from(r"C:\PROJECTS\ALPHA"), PathBuf::from(BETA), PathBuf::from(GAMMA)]);
    assert_eq!(
        choices(cx, &view),
        [PathBuf::from(FOLDER), PathBuf::from(BETA), PathBuf::from(GAMMA)],
        "the front project first and each project once: alpha of the front tab and ALPHA of the list are one folder"
    );
}

#[gpui_kit::test]
fn a_project_that_was_chosen_is_still_chosen_where_the_window_lists_it_in_other_letters(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config());
    front(cx, handle, &view, true);
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(BETA), PathBuf::from(GAMMA)]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.pick_scope_project(PathBuf::from(GAMMA), cx))).expect("the window is open");
    assert_eq!(scoped(cx, &view), (Scope::This, Some(PathBuf::from(GAMMA))));
    // The list is read again and says gamma as the person wrote it: it is the same project, so the choice is not taken back, and no other project is put in its place.
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(BETA), PathBuf::from(r"c:\Projects\GAMMA")]);
    let (scope, root) = scoped(cx, &view);
    assert_eq!(scope, Scope::This, "gamma is still a project that the window knows");
    assert!(root.is_some_and(|root| crate::os_fs::same_place(&root, std::path::Path::new(GAMMA))), "and it is gamma that is chosen, not the front project");
    assert_eq!(choices(cx, &view).len(), 3, "{:?}", choices(cx, &view));
}

#[gpui_kit::test]
fn a_project_that_is_taken_out_of_the_list_is_not_chosen_whatever_letters_another_is_written_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config());
    front(cx, handle, &view, true);
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(BETA), PathBuf::from(GAMMA)]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.pick_scope_project(PathBuf::from(GAMMA), cx))).expect("the window is open");
    // Gamma is gone, and a folder whose name only begins as gamma's does is not gamma.
    known(cx, handle, &view, &[PathBuf::from(FOLDER), PathBuf::from(BETA), PathBuf::from("C:/projects/gamma-two")]);
    assert_eq!(scoped(cx, &view), (Scope::All, Some(PathBuf::from(FOLDER))), "the choice goes back to all projects; no other project takes the place of the one that went");
}
