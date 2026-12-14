//! The crumbs in the head of a file (`crumbs.rs`): the folders and the file are buttons in the order of the path, a press on one lists the files that stand beside it, a file chosen in the list is
//! read in the place of this one, and the keys and Esc act in the list before they act in the file. The files are those of a folder made for the test, and the window's real input path is used.
//! Nothing here pins a size, a colour or a word of the look: what is read is which crumbs there are, in which order, and what a press or a key does.

use super::at_revision_tests::{Opened, described, open, said, settle, with};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::{arrived, click, click_at, drawn, spots};
use gpui_kit::TestAppContext;

/// A project with `README.md`, three files in `src`, one in `src/deep`, and a folder (`only`) that holds nothing but another folder.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src/deep")).unwrap_or_default();
    std::fs::create_dir_all(root.join("only/inner")).unwrap_or_default();
    for (path, text) in [
        ("README.md", "readme words\n"),
        ("src/alpha.rs", "alpha words\n"),
        ("src/beta.rs", "beta words\n"),
        ("src/gamma.rs", "gamma words\n"),
        ("src/deep/inner.rs", "inner words\n"),
        ("only/inner/lonely.rs", "lonely words\n"),
    ] {
        std::fs::write(root.join(path), text).unwrap_or_default();
    }
    (scratch, root)
}

fn read(cx: &mut TestAppContext, opened: &Opened, path: &Path) {
    let path = path.to_path_buf();
    with(cx, opened, move |ws, window, cx| ws.preview_open(&path, window, cx));
}

/// Presses the crumb `at` as a hand does, and lets the list come.
fn press(cx: &mut TestAppContext, opened: &Opened, at: usize) {
    click(cx, opened.1, "preview-crumb-", &format!("preview-crumb-{at}"));
    settle(cx, opened.1);
}

fn open_crumbs(cx: &mut TestAppContext, opened: &Opened) -> String {
    described(cx, opened).lines().find(|line| line.starts_with("crumbs open: ")).unwrap_or("none").to_string()
}

#[gpui_kit::test]
fn the_head_of_a_file_is_its_folders_and_its_file_as_crumbs_in_the_order_of_the_path(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-head");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/deep/inner.rs"));
    let seen = spots(cx, opened.1, "preview-crumb-");
    let names: Vec<&str> = seen.keys().map(String::as_str).collect();
    assert_eq!(names, ["preview-crumb-0", "preview-crumb-1", "preview-crumb-2"], "src, deep and the file: {seen:?}");
    let (x0, x1, x2) = (seen["preview-crumb-0"][0], seen["preview-crumb-1"][0], seen["preview-crumb-2"][0]);
    assert!(x0 < x1 && x1 < x2, "left to right in the order of the path: {x0}, {x1}, {x2}");
    let tops = [seen["preview-crumb-0"][1], seen["preview-crumb-1"][1], seen["preview-crumb-2"][1]];
    assert!(tops.iter().all(|top| (top - tops[0]).abs() < 0.5), "all on one line: {tops:?}");
    let said = described(cx, &opened);
    assert!(said.contains("crumbs: src > deep > inner.rs"), "{said}");
    assert!(drawn(cx, opened.1, "preview-title-").is_empty(), "the line that said the name and then the folders is not drawn beside them");
}

#[gpui_kit::test]
fn a_file_in_the_root_of_the_project_is_the_one_crumb_and_lists_the_files_of_the_root(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-root");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("README.md"));
    assert_eq!(drawn(cx, opened.1, "preview-crumb-"), ["preview-crumb-0"]);
    press(cx, &opened, 0);
    assert_eq!(drawn(cx, opened.1, "preview-sibling-"), ["preview-sibling-0"], "README.md is the only file in the root; the folders are not in the list");
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: README.md | 1 file | row 0");
}

#[gpui_kit::test]
fn a_press_on_the_file_lists_the_files_of_its_folder_and_stands_on_the_one_that_is_read(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-list");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/beta.rs"));
    assert!(drawn(cx, opened.1, "preview-sibling-").is_empty(), "there is no list until a crumb is pressed");
    press(cx, &opened, 1);
    assert_eq!(drawn(cx, opened.1, "preview-sibling-"), ["preview-sibling-0", "preview-sibling-1", "preview-sibling-2"], "alpha, beta and gamma; the folder `deep` is not a file");
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 1", "it stands on the file that is read");
    let in_viewer = cx.update_window(opened.1, |_, window, cx| opened.2.read(cx).peek_focus.is_focused(window)).unwrap_or(false);
    assert!(in_viewer, "the keyboard is the viewer's, so that the arrows and Esc go to the list");
}

#[gpui_kit::test]
fn a_press_on_a_folder_lists_the_files_of_the_folder_that_holds_it(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-folder");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/deep/inner.rs"));
    // `deep` is the second crumb: the files that stand beside it are those of `src`.
    press(cx, &opened, 1);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: deep | 3 files | row 0", "alpha, beta and gamma of `src`; the file that is read is not among them, so the list starts at its first");
    // A pressed crumb pressed again puts its list away (the press lands on the layer that is under the list, which does the same).
    let seen = spots(cx, opened.1, "preview-crumbs-scrim");
    let [x, y, w, h] = seen["preview-crumbs-scrim"];
    click_at(cx, opened.1, x + w - 6.0, y + h - 6.0);
    settle(cx, opened.1);
    assert_eq!(open_crumbs(cx, &opened), "none", "a press anywhere else puts the list away");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "and the file stays");
}

