//! The viewer follows a file that was moved (`preview_follow`, `moved.rs`), in a window of GPUI's test platform over a real folder: the file that is taken away from its place, and that is where git lists a
//! new file with the size and the time it had, is the file that is open still, under its new name. A file that was written to as well as moved, or taken away for good, says that it cannot be read.

use super::follow_tests::{Folder, Opened, frames, later, open, said, show, write};
use super::*;
use crate::disk::Change;
use gpui_kit::TestAppContext;
use std::fs;

/// What git says of the folder once `from` was moved to `to`: the old name is gone and the new one is new to it.
pub(super) fn git_says_moved(cx: &mut TestAppContext, opened: &Opened, from: &str, to: &str, mark: files::Mark) {
    opened.2.update(cx, |ws, _| {
        ws.files.tree.as_mut().expect("the window has a tree").set_changes(vec![Change { path: from.to_string(), mark: files::Mark::Deleted, from: None }, Change { path: to.to_string(), mark, from: None }]);
    });
}

/// The window follows the folder it is in already, so that the first frame does not make a tree of its own for that folder in the place of the tree of the test, which is where what git says is put.
pub(super) fn keep_the_tree(cx: &mut TestAppContext, opened: &Opened) {
    opened.2.update(cx, |ws, cx| ws.files.following = ws.current_directory(cx));
}

/// Where the viewer says the file is: its whole path and its path from the root of the project.
pub(super) fn at(cx: &mut TestAppContext, opened: &Opened) -> Option<(PathBuf, String)> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().map(|preview| (preview.path.clone(), preview.rel.clone())))
}

#[gpui_kit::test]
fn a_file_that_is_moved_while_it_is_open_is_followed_to_its_new_place_and_the_history_of_the_window_goes_with_it(cx: &mut TestAppContext) {
    let folder = Folder::new("followed");
    let path = folder.file("a.txt");
    write(&path, "the words\nof the file\n", 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "the words\nof the file");

    let new = folder.file("new/b.txt");
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::rename(&path, &new).unwrap();
    git_says_moved(cx, &opened, "a.txt", "new/", files::Mark::Untracked);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "the words\nof the file", "the file is what it was, in its new place");
    assert_eq!(at(cx, &opened), Some((new.clone(), "new/b.txt".to_string())), "the viewer is on the new path");
    let place = opened.2.read_with(cx, |ws, _| ws.nav.history.here().and_then(|place| place.file.clone()));
    assert_eq!(place, Some(new), "and so is the place that Back would come back to");
}

#[gpui_kit::test]
fn a_move_that_git_has_not_said_yet_is_followed_as_soon_as_it_says_so(cx: &mut TestAppContext) {
    let folder = Folder::new("later");
    let path = folder.file("a.txt");
    write(&path, "kept\n", 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);

    let new = folder.file("b.txt");
    fs::rename(&path, &new).unwrap();
    later(cx, 3);
    frames(cx, &opened);
    let gone = said(cx, &opened);
    assert!(gone.starts_with("said: It cannot be read"), "nothing says yet where it went: {gone}");

    git_says_moved(cx, &opened, "a.txt", "b.txt", files::Mark::Renamed);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "kept", "git said it, and the next look found the file");
    assert_eq!(at(cx, &opened).map(|(_, rel)| rel).as_deref(), Some("b.txt"));
}

#[gpui_kit::test]
fn a_file_that_was_written_to_as_well_as_moved_or_taken_away_says_that_it_cannot_be_read(cx: &mut TestAppContext) {
    let folder = Folder::new("written");
    let path = folder.file("a.txt");
    write(&path, "before\n", 1);
    let opened = open(cx, &folder.0);
    keep_the_tree(cx, &opened);
    show(cx, &opened, &path);

    let new = folder.file("b.txt");
    fs::rename(&path, &new).unwrap();
    write(&new, "and then written to\n", 9);
    git_says_moved(cx, &opened, "a.txt", "b.txt", files::Mark::Untracked);
    later(cx, 3);
    frames(cx, &opened);
    let gone = said(cx, &opened);
    assert!(gone.starts_with("said: It cannot be read"), "it is not the file that was open, by its size and time: {gone}");
    assert_eq!(at(cx, &opened).map(|(_, rel)| rel).as_deref(), Some("a.txt"), "the viewer stays where it was opened");
}
