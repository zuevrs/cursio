//! What the width of a pane does to the history that the window keeps (`osc::rows_kept`): a terminal is made with the rows that its width allows, and is given the rows of its new width
//! before it is made that wide, whether the window resizes it or a picture of the server's own size comes. The ceiling of these tests is a few kilobytes
//! (`testkit::osc::with_ceiling`), so that a limit is reached by a few lines and not by a quarter of a gigabyte.

use super::*;
use crate::testkit::osc::with_ceiling;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, scrollback: usize, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// `count` lines that do not wrap at 10 columns.
fn lines(count: usize) -> Vec<u8> {
    (0..count).flat_map(|n| format!("l {n}\r\n").into_bytes()).collect()
}

fn held(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| terminal.read(cx).history())
}

#[gpui_kit::test]
fn a_terminal_has_the_rows_that_its_width_allows_when_it_is_made_and_when_it_is_resized(cx: &mut TestAppContext) {
    // 24,000 bytes hold 50 rows of 20 columns and 25 of 40.
    with_ceiling(24_000, || {
        let (_session, terminal) = attached_pane(61, 1000, cx);
        let sink = cx.update(|cx| terminal.read(cx).sink.clone());
        cx.update(|cx| terminal.update(cx, |t, _| t.set_size(20, 5, 8.0, 16.0)));
        sink.feed(&lines(300));
        assert_eq!(held(&terminal, cx), 50, "at 20 columns");

        cx.update(|cx| terminal.update(cx, |t, _| t.set_size(40, 5, 8.0, 16.0)));
        assert_eq!(held(&terminal, cx), 25, "made wider, the rows that its width cannot hold are let go of");
        sink.feed(&lines(300));
        assert_eq!(held(&terminal, cx), 25);

        cx.update(|cx| terminal.update(cx, |t, _| t.set_size(20, 5, 8.0, 16.0)));
        sink.feed(&lines(300));
        assert_eq!(held(&terminal, cx), 50, "made narrower, it may hold what 20 columns hold again");
    });
}

#[gpui_kit::test]
fn a_picture_of_another_width_from_the_server_is_put_in_with_the_rows_that_its_width_allows(cx: &mut TestAppContext) {
    with_ceiling(24_000, || {
        let (_session, terminal) = attached_pane(62, 1000, cx);
        let sink = cx.update(|cx| terminal.read(cx).sink.clone());
        // The pane was made at the width of a window of 80 columns; the server's picture is 20 columns wide.
        sink.put_in_picture(20, 5, b"");
        sink.feed(&lines(300));
        assert_eq!(held(&terminal, cx), 50, "the history has the room that 20 columns allow, and not the 12 rows that 80 columns allowed");
    });
}
