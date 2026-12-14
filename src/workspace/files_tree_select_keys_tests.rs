//! Picking files with the keys of the Files tree (b5202, Cursor's keyboard handler of its tree): ⌘A picks every file, Shift+End and Shift+Home pick the run to the end of the list from the row
//! that is picked, and Esc lets go of what is picked before it gives the keyboard back to the pane. What is picked is what the bar under the tree offers to add to a prompt (`files_choice.rs`);
//! a folder is no file to pick, so it is in no run. The windows are GPUI's test platform; the keys go through the real input path.

use super::list_letters_tests::{press, stand, stop};
use super::*;
use crate::testkit::chords;
use gpui_kit::TestAppContext;
use std::fs;

/// The names of the files that are picked, in the order they were picked in.
fn chosen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| ws.files_chosen().iter().filter_map(|path| path.file_name().map(|name| name.to_string_lossy().into_owned())).collect())
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[gpui_kit::test]
fn command_a_on_the_files_tree_picks_every_file_and_leaves_the_folders(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "select-all", &["a.txt", "b.txt", "c.txt"], false);
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join("docs/inside.txt"), "x\n").unwrap();
    view.update(cx, |ws, _| assert!(ws.files.tree.as_mut().expect("the tree is made").refresh(), "the folder that was made is read"));
    press(cx, handle, "cmd-alt-f");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "the key puts the keyboard on the files tree");
    assert!(chosen(cx, &view).is_empty());
    press(cx, handle, &chords::secondary("a"));
    assert_eq!(sorted(chosen(cx, &view)), ["a.txt", "b.txt", "c.txt"], "every file of the rows is picked, and not the folder: docs is shut, and a folder is no file to pick");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "the keyboard stayed on the tree");
    assert!(crate::probe::centre("files-send-agent").is_some(), "the bar that adds them to a prompt is there");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn shift_end_and_shift_home_pick_the_run_to_the_end_of_the_list_from_the_row_that_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "select-run", &["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"], false);
    press(cx, handle, "cmd-alt-f");
    press(cx, handle, "down");
    press(cx, handle, "down");
    assert_eq!(super::list_letters_tests::picked_file(cx, &view).as_deref(), Some("c.txt"));
    press(cx, handle, "shift-end");
    assert_eq!(sorted(chosen(cx, &view)), ["c.txt", "d.txt", "e.txt"], "from the row that is picked to the last file");
    assert_eq!(super::list_letters_tests::picked_file(cx, &view).as_deref(), Some("e.txt"), "the pick went to that end, as End does");
    press(cx, handle, "shift-home");
    assert_eq!(sorted(chosen(cx, &view)), ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"], "and from the same anchor to the first: a run only adds");
    assert_eq!(super::list_letters_tests::picked_file(cx, &view).as_deref(), Some("a.txt"));
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn escape_lets_go_of_what_is_picked_first_and_gives_the_keyboard_back_the_second_time(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "select-escape", &["a.txt", "b.txt"], false);
    press(cx, handle, "cmd-alt-f");
    press(cx, handle, &chords::secondary("a"));
    assert_eq!(chosen(cx, &view).len(), 2);
    press(cx, handle, "escape");
    assert!(chosen(cx, &view).is_empty(), "the first Esc lets go of them");
    assert_eq!(stop(cx, handle).as_deref(), Some("files-tree"), "and the keyboard is still on the tree");
    press(cx, handle, "escape");
    assert_ne!(stop(cx, handle).as_deref(), Some("files-tree"), "the second gives the keyboard back to the pane");
    let _ = fs::remove_dir_all(&dir);
}
