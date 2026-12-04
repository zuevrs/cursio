//! The terminal's own ways into its rows say that they changed (`Sink::found`, fix104 g3, b335): the size, the history cleared, let go of and
//! taken back each move the state the blocks are kept for, and a scroll, a fold and the same size again do not (the blocks of the rows are the
//! same for all of those, and they are not read again). The sink's own writers are pinned in `session_found_tests`.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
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

/// A prompt, a command that printed two lines and the prompt after it, as a shell with its marks prints them.
const BLOCK: &[u8] = b"\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07a\r\nb\r\n\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07";

fn version(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| terminal.read(cx).grid_version())
}

#[gpui_kit::test]
fn a_size_that_moves_the_rows_says_so_and_the_same_size_again_does_not(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(61, 100, cx);
    let start = version(&terminal, cx);
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0))));
    let sized = version(&terminal, cx);
    assert!(sized > start, "a screen of other rows is a change");
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 31, 8.0, 16.0))));
    let lower = version(&terminal, cx);
    assert!(lower > sized, "one row more is a change again");
    assert!(!cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 31, 8.0, 16.0))));
    assert_eq!(version(&terminal, cx), lower, "the size it has is no change");
}

#[gpui_kit::test]
fn a_size_that_was_changed_under_the_terminal_is_put_back_and_says_so(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(66, 100, cx);
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0))));
    // Someone else gave the screen another size (the server's picture does that): the terminal still has the size that it asked for.
    cx.update(|cx| terminal.read(cx).term.lock().resize(GridSize { cols: 50, rows: 10 }));
    let before = version(&terminal, cx);
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.set_size(100, 30, 8.0, 16.0))), "the screen is laid out again");
    assert!(version(&terminal, cx) > before, "and that is a change of the rows");
}

#[gpui_kit::test]
fn clearing_the_history_says_so(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(62, 100, cx);
    let before = version(&terminal, cx);
    cx.update(|cx| terminal.read(cx).clear_scrollback());
    assert!(version(&terminal, cx) > before);
}

#[gpui_kit::test]
fn letting_go_of_the_history_and_taking_it_back_each_say_so_and_only_when_they_did_something(cx: &mut TestAppContext) {
    // Only a history longer than what is kept (`LIGHT_LINES`) is let go of.
    let (_session, terminal) = attached_pane(63, LIGHT_LINES + 1_000, cx);
    let before = version(&terminal, cx);
    assert!(cx.update(|cx| terminal.update(cx, |t, _| t.lighten())), "the history is let go of");
    let light = version(&terminal, cx);
    assert!(light > before);
    assert!(!cx.update(|cx| terminal.update(cx, |t, _| t.lighten())), "and not twice");
    assert_eq!(version(&terminal, cx), light);
    cx.update(|cx| terminal.update(cx, |t, _| t.restore()));
    let back = version(&terminal, cx);
    assert!(back > light, "taking the history back is a write too");
    cx.update(|cx| terminal.update(cx, |t, _| t.restore()));
    assert_eq!(version(&terminal, cx), back, "a terminal that was not let go of has nothing to take back");
}

#[gpui_kit::test]
fn a_scroll_and_a_fold_are_no_change_of_the_rows(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(64, 100, cx);
    let before = version(&terminal, cx);
    cx.update(|cx| terminal.read(cx).scroll(Scroll::Top));
    cx.update(|cx| terminal.read(cx).scroll(Scroll::Delta(-1)));
    cx.update(|cx| terminal.update(cx, |t, _| t.set_folded(1_700_000_000_000, true)));
    cx.update(|cx| terminal.update(cx, |t, _| t.set_folded(1_700_000_000_000, false)));
    assert_eq!(version(&terminal, cx), before, "the pane looks at other rows, which are the same rows");
}

#[gpui_kit::test]
fn the_terminal_gives_its_blocks_again_until_the_sink_has_printed_something(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(65, 100, cx);
    let (sink, term) = cx.update(|cx| {
        let terminal = terminal.read(cx);
        (terminal.sink.clone(), terminal.term.clone())
    });
    let ask = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let terminal = terminal.read(cx);
            let term = term.lock();
            terminal.blocks(&term)
        })
    };
    let empty = ask(cx);
    assert!(Arc::ptr_eq(&empty, &ask(cx)), "nothing was written: the same blocks");
    sink.feed(BLOCK);
    let with_block = ask(cx);
    assert!(!Arc::ptr_eq(&empty, &with_block), "the sink wrote: the blocks are read again");
    assert!(with_block.last_with_output().is_some(), "and they are the ones of the screen with the block");
    assert!(Arc::ptr_eq(&with_block, &ask(cx)));
}
