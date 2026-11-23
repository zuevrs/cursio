//! The palette's `Copy mode` in a window of GPUI's test platform: the Terminal pane in front goes into copy mode, and the same line takes it out again (`Command::CopyMode`).
//! The key is the pane's own action, and what the mode does in the pane is pinned in `view/copy_mode_window_tests.rs`; this is the window's part, which finds the pane in front.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

fn pane() -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    }
}

#[gpui_kit::test]
fn the_palette_line_takes_the_pane_in_front_into_copy_mode_and_the_same_line_takes_it_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, pane());
    let view = cx.update(|cx| workspace.read(cx).panes[&91].view.clone());
    let ask = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CopyMode, window, cx))).expect("the window is open");
    };
    ask(cx);
    assert!(cx.update(|cx| view.read(cx).in_copy_mode()), "the pane in front is in the mode");
    assert!(cx.update(|cx| workspace.read(cx).panes[&91].note.is_none()), "and the window has nothing to say about it");
    ask(cx);
    assert!(!cx.update(|cx| view.read(cx).in_copy_mode()), "the same line took it out");
}

/// The miniature that a tab shows when it is rested on or the overview is open reads the screen of every pane of it, whether or not the pane is in front.
#[gpui_kit::test]
fn the_miniature_of_a_pane_in_copy_mode_whose_history_was_let_go_of_finds_its_cursor_inside_the_screen(cx: &mut TestAppContext) {
    use alacritty_terminal::grid::Dimensions as _;
    use alacritty_terminal::index::{Column, Line, Point};
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    let (_guard, handle, workspace) = window(cx, pane());
    let terminal = cx.update(|cx| workspace.read(cx).panes[&91].terminal.clone());
    let text: String = (0..100).map(|number| format!("row {number}\r\n")).collect();
    cx.update(|cx| Processor::<StdSyncHandler>::new().advance(&mut *terminal.read(cx).term.lock(), text.as_bytes()));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CopyMode, window, cx))).expect("the window is open");
    // The cursor is far back in the history; then the tab waits behind another and its pane lets go of most of the history (`Terminal::lighten`).
    cx.update(|cx| {
        let mut term = terminal.read(cx).term.lock();
        let top = term.topmost_line();
        term.vi_goto_point(Point::new(top, Column(0)));
        term.set_options(alacritty_terminal::term::Config { scrolling_history: 5, ..Default::default() });
        assert!(term.vi_mode_cursor.point.line < term.topmost_line(), "the library leaves the cursor where there is no line: {:?}", term.vi_mode_cursor.point);
    });
    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    cx.update(|cx| {
        super::overview::art_from_terminal(terminal.read(cx), false, crate::layout::Rect::new(0.0, 0.0, 120.0, 80.0), theme);
    });
    let line = cx.update(|cx| terminal.read(cx).term.lock().vi_mode_cursor.point.line);
    assert_eq!(line, Line(-5), "the miniature found the cursor outside and put it on the oldest line that is kept");
}
