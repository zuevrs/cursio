//! A folded block in a window of GPUI's test platform: the pane draws the first and last rows of the block and one row that says how many
//! are left out, a press on that row shows them again, the pointer finds the line that is under it, and the wheel goes past the fold as
//! past one row. What the grid keeps, and what is selected, found and copied, is pinned in `cmdblocks::long_tests`.
use super::*;
use crate::osc::{self, Taps};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::{PaneInfo, pane_info_for_test};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, PlatformInput, TestAppContext, point, px};
use gpui_kit::test::TestWindowExt as _;

/// A window of one pane, with a shell that says where its commands are.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Pane {
    fn open(cx: &mut TestAppContext) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        // The pane keeps the history of a shell that has printed 3,000 rows (the stand-in's own is 100 rows, which would let the block's
        // marks go before the fold is asked for).
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), scrollback: 20_000, ..pane_info_for_test(82) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(82);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        Pane { handle, terminal, view, parser: Processor::new(), taps: Taps::default() }
    }

    /// What the shell prints, as the screen takes it, with its marks.
    fn feed(&mut self, cx: &mut TestAppContext, text: &str) {
        let (parser, taps) = (&mut self.parser, &mut self.taps);
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| osc::advance(parser, &mut *terminal.term.lock(), taps, None, text.as_bytes()));
        });
    }

    /// A command that printed the numbers 1 to `count`, which began at `from`, and the prompt after it.
    fn count(&mut self, cx: &mut TestAppContext, count: usize, from: u64) {
        self.feed(cx, &format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq 1 {count}\r\n"));
        self.taps.now = Some(from);
        self.feed(cx, "\x1b]133;C\x07");
        let output: String = (1..=count).map(|n| format!("{n}\r\n")).collect();
        self.feed(cx, &output);
        self.taps.now = Some(from + 50);
        self.feed(cx, "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    fn fold(&self, cx: &mut TestAppContext, key: u64, folded: bool) {
        cx.update(|cx| self.terminal.update(cx, |terminal, _| terminal.set_folded(key, folded)));
    }

    fn is_folded(&self, cx: &mut TestAppContext, key: u64) -> bool {
        cx.update(|cx| self.terminal.read(cx).is_folded(key))
    }

    /// What the last frame drew of the folds.
    fn drawn(&self, cx: &mut TestAppContext) -> Option<Screen> {
        cx.update(|cx| self.view.read(cx).fold.clone())
    }

    /// The left button, pressed and let go at this point of the window.
    fn press(&self, cx: &mut TestAppContext, (x, y): (f32, f32)) {
        cx.update_window(self.handle, |_, window, cx| {
            let position = point(px(x), px(y));
            window.dispatch_event(
                PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1 }),
                cx,
            );
        })
        .expect("the window is open");
    }
}

#[gpui_kit::test]
fn a_folded_block_is_its_ends_and_one_row_that_a_press_shows_the_rest_of(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_000_001);
    pane.draw(cx);
    assert!(pane.drawn(cx).is_none(), "nothing is folded that the person did not ask to fold");
    assert!(crate::probe::drawn_of("block-long-more").is_none());

    pane.fold(cx, 9_000_001, true);
    pane.draw(cx);
    let screen = pane.drawn(cx).expect("the frame drew the fold");
    let (row, hidden) = screen.more_rows().next().map(|(row, hidden)| (row, *hidden)).expect("one row says how many are left out");
    assert_eq!(hidden.count(), 2_984);
    let text = cx.update(|cx| pane.terminal.read(cx).screen_text());
    assert!(text.contains("\n2984 more lines\n"), "{text}");
    assert!(!text.contains("\n1500\n"), "{text}");
    assert!(text.contains("\n8\n") && text.contains("\n2993\n"), "the last of the head and the first of the tail stand either side: {text}");

    // The row is named for a script, and stands where the pane keeps the place for it: the cell height times its row.
    let (x, y) = crate::probe::centre("block-long-more").expect("the row is named");
    let (cell_h, top) = cx.update(|cx| {
        let view = pane.view.read(cx);
        (f32::from(view.geometry.cell.height), f32::from(view.geometry.bounds.origin.y))
    });
    assert!((y - (top + (row as f32 + 0.5) * cell_h)).abs() < 1.0, "row {row} of cells {cell_h} high from {top}: the row is at {y}");

    // The pointer finds the line of the grid that is drawn under it: the first line the fold leaves out on its row, and the first of the
    // tail on the next.
    let line_at = |cx: &mut TestAppContext, row: usize| {
        cx.update(|cx| {
            let view = pane.view.read(cx);
            let at = point(view.geometry.bounds.origin.x + px(2.0), view.geometry.bounds.origin.y + px((row as f32 + 0.5) * cell_h));
            view.grid_point(at, cx).0.line.0
        })
    };
    assert_eq!(line_at(cx, row), hidden.first);
    assert_eq!(line_at(cx, row + 1), hidden.last + 1);
    assert_eq!(line_at(cx, row - 1), hidden.first - 1);

    pane.press(cx, (x, y));
    pane.draw(cx);
    assert!(!pane.is_folded(cx, 9_000_001), "a press on the row shows the rest");
    assert!(pane.drawn(cx).is_none());
    assert!(crate::probe::drawn_of("block-long-more").is_none(), "and the row is gone");
}

#[gpui_kit::test]
fn the_wheel_goes_past_a_fold_as_past_one_row(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_100_001);
    pane.fold(cx, 9_100_001, true);
    pane.draw(cx);
    let rows_of = |cx: &mut TestAppContext| cx.update(|cx| pane.terminal.read(cx).fold_screen()).expect("a fold").rows;
    // One row up, again and again: what was the row above the last one is the last one, whether it is a line, or the fold, or the
    // line beyond it, and the pane never gets stuck on the same rows while the fold goes by.
    let mut seen_the_fold_last = false;
    for _ in 0..40 {
        let before = rows_of(cx);
        cx.update(|cx| pane.terminal.read(cx).scroll_rows(1));
        let after = rows_of(cx);
        let wanted = before[before.len() - 2];
        assert_eq!(after.last(), Some(&wanted), "one row up");
        seen_the_fold_last |= matches!(wanted, long_fold::Shown::More(_));
    }
    assert!(seen_the_fold_last, "the fold went by as a row of its own");
    // And back down by as many.
    for _ in 0..40 {
        cx.update(|cx| pane.terminal.read(cx).scroll_rows(-1));
    }
    let live = cx.update(|cx| pane.terminal.read(cx).term.lock().grid().display_offset());
    assert_eq!(live, 0, "the same number of rows down is where the pane began");
}
