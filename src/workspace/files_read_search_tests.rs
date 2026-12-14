//! The one search and the Files card read the files of a project once between them: while the card reads, the search borrows the card's provisional list (`goto_files`) and starts no read of its
//! own, so the end of the card's read has to reach a search that is open. The read that is out is the stand-in of `read_later`, and the files are those of a folder that the test made. The search is
//! asked how many rows it lists; nothing here pins a word or a look.

use super::list_letters_tests::{press, stand};
use super::*;
use crate::read_later::stood;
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

/// How many rows the one search lists for what is typed in it.
fn rows_of_the_search(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    let said = cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the one search is open");
    let first = said.lines().next().unwrap_or_default();
    let count = first.rsplit(", ").next().and_then(|tail| tail.split(' ').next()).unwrap_or_default();
    count.parse().unwrap_or_else(|_| panic!("the first line of {said:?} ends with a count of rows"))
}

#[gpui_kit::test]
fn a_one_search_that_waited_for_the_files_card_lists_the_files_when_the_card_has_read_them(cx: &mut TestAppContext) {
    // The folder of the project holds a folder and nothing else, so the tree has read no file and the card's provisional list is empty until its read comes.
    let (_guard, handle, view, dir) = stand(cx, "search-after-the-card-read", &[], false);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub").join("quincunx.txt"), "text\n").unwrap();
    cx.update(|cx| view.update(cx, |ws, _| ws.tabs[0].kept_with = Some(dir.clone())));
    press(cx, handle, "cmd-alt-f");
    let stalled = stood::hold();
    press(cx, handle, "cmd-shift-b");
    type_text(cx, handle, "quincunx");
    assert!(view.read_with(cx, |ws, _| ws.files.reading.is_some()), "the card's read of the project is out");
    // The one search opens while the card reads: it borrows the provisional list, and there is nothing in it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_one("quincunx", window, cx))).expect("the window is open");
    cx.executor().run_until_parked();
    assert_eq!(rows_of_the_search(cx, &view), 0, "nothing is known of the files before the card's read comes");
    // The card's read comes (the disk answers the second time), and nothing is typed in the search: it is told, and lists the file.
    drop(stalled);
    cx.update(|cx| view.update(cx, |ws, cx| ws.search_again(cx)));
    cx.executor().run_until_parked();
    assert!(view.read_with(cx, |ws, _| ws.files.reading.is_none()), "the read has ended");
    assert_eq!(rows_of_the_search(cx, &view), 1, "the search that is open lists the file that the read brought");
    let _ = std::fs::remove_dir_all(&dir);
}
