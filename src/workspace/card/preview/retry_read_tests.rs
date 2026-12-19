//! A file that could not be read for the moment (another program has it open: a scan of the disk, a tool that is writing it) is read again at the next look, though nobody wrote to it, and the line
//! that was asked for in it (a click on `path:line`, a line that the search found) waits for that read and is not used up by the one that went wrong. Here the file's mode is taken away so
//! that it cannot be opened, which the viewer meets in the same place as a lock of Windows (`io_words::why` has the words of both); a lock of Windows is not made by these tests.

use super::at_revision_tests::{described, with};
use super::follow_tests::{Folder, Opened, frames, later, open, said, show, write};
use super::*;
use gpui_kit::TestAppContext;
use std::os::unix::fs::PermissionsExt as _;

/// The mode of the file taken away, and whether that keeps this process from opening it: an account that may read anything is let in all the same, and a test that needs the lock is not made there.
fn locked(path: &Path) -> bool {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::File::open(path).is_err()
}

fn unlocked(path: &Path) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

/// The line that was asked for and that has not been picked yet.
fn waiting(cx: &mut TestAppContext, opened: &Opened) -> Option<usize> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.line))
}

#[gpui_kit::test]
fn a_file_that_could_not_be_read_is_read_again_though_nobody_wrote_to_it_and_the_line_asked_for_waits(cx: &mut TestAppContext) {
    let folder = Folder::new("retry-line");
    let path = folder.file("a.txt");
    let rows: String = (1..=30).map(|number| format!("row {number}\n")).collect();
    write(&path, &rows, 1);
    if !locked(&path) {
        return;
    }
    let opened = open(cx, &folder.0);
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 12, window, cx));
    assert!(said(cx, &opened).starts_with("said: It cannot be read"), "{}", said(cx, &opened));
    assert_eq!(waiting(cx, &opened), Some(12), "the read that went wrong did not use the line up");

    // Still locked at the next look: it is asked for again, says the same, and keeps the line.
    later(cx, 3);
    frames(cx, &opened);
    assert!(said(cx, &opened).starts_with("said: It cannot be read"), "{}", said(cx, &opened));
    assert_eq!(waiting(cx, &opened), Some(12));

    // The lock is lifted and the file is as it was, the size and the time it was written: the next look reads it, and the line is picked.
    unlocked(&path);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), rows.trim_end(), "the file is read, and it was not written to");
    assert_eq!(waiting(cx, &opened), None, "the line was used when there was a text to use it in");
    let text = described(cx, &opened);
    assert!(text.contains("text, 30 lines") && text.contains("preview picked: L12\n"), "{text}");
}

#[gpui_kit::test]
fn a_table_that_could_not_be_read_is_read_again_as_a_table(cx: &mut TestAppContext) {
    let folder = Folder::new("retry-table");
    let path = folder.file("a.csv");
    write(&path, "name,count\napple,3\npear,12\n", 1);
    if !locked(&path) {
        return;
    }
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert!(said(cx, &opened).starts_with("said: It cannot be read"), "{}", said(cx, &opened));
    unlocked(&path);
    later(cx, 3);
    frames(cx, &opened);
    let text = described(cx, &opened);
    assert!(text.contains(") table, 2 columns, 2 rows"), "the file is asked for as it was asked for the first time, and that was a table: {text}");
}
