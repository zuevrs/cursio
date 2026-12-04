//! A folder of the Files tree that a person opens or shuts moves over 200 ms: the list is given the rows of its run as far as the move has got, while the tree itself (what the keys and the
//! agent read) is whole from the first moment, and where motion is not wanted the folder opens at once. What the move looks like is looked at; here is when it begins, how it goes on and
//! that it ends.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

/// A project with a folder `sub` of six files and a file `other.txt` after it.
fn project(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-files-unfold-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).unwrap();
    for ix in 0..6 {
        fs::write(dir.join("sub").join(format!("file-{ix}.rs")), "// code\n").unwrap();
    }
    fs::write(dir.join("other.txt"), "other\n").unwrap();
    dir
}

/// A window whose Files panel is open on `dir`, its list made once.
fn files_window(cx: &mut TestAppContext, dir: &Path) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.to_path_buf()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws.files.following = Some(dir.to_path_buf());
        ws.files.tree = Some(files::Tree::new(dir.to_path_buf()));
        ws
    });
    view.update(cx, |ws, cx| ws.sync_files_list(cx));
    (guard, handle, view)
}

fn toggled(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>, folder: &Path, open: bool) {
    let id = files_list::id_of(folder);
    view.update(cx, |ws, cx| ws.files_list_event(&if open { TreeEvent::Expanded(id) } else { TreeEvent::Collapsed(id) }, cx));
}

fn later(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>, millis: u64) {
    crate::widgets::advance_clock(Duration::from_millis(millis));
    view.update(cx, |ws, cx| ws.sync_files_list(cx));
}

fn moving(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>) -> Option<files_list::Moving> {
    view.read_with(cx, |ws, _| ws.files.moving.clone())
}

/// How many rows the tree has as the files have them now: the rows that a move is going to leave the list with, whatever part of them it has handed to the list so far.
fn rows(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.files.list_target.len())
}

#[gpui_kit::test]
fn a_folder_that_a_person_opens_is_moved_over_its_time_and_the_tree_is_whole_from_the_first_moment(cx: &mut TestAppContext) {
    let dir = project("open");
    let sub = dir.join("sub");
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, _handle, view) = files_window(cx, &dir);
    assert_eq!((moving(cx, &view), rows(cx, &view)), (None, 2), "a tree at rest: the folder and the file after it, and nothing moves");

    toggled(cx, &view, &sub, true);
    let begun = moving(cx, &view).expect("a move begins with the click");
    assert_eq!((begun.fed, begun.first), (0, 1), "the list still has the rows it had, and the run is to come under the folder: {begun:?}");
    assert!(view.read_with(cx, |ws, _| ws.files.tree.as_ref().is_some_and(|tree| tree.is_open(&sub))), "the tree has the folder open from the click");

    // The files come while the move is going on: it goes on, to the whole of the folder.
    cx.executor().run_until_parked();
    assert_eq!(rows(cx, &view), 8, "the tree is the folder, its six files and the file after it, whole");
    later(cx, &view, 60);
    let midway = moving(cx, &view).expect("still moving");
    assert!(midway.rows > 0.0 && midway.rows < 6.0, "some of the run shows, not all: {midway:?}");
    assert!(midway.fed >= 1 && midway.fed <= 6 && midway.lift >= 0.0 && midway.lift < 1.0, "{midway:?}");
    assert_eq!(rows(cx, &view), 8, "and the tree is whole all the while");

    later(cx, &view, 300);
    assert_eq!(moving(cx, &view), None, "the move is over after its time");
    assert!(view.read_with(cx, |ws, _| ws.files.unfold.is_none()));
    assert_eq!(rows(cx, &view), 8);
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_folder_that_a_person_shuts_goes_the_way_it_came(cx: &mut TestAppContext) {
    let dir = project("shut");
    let sub = dir.join("sub");
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, _handle, view) = files_window(cx, &dir);
    toggled(cx, &view, &sub, true);
    cx.executor().run_until_parked();
    later(cx, &view, 400);
    assert_eq!((moving(cx, &view), rows(cx, &view)), (None, 8), "open, and at rest");

    toggled(cx, &view, &sub, false);
    let begun = moving(cx, &view).expect("a move begins with the click");
    assert_eq!((begun.fed, begun.open), (6, false), "all six rows are still in the list, and the folder is on its way to being shut: {begun:?}");
    assert_eq!(rows(cx, &view), 2, "the tree is shut from the click");
    later(cx, &view, 60);
    let midway = moving(cx, &view).expect("still moving");
    assert!(midway.rows > 0.0 && midway.rows < 6.0, "{midway:?}");
    later(cx, &view, 300);
    assert_eq!((moving(cx, &view), rows(cx, &view)), (None, 2));
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_a_folder_opens_at_once(cx: &mut TestAppContext) {
    let dir = project("still");
    let sub = dir.join("sub");
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, _handle, view) = files_window(cx, &dir);
    crate::widgets::still(|| toggled(cx, &view, &sub, true));
    assert_eq!(moving(cx, &view), None, "no move is begun where motion is not wanted");
    // The files come in while motion is still not wanted: no move for them either.
    crate::widgets::still(|| cx.executor().run_until_parked());
    assert_eq!((moving(cx, &view), rows(cx, &view)), (None, 8));
    let _ = fs::remove_dir_all(&dir);
}