#[gpui_kit::test]
fn a_file_chosen_in_the_list_is_read_in_the_place_of_this_one_and_the_list_goes_away(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-choose");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/beta.rs"));
    assert!(said(cx, &opened).contains("beta words"));
    press(cx, &opened, 1);
    arrived(cx, opened.1, "preview-sibling-");
    click(cx, opened.1, "preview-sibling-", "preview-sibling-0");
    settle(cx, opened.1);
    assert!(said(cx, &opened).contains("alpha words"), "alpha.rs is read now: {}", said(cx, &opened));
    assert!(drawn(cx, opened.1, "preview-sibling-").is_empty(), "the list is gone");
    let said = described(cx, &opened);
    assert!(said.contains("crumbs: src > alpha.rs"), "the crumbs are those of the file that is read: {said}");
}

#[gpui_kit::test]
fn the_arrows_move_in_the_list_and_enter_reads_the_file_and_escape_puts_the_list_away_before_the_file(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-keys");
    let opened = open(cx, &root, &[]);
    let handle = opened.1;
    read(cx, &opened, &root.join("src/beta.rs"));
    press(cx, &opened, 1);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 1");
    cx.simulate_keystrokes(handle, "down");
    settle(cx, handle);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 2");
    // Mended to the NEW fact: the last row used to stay the last and the first the first; the arrows come round at the ends as those of every list do.
    cx.simulate_keystrokes(handle, "down");
    settle(cx, handle);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 0", "from the last row down comes round to the first");
    cx.simulate_keystrokes(handle, "up");
    settle(cx, handle);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 2", "and up from the first comes round to the last");
    cx.simulate_keystrokes(handle, "up up");
    settle(cx, handle);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 3 files | row 0");
    assert!(said(cx, &opened).contains("beta words"), "no key of the list moved the file");

    cx.simulate_keystrokes(handle, "escape");
    settle(cx, handle);
    assert_eq!(open_crumbs(cx, &opened), "none", "the first Escape puts the list away");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "and the file is still there");

    press(cx, &opened, 1);
    cx.simulate_keystrokes(handle, "down enter");
    settle(cx, handle);
    assert!(said(cx, &opened).contains("gamma words"), "Enter read the file that the list stood on: {}", said(cx, &opened));
    assert_eq!(open_crumbs(cx, &opened), "none", "and the list is gone");

    cx.simulate_keystrokes(handle, "escape");
    settle(cx, handle);
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()), "the next Escape puts the file away");
}

#[gpui_kit::test]
fn a_folder_with_no_file_beside_the_crumb_says_so_in_one_line(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-empty");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("only/inner/lonely.rs"));
    // `inner` is the second crumb: its list is the files of `only`, which holds a folder and nothing else.
    press(cx, &opened, 1);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: inner | 0 files | row 0");
    assert!(drawn(cx, opened.1, "preview-sibling-").is_empty(), "no row");
    assert_eq!(drawn(cx, opened.1, "preview-crumbs-empty"), ["preview-crumbs-empty"], "one line that says so");
    cx.simulate_keystrokes(opened.1, "down enter");
    settle(cx, opened.1);
    assert_eq!(open_crumbs(cx, &opened), "none", "Enter on a list with no rows puts it away");
    assert!(said(cx, &opened).contains("lonely words"), "and the file is the one that was read");
}

#[gpui_kit::test]
fn a_file_of_another_computer_keeps_its_name_and_its_folders_in_one_line(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-far");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/beta.rs"));
    assert!(!drawn(cx, opened.1, "preview-crumb-").is_empty());
    with(cx, &opened, |ws, _, _| {
        if let Some(preview) = ws.files.card.preview.as_mut() {
            preview.far = true;
        }
    });
    assert!(drawn(cx, opened.1, "preview-crumb-").is_empty(), "the folders of a computer that is not this one are not listed from here");
    assert!(!drawn(cx, opened.1, "preview-title-").is_empty(), "the head says its name and its folders as it did");
    assert!(!described(cx, &opened).contains("crumbs:"), "{}", described(cx, &opened));
}

#[gpui_kit::test]
fn a_folder_that_does_not_answer_holds_neither_the_head_nor_the_keys_and_escape_puts_its_list_away(cx: &mut TestAppContext) {
    let (_keep, root) = folder("crumbs-stalled");
    let opened = open(cx, &root, &[]);
    read(cx, &opened, &root.join("src/beta.rs"));
    // The reader of the folder never returns, as a mount that does not answer would not.
    let _stalled = crate::read_later::stood::hold();
    press(cx, &opened, 1);
    assert_eq!(open_crumbs(cx, &opened), "crumbs open: beta.rs | 0 files | row 0 | reading", "the press landed, and the list waits for its folder");
    assert!(drawn(cx, opened.1, "preview-sibling-").is_empty(), "no row is made of a folder that has not been read");
    // The window answers: the head is drawn, a key that moves in the list has no row to move to and is left to the file, and Escape puts the list away before the file.
    cx.simulate_keystrokes(opened.1, "down");
    settle(cx, opened.1);
    assert!(!drawn(cx, opened.1, "preview-crumb-").is_empty(), "the head is still drawn");
    cx.simulate_keystrokes(opened.1, "escape");
    settle(cx, opened.1);
    assert_eq!(open_crumbs(cx, &opened), "none", "the first Escape puts the list away");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "and the file stays");
    assert!(said(cx, &opened).contains("beta words"), "the file is the one that was read");
}
