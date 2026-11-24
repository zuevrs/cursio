//! "Previous file" in the review of the Changes list (b3595; `card/viewed.rs`): the way back through the listed files that stands beside "Next unviewed
//! file". It is a command of the palette and has no key of its own: the key that would pair with `⌥⌘V` is the Mac's for pasting as plain text. Nothing here
//! asks git: the window is given what it would have read, as in `viewed_window_tests.rs`.

use super::window_tests::{five, viewed_at};
use super::*;
use crate::palette::{Choice, Command};
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PATHS: [&str; 5] = ["src/mod_0.rs", "src/mod_1.rs", "src/mod_2.rs", "src/mod_3.rs", "src/mod_4.rs"];

/// The command is run as the palette runs it, and the file that is open over the panes after it is told.
fn back(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Option<String> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::PreviousFile, window, cx))).expect("the window is open");
    cx.run_until_parked();
    view.read_with(cx, |ws, _| ws.files.card.peek.as_ref().map(|peek| peek.path.clone()))
}

fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(found) if found == Command::PreviousFile)))
}

#[test]
fn the_place_before_is_the_one_before_and_the_last_where_none_is_open_and_the_start_goes_round() {
    assert_eq!(before(5, None), Some(4), "from nothing, the last file");
    assert_eq!(before(5, Some(4)), Some(3));
    assert_eq!(before(5, Some(1)), Some(0));
    assert_eq!(before(5, Some(0)), Some(4), "the first goes round to the last");
    assert_eq!(before(1, Some(0)), Some(0), "the one file that is listed is where it stands");
    assert_eq!(before(3, Some(7)), Some(2), "a place past the end (the list shrank while the file was open) is the end: the walk goes on from the last");
    assert_eq!(before(0, None), None, "nothing is listed");
    assert_eq!(before(0, Some(0)), None);
}

#[gpui_kit::test]
fn the_command_opens_the_file_before_the_open_one_going_round_at_the_start_and_does_not_pass_the_viewed_files_by(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    view.update(cx, |ws, _| viewed_at(ws, &[("src/mod_1.rs", 0xa1), ("src/mod_3.rs", 0xa3)]));
    assert!(view.read_with(cx, |ws, _| ws.files.card.peek.is_none()), "nothing is open to begin with");
    // From nothing the last file, then each one before it, viewed or not (it is the way back to a file that was looked at), then round to the last.
    let mut walked = Vec::new();
    for _ in 0..6 {
        walked.push(back(cx, handle, &view).expect("a file is open"));
    }
    assert_eq!(walked, ["src/mod_4.rs", "src/mod_3.rs", "src/mod_2.rs", "src/mod_1.rs", "src/mod_0.rs", "src/mod_4.rs"]);
    // The panel the review is in is open, and the file that was opened is the one that is picked in its list.
    assert!(view.read_with(cx, |ws, _| ws.files.open && ws.files.card.view == View::Changes));
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.change_pick), 4);
    // The tick of a file that was walked back to is not put away by the walk.
    let folder = view.read_with(cx, |ws, _| ws.viewed_folder()).expect("the project is shown");
    assert!(with(|viewed| viewed.is_viewed(&folder, "src/mod_1.rs", 0xa1) && viewed.is_viewed(&folder, "src/mod_3.rs", 0xa3)));
}

#[gpui_kit::test]
fn the_palette_offers_the_way_back_while_files_are_listed_also_when_all_are_viewed_and_the_walk_forward_meets_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    assert!(offered(cx, &view), "files are listed");
    // `Next unviewed file` goes from the file that the way back opened.
    assert_eq!(back(cx, handle, &view).as_deref(), Some("src/mod_4.rs"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::NextUnviewed, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.peek.as_ref().map(|peek| peek.path.clone())).as_deref(), Some("src/mod_0.rs"));
    // Every file viewed: the walk forward has nothing to open, and the way back still goes to the file before.
    view.update(cx, |ws, _| viewed_at(ws, &PATHS.iter().enumerate().map(|(ix, path)| (*path, 0xc0 + ix as Print)).collect::<Vec<_>>()));
    assert!(offered(cx, &view), "the way back does not wait for a file that is not viewed");
    assert_eq!(back(cx, handle, &view).as_deref(), Some("src/mod_4.rs"));
}

#[gpui_kit::test]
fn a_window_with_no_project_shown_is_not_offered_the_way_back_and_it_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| quiet_workspace(window, cx));
    assert!(!offered(cx, &view), "no folder is shown, so no file is listed");
    assert_eq!(back(cx, handle, &view), None);
}
