//! A pane that another window holds at another size, from the side of the window that is shown it (`cede`, `Terminal::set_size`; build108, t4,
//! the hunt line b492). The other window's size reaches this one as the server's pictures of the pane, which a test puts in by hand
//! (`picture_for_test`); the frames are `set_size` calls with the size of the window's own space, as the element makes them.
use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 1_000, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// A frame of the window: the size of its own space, asked of the pane.
fn frame(terminal: &Entity<Terminal>, cx: &mut TestAppContext, cols: u16, rows: u16) -> bool {
    cx.update(|cx| terminal.update(cx, |t, _| t.set_size(cols, rows, 8.0, 16.0)))
}

/// The server's picture of the pane at the size another window gave it.
fn picture(terminal: &Entity<Terminal>, cx: &mut TestAppContext, cols: u16, rows: u16) {
    cx.update(|cx| terminal.read(cx).picture_for_test(cols, rows, "line\r\n"));
}

fn grid(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> (usize, usize) {
    cx.update(|cx| {
        let term = terminal.read(cx).term.lock();
        (term.columns(), term.screen_lines())
    })
}

fn ceded(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> Option<(u16, u16)> {
    cx.update(|cx| terminal.read(cx).ceded())
}

/// A window of 100 x 30 that is shown the pane at 80 x 24, which it asks about once and which answers with the same size: the pane is held.
fn held_at_80_by_24(terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
    assert!(frame(terminal, cx, 100, 30), "the first frame sizes the grid");
    picture(terminal, cx, 80, 24);
    assert!(!frame(terminal, cx, 100, 30), "a picture of another size is asked about, not undone");
    picture(terminal, cx, 80, 24);
    assert!(!frame(terminal, cx, 100, 30));
    assert_eq!(ceded(terminal, cx), Some((80, 24)));
}

#[gpui_kit::test]
fn a_picture_of_another_size_is_not_undone_while_it_is_asked_about_so_the_widths_do_not_flicker(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(61, cx);
    assert!(frame(&terminal, cx, 100, 30));
    assert_eq!(grid(&terminal, cx), (100, 30));

    picture(&terminal, cx, 80, 24);
    for turn in 0..4 {
        assert!(!frame(&terminal, cx, 100, 30), "frame {turn}: nothing is resized by this window");
        assert_eq!(grid(&terminal, cx), (80, 24), "frame {turn}: the grid is the pane's, whatever the window's own space is");
    }
    assert_eq!(ceded(&terminal, cx), None, "nothing is known until the answer comes, so there is no note");
}

#[gpui_kit::test]
fn an_answer_of_another_size_holds_the_pane_and_the_grid_follows_the_window_that_has_it(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(62, cx);
    held_at_80_by_24(&terminal, cx);
    assert_eq!(grid(&terminal, cx), (80, 24));

    // The other window moves the pane: the grid follows it, and the size is not said again.
    picture(&terminal, cx, 90, 28);
    assert!(!frame(&terminal, cx, 100, 30));
    assert_eq!(grid(&terminal, cx), (90, 28));
    assert_eq!(ceded(&terminal, cx), Some((90, 28)));
    // A frame that sees nothing new is quiet too.
    assert!(!frame(&terminal, cx, 100, 30));
    assert_eq!(ceded(&terminal, cx), Some((90, 28)));
}

#[gpui_kit::test]
fn an_answer_of_the_size_asked_for_means_the_pane_was_given_and_there_is_no_note(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(63, cx);
    assert!(frame(&terminal, cx, 100, 30));
    picture(&terminal, cx, 80, 24);
    assert!(!frame(&terminal, cx, 100, 30), "asked about");
    // The server took the size and answered with the pane at it.
    picture(&terminal, cx, 100, 30);
    assert!(!frame(&terminal, cx, 100, 30));
    assert_eq!(grid(&terminal, cx), (100, 30));
    assert_eq!(ceded(&terminal, cx), None);
    // And it is a window with its pane as it was: a grid that nothing explains is put back at once.
    cx.update(|cx| terminal.read(cx).term.lock().resize(GridSize { cols: 70, rows: 20 }));
    assert!(frame(&terminal, cx, 100, 30));
    assert_eq!(grid(&terminal, cx), (100, 30));
    assert_eq!(ceded(&terminal, cx), None);
}

#[gpui_kit::test]
fn the_note_goes_when_the_pane_comes_back_to_the_size_of_this_window(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(64, cx);
    held_at_80_by_24(&terminal, cx);
    // The other window leaves, and the pane goes back to the size this window asked for.
    picture(&terminal, cx, 100, 30);
    assert!(!frame(&terminal, cx, 100, 30));
    assert_eq!(grid(&terminal, cx), (100, 30));
    assert_eq!(ceded(&terminal, cx), None);
}

#[gpui_kit::test]
fn a_new_size_of_the_windows_own_space_forgets_the_hold_and_asks_for_the_pane_again(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(65, cx);
    held_at_80_by_24(&terminal, cx);
    assert!(frame(&terminal, cx, 120, 40), "the window was resized by a person: the grid is that size at once");
    assert_eq!(grid(&terminal, cx), (120, 40));
    assert_eq!(ceded(&terminal, cx), None);
}

#[gpui_kit::test]
fn a_connection_that_is_made_again_forgets_the_hold(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(66, cx);
    held_at_80_by_24(&terminal, cx);
    cx.update(|cx| terminal.update(cx, |t, cx| t.handle_events(vec![Incoming::Reconnected], cx)));
    assert_eq!(ceded(&terminal, cx), None);
}

#[gpui_kit::test]
fn taking_the_pane_by_the_note_ends_the_hold_and_the_next_frame_has_the_size_of_this_window(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(67, cx);
    held_at_80_by_24(&terminal, cx);
    cx.update(|cx| terminal.update(cx, |t, _| t.take_size()));
    assert_eq!(ceded(&terminal, cx), None, "the note is gone in the same turn");
    assert!(frame(&terminal, cx, 100, 30), "and the size is said again as a size that is new");
    assert_eq!(grid(&terminal, cx), (100, 30));
    assert!(!frame(&terminal, cx, 100, 30));
}

#[gpui_kit::test]
fn taking_the_pane_where_nothing_holds_it_does_nothing(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(68, cx);
    assert!(frame(&terminal, cx, 100, 30));
    cx.update(|cx| terminal.update(cx, |t, _| t.take_size()));
    assert!(!frame(&terminal, cx, 100, 30), "no ask went out, so the next frame has nothing to say");
    assert_eq!(ceded(&terminal, cx), None);
}

#[gpui_kit::test]
fn a_picture_of_a_size_that_is_too_large_or_too_small_is_held_at_what_a_pane_can_have(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(69, cx);
    assert!(frame(&terminal, cx, 100, 30));
    for (asked, kept) in [((u16::MAX, u16::MAX), (2000, 1000)), ((0, 0), (1, 1))] {
        picture(&terminal, cx, asked.0, asked.1);
        assert!(!frame(&terminal, cx, 100, 30));
        picture(&terminal, cx, asked.0, asked.1);
        assert!(!frame(&terminal, cx, 100, 30));
        assert_eq!(ceded(&terminal, cx), Some(kept), "a picture of {asked:?}");
    }
}
