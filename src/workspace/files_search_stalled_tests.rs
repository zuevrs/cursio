//! The search of the files when the read of the project never ends (a disk that does not answer): the panel says that it reads, says after fifteen seconds that it takes longer than expected
//! and has `Try again`, which lets the read that stands still go and reads the files once more. Nothing is read again by itself. The read that stands still is the stand-in of `read_later`,
//! which never returns, and the files are those of a folder that the test made. Nothing here pins a size, a colour or a word of the look.

use super::list_letters_tests::{press, stand};
use super::*;
use crate::controls::SLOW_AFTER;
use crate::read_later::stood;
use crate::testkit::steps::wait;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Text typed as a person types it into the field that has the keyboard.
fn type_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.input(text, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

#[gpui_kit::test]
fn a_search_whose_read_of_the_files_never_ends_says_so_after_fifteen_seconds_and_try_again_reads_them_once_more(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = stand(cx, "stalled-search", &["apple.txt", "banana.txt"], false);
    press(cx, handle, "cmd-alt-f");
    // The disk does not answer: the files of the project are asked for and never come.
    let _stalled = stood::hold();
    let before = stood::asked();
    press(cx, handle, "cmd-shift-b");
    // Letters that no file name has: nothing is found among what the tree has read, so the panel waits for the rest.
    type_text(cx, handle, "qqq");
    let first = stood::asked();
    assert!(first > before, "the files of the project were asked for");
    assert!(view.read_with(cx, |ws, _| ws.files.reading.is_some()), "and the read is out");
    assert!(drawn(cx, handle, "files-index-try-again").is_empty(), "the panel has no way out to show at first");
    // The time is up: the panel says so and has the button that reads again; nothing is read again by itself.
    wait(cx, SLOW_AFTER);
    assert_eq!(drawn(cx, handle, "files-index-try-again"), ["files-index-try-again"], "after fifteen seconds the panel has Try again");
    assert_eq!(stood::asked(), first, "nothing was asked again by itself");
    click(cx, handle, "files-index-try-again", "files-index-try-again");
    cx.executor().run_until_parked();
    assert_eq!(stood::asked(), first + 1, "Try again lets the read that stands still go and asks for the files once more");
    assert!(view.read_with(cx, |ws, _| ws.files.reading.is_some()), "the new read is out");
    assert!(drawn(cx, handle, "files-index-try-again").is_empty(), "and the button is gone until that one takes long too");
    let _ = std::fs::remove_dir_all(&dir);
}
