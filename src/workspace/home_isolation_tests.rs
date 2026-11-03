//! A window test is the same on every Mac (b644): what the window lists as projects (`⌘O`, the palette, the Tasks sheet) comes from the folders of a home, and a
//! window that was not told another one read the home of whoever ran the test (`~/Projects`, `~/work`, ...), so a palette that listed a project twice, or a
//! title that no test expected, was red on one Mac and green on the next (the title test of the palette's commands, b644). Now every window test holds a home
//! of its own that is empty (`probe::lock_window`), and one that wants folders in it makes them in a `ThrowawayHome`.
//!
//! The first test names its home: two folders of one name, twice. The second names none, and says that none of the folders around it are listed. The third is the
//! proof for the class: it runs the second in a process whose own `HOME` is full of projects (two of a name, twice), which is what a person who keeps
//! their work in `~/Projects` gives every test that does not guard against it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::testkit::home::ThrowawayHome;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The name of the test that the third one runs in a process of its own.
const NAMES_NO_HOME: &str = "a_window_test_that_names_no_home_lists_no_project_of_the_folders_around_it";

/// The folders of the usual places for projects in a home that the window looks into when its config names none, as `(folder, name)`: two of a name, twice.
const HOSTILE: [&str; 4] = ["Projects/app", "work/app", "Developer/settings", "Code/settings"];

/// A window with one tab in a folder that is nobody's project, whose config names no folders for projects (so the window looks into the usual ones of the home it
/// has), and that remembers no project of its own.
fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[40], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The rows of the list of projects (`project_entries`: what `⌘O` shows) as `(title, folder)` once the window has looked into the folders of its home: a look that
/// the first frames began is let to end, the window is told it has not looked yet, and the look is made again.
fn listed_after_a_look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<(String, String)> {
    cx.run_until_parked();
    handle
        .update(cx, |_, _window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.projects.recents = projects::Recents::new(&[]);
                ws.projects.scanned_at = None;
                ws.follow_projects(cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| {
        workspace.read(cx).project_entries(cx).into_iter().map(|(entry, _)| (entry.title, entry.copy.unwrap_or_default())).collect()
    })
}

#[gpui_kit::test]
fn the_projects_the_palette_lists_are_those_of_the_home_the_test_made_two_of_a_name_twice_and_none_of_the_folders_of_whoever_runs_it(cx: &mut TestAppContext) {
    // The window is opened first: its own empty home is the one that the test's goes over, and the pins are put back in the other order.
    let (_guard, handle, workspace) = scene(cx);
    let home = ThrowawayHome::new("palette-home");
    for relative in HOSTILE {
        home.project(relative);
    }
    let listed = listed_after_a_look(cx, handle, &workspace);
    let titles: Vec<&str> = listed.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(titles, ["app", "app", "settings", "settings"], "four rows, two of each name: {listed:?}");
    assert!(
        listed.iter().all(|(_, folder)| std::path::Path::new(folder).starts_with(home.path())),
        "and every one is in the home that the test made, none in the folders of whoever runs it: {listed:?}"
    );
}

#[gpui_kit::test]
fn a_window_test_that_names_no_home_lists_no_project_of_the_folders_around_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let listed = listed_after_a_look(cx, handle, &workspace);
    assert!(listed.is_empty(), "a window that was told no home lists nothing of the folders of whoever runs the test: {listed:?}");
}

#[test]
fn a_test_run_by_a_person_whose_home_is_full_of_projects_still_lists_none() {
    let hostile = crate::testkit::scratch::Scratch::new("hostile-home");
    let folder = hostile.create().to_path_buf();
    for relative in HOSTILE {
        std::fs::create_dir_all(folder.join(relative).join(".git")).expect("a project of the hostile home");
    }
    // The test that names no home, run again in a process whose own HOME is that folder: the way the test binary is run is the one that a person who has
    // `~/Projects` and `~/work` runs it, with nothing else changed.
    let name = format!("{}::{NAMES_NO_HOME}", module_path!().split_once("::").expect("a crate and a module").1);
    let ran = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args([name.as_str(), "--exact", "--test-threads=1", "--nocapture"])
        .env("HOME", &folder)
        .output()
        .expect("the test binary runs");
    let (said, told) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    assert!(
        said.contains("1 passed") && ran.status.success(),
        "with a home that holds {HOSTILE:?} the test that names no home listed projects:\n{said}\n{told}"
    );
}
