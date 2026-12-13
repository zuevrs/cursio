//! A file that the viewer reads and that never comes back (a disk that does not answer, a mount that stands still): the viewer says that it reads, says after fifteen seconds that it takes
//! longer than expected and has `Try again`, which lets the read that stands still go and asks for the file once more. Nothing is asked again by itself. The read that stands still is the
//! stand-in of `read_later`, which never returns, and the file is one of a folder that the test made. Nothing here pins a size, a colour or a word of the look.

use super::at_revision_tests::{open, said, settle, with};
use super::*;
use crate::controls::SLOW_AFTER;
use crate::read_later::stood;
use crate::testkit::scratch::Scratch;
use crate::testkit::steps::wait;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_file_whose_read_never_ends_says_so_after_fifteen_seconds_and_try_again_asks_for_it_once_more(cx: &mut TestAppContext) {
    let scratch = Scratch::new("preview-stalled");
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("a.txt"), "the words\n").unwrap_or_default();
    let opened = open(cx, &root, &[]);
    // The disk does not answer: what the viewer asks of it never returns.
    let _stalled = stood::hold();
    let before = stood::asked();
    let path = root.join("a.txt");
    with(cx, &opened, move |ws, window, cx| ws.preview_open(&path, window, cx));
    let first = stood::asked();
    assert!(first > before, "the file was asked for");
    assert_eq!(said(cx, &opened), "reading", "the viewer has nothing to show yet");
    assert!(drawn(cx, opened.1, "preview-try-again").is_empty(), "and has no way out to show at first");
    // The time is up: the viewer says so and has the button that asks again; nothing is asked again by itself.
    wait(cx, SLOW_AFTER);
    settle(cx, opened.1);
    assert_eq!(drawn(cx, opened.1, "preview-try-again"), ["preview-try-again"], "after fifteen seconds the viewer has Try again");
    assert_eq!(stood::asked(), first, "nothing was asked again by itself");
    click(cx, opened.1, "preview-try-again", "preview-try-again");
    settle(cx, opened.1);
    assert_eq!(stood::asked(), first + 1, "Try again lets the read that stands still go and asks for the file once more");
    assert_eq!(said(cx, &opened), "reading", "the new read has only begun");
    assert!(drawn(cx, opened.1, "preview-try-again").is_empty(), "so the button is gone until that one takes long too");
}
