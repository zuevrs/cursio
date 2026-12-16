//! What the Changes panel of a window holds when the window is closed. The message of a commit is written at a pause in the typing, and the pause is a task of the window's workspace, which goes with the
//! window: the red button and Close Window take the window away, so the words typed in the last moments are written before it goes (`Shell::closing`, `Workspace::keep_drafts`), and a box that was
//! emptied takes the file of its older words with it. A box whose words are written already, and a window that nothing was typed in, are closed as they were.

use super::no_server_close_tests::{Opened, close, opened};
use super::*;
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};

/// The panel shows the Changes of the project in `root`, and the box for the message of a commit holds `words` as a keystroke leaves them: the pause in the typing is running, and nothing is written
/// until it is over.
fn type_message(cx: &mut TestAppContext, o: &Opened, root: &Path, words: &str) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.changes_words_for_test(root.to_path_buf(), words, window, cx))))
        .expect("the window is open");
}

/// The file that the window keeps the message of the commit being written for `root` in.
fn message_file(cx: &mut TestAppContext, o: &Opened, root: &Path) -> PathBuf {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).commit_file_for_test(root)).expect("the folder of drafts is the test's own")
}

/// The pause in the typing goes by, and what a window is to write by itself is written.
fn rest(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
}

fn read(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

#[gpui_kit::test]
fn closing_the_window_writes_the_message_that_a_pause_in_the_typing_has_not_written_yet(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-message");
    let o = opened(cx);
    let root = Path::new("/w-window-close/project");
    type_message(cx, &o, root, "Fix the first line");
    let file = message_file(cx, &o, root);
    assert!(!file.exists(), "the pause is not over: nothing is written while it runs");
    assert!(close(cx, &o), "a window that has nothing to ask closes");
    assert_eq!(read(&file).as_deref(), Some("Fix the first line"), "the message is on the disk for the next window");
}

#[gpui_kit::test]
fn closing_the_window_takes_the_older_message_away_from_a_box_that_was_emptied(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-emptied");
    let o = opened(cx);
    let root = Path::new("/w-window-close/emptied");
    type_message(cx, &o, root, "An older message");
    rest(cx);
    let file = message_file(cx, &o, root);
    assert_eq!(read(&file).as_deref(), Some("An older message"), "the pause wrote the message");

    type_message(cx, &o, root, "");
    assert!(file.exists(), "the pause of the emptying is not over, so the file still has the older words");
    assert!(close(cx, &o));
    assert!(!file.exists(), "the close takes them away, so the next window does not bring them back");
}

#[gpui_kit::test]
fn closing_a_window_whose_message_was_written_leaves_the_file_as_it_is(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-written");
    let o = opened(cx);
    let root = Path::new("/w-window-close/written");
    type_message(cx, &o, root, "Words that a pause wrote");
    rest(cx);
    let file = message_file(cx, &o, root);
    assert_eq!(read(&file).as_deref(), Some("Words that a pause wrote"));
    // What stands on the disk now is not for a window with nothing new to write over.
    std::fs::write(&file, "Words that came after").unwrap();
    assert!(close(cx, &o));
    assert_eq!(read(&file).as_deref(), Some("Words that came after"));
}

#[gpui_kit::test]
fn closing_a_window_that_nothing_was_typed_in_makes_no_file_for_its_panel(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("window-close-changes-nothing");
    let o = opened(cx);
    let root = Path::new("/w-window-close/untouched");
    type_message(cx, &o, root, "");
    let file = message_file(cx, &o, root);
    assert!(close(cx, &o));
    assert!(!file.exists());
}
