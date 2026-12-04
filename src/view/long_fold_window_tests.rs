//! A folded block in a window of GPUI's test platform: the pane draws the first and last rows of the block and one row that says how many
//! are left out, a press on that row shows them again, the pointer finds the line that is under it, and the wheel goes past the fold as
//! past one row. What the grid keeps, and what is selected, found and copied, is pinned in `cmdblocks::long_tests`.
use super::*;
use crate::osc::{self, Taps};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, PlatformInput, TestAppContext, point, px};
use gpui_kit::test::TestWindowExt as _;
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

/// A window of one pane, with a shell that says where its commands are.
pub(super) struct Pane {
    pub(super) handle: AnyWindowHandle,
    pub(super) terminal: Entity<Terminal>,
    pub(super) view: Entity<TerminalView>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Pane {
    pub(super) fn open(cx: &mut TestAppContext) -> Pane {
        Pane::open_after(cx, |_| {})
    }

    /// The same, and `setup` is run on the app after the kit is set up and before the window is made, so that what it sets is there for the window's
    /// first frame.
    pub(super) fn open_after(cx: &mut TestAppContext, setup: impl FnOnce(&mut gpui_kit::App)) -> Pane {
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
            setup(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        Pane { handle, terminal, view, parser: Processor::new(), taps: Taps::default() }
    }

    /// What the shell prints, as the screen takes it, with its marks.
    pub(super) fn feed(&mut self, cx: &mut TestAppContext, text: &str) {
        let (parser, taps) = (&mut self.parser, &mut self.taps);
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| {
                osc::advance(parser, &mut *terminal.term.lock(), taps, None, text.as_bytes());
                // Written into the screen here and not by the sink, so it is said here, as the sink says it.
                terminal.grid_changed();
            });
        });
    }

    /// A command that printed the numbers 1 to `count`, which began at `from`, and the prompt after it.
    pub(super) fn count(&mut self, cx: &mut TestAppContext, count: usize, from: u64) {
        self.feed(cx, &format!("\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq 1 {count}\r\n"));
        self.taps.now = Some(from);
        self.feed(cx, "\x1b]133;C\x07");
        let output: String = (1..=count).map(|n| format!("{n}\r\n")).collect();
        self.feed(cx, &output);
        self.taps.now = Some(from + 50);
        self.feed(cx, "\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    pub(super) fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    pub(super) fn fold(&self, cx: &mut TestAppContext, key: u64, folded: bool) {
        cx.update(|cx| self.terminal.update(cx, |terminal, _| terminal.set_folded(key, folded)));
    }

    fn is_folded(&self, cx: &mut TestAppContext, key: u64) -> bool {
        cx.update(|cx| self.terminal.read(cx).is_folded(key))
    }

    /// What the last frame drew of the folds.
    pub(super) fn drawn(&self, cx: &mut TestAppContext) -> Option<Screen> {
        cx.update(|cx| self.view.read(cx).fold.clone())
    }

    /// What the palette's command does in this pane: whether there was an output to fold or to show.
    fn ask_to_fold(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.update(cx, |view, cx| view.fold_long_output(cx)))
    }

    /// The pointer is on this row of the pane, near its left edge.
    fn point_at_row(&self, cx: &mut TestAppContext, row: usize) {
        cx.update(|cx| {
            self.view.update(cx, |view, _| {
                let at = view.geometry;
                view.pointer = Some(point(at.bounds.origin.x + px(4.0), at.bounds.origin.y + at.cell.height * (row as f32 + 0.5)));
            })
        });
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
fn the_wheel_goes_past_a_fold_as_past_one_row_and_stops_where_the_history_does(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_100_001);
    // Rows below the fold, more than a pane of the test window is tall once the fold has made the long output a few rows: the pane is
    // at the foot of them, and has the fold far above.
    pane.count(cx, 90, 9_100_101);
    pane.count(cx, 90, 9_100_201);
    pane.fold(cx, 9_100_001, true);
    pane.draw(cx);
    let rows_of = |cx: &mut TestAppContext| cx.update(|cx| pane.terminal.read(cx).fold_screen()).expect("a fold").rows;
    let top = cx.update(|cx| pane.terminal.read(cx).term.lock().grid().topmost_line().0);
    // One row up, again and again: every row of the pane moves down by one, whether the row that comes in at the top is a line or the
    // fold or a line beyond it, until the first row of the pane is the first of the history, and there the wheel stops.
    let (mut ups, mut seen_the_fold) = (0, false);
    loop {
        let before = rows_of(cx);
        cx.update(|cx| pane.terminal.read(cx).scroll_rows(1));
        let after = rows_of(cx);
        if after == before {
            break;
        }
        assert_eq!(after[1..], before[..before.len() - 1], "one row up, the {ups}th time");
        seen_the_fold |= after.iter().any(|shown| matches!(shown, long_fold::Shown::More(_)));
        ups += 1;
        assert!(ups < 1_000, "the pane goes on for ever");
    }
    assert!(ups > 20 && seen_the_fold, "the fold went by as a row of its own, in {ups} rows");
    assert_eq!(rows_of(cx)[0], long_fold::Shown::Line(top), "the pane stopped with the first line of the history on its first row");
    // The wheel that is turned on at the top does not run ahead of the pane: the same number of rows down is where the pane began.
    for _ in 0..20 {
        cx.update(|cx| pane.terminal.read(cx).scroll_rows(1));
    }
    for _ in 0..ups {
        cx.update(|cx| pane.terminal.read(cx).scroll_rows(-1));
    }
    let live = cx.update(|cx| pane.terminal.read(cx).term.lock().grid().display_offset());
    assert_eq!(live, 0, "the same number of rows down is where the pane began");
}

#[gpui_kit::test]
fn the_palette_command_folds_the_block_under_the_pointer_and_else_the_last_long_one_and_says_when_there_is_none(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.draw(cx);
    assert!(!pane.ask_to_fold(cx), "a pane that has printed nothing has no output to fold");

    // Two long outputs with a short one between them, each far over two screens of the pane.
    pane.count(cx, 400, 9_200_001);
    pane.count(cx, 3, 9_200_101);
    pane.count(cx, 400, 9_200_201);
    pane.draw(cx);
    assert!(pane.ask_to_fold(cx), "with the pointer nowhere the last long output is the one");
    assert!(pane.is_folded(cx, 9_200_201) && !pane.is_folded(cx, 9_200_001));
    assert!(pane.ask_to_fold(cx), "the same command shows it whole again");
    assert!(!pane.is_folded(cx, 9_200_201) && !pane.is_folded(cx, 9_200_001));

    // The pane is at the top of its history, where the first block begins, and the pointer is on a row of it.
    cx.update(|cx| pane.terminal.read(cx).term.lock().scroll_display(Scroll::Top));
    pane.draw(cx);
    pane.point_at_row(cx, 3);
    assert!(pane.ask_to_fold(cx));
    assert!(pane.is_folded(cx, 9_200_001) && !pane.is_folded(cx, 9_200_201), "the block under the pointer, and not the last");
    assert!(pane.ask_to_fold(cx));
    assert!(!pane.is_folded(cx, 9_200_001), "and the same block is shown whole by the same command");
}

#[gpui_kit::test]
fn a_fold_that_stands_asks_for_no_frame_of_its_own_while_the_pane_is_at_rest(cx: &mut TestAppContext) {
    // The motion clock is pinned and moves only by the steps below, with the executor's: on the wall's clock what the pane times by it (a fade,
    // a blink) went by the time that the steps took, which is longer under load, and a window of two seconds then held one more of them than
    // the one before it.
    let _clock = crate::widgets::step_clock_in_test();
    let _guard = crate::probe::lock_window();
    // The kit's scrollbar holds itself in view for two seconds of the REAL clock after the pane's offset moved, and at the end of each hold asks
    // for a frame by a timer of the executor's clock for what is left of the two seconds. On a stepped clock that is a frame in about each two
    // stepped seconds, each a little sooner than the one before by the real time that the steps took, so a window of two stepped seconds holds
    // one of them or two as the machine is quick or slow, and none of them is the fold's. Its hold is put to nothing, from before the window's
    // first frame (that frame set the first timer going, which fired once at the second second), so that what is counted is what the pane and
    // its fold ask for.
    let mut pane = Pane::open_after(cx, |cx| {
        let theme = gpui_kit::base::Theme::global_mut(cx);
        theme.scrollbar = theme.scrollbar.clone().with_motion(gpui_kit::base::ScrollbarMotion::default().with_idle(Duration::ZERO));
    });
    pane.count(cx, 3_000, 9_300_001);
    pane.draw(cx);
    // Each change that the pane or its terminal announces is a frame that is asked for. Who asked, and at which step, is kept for the words of
    // a failure.
    let frames = Rc::new(Cell::new(0u32));
    let step = Rc::new(Cell::new(0u32));
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    cx.update(|cx| {
        {
            let (counted, step, asked) = (frames.clone(), step.clone(), asked.clone());
            cx.observe(&pane.view, move |_, _| {
                counted.set(counted.get() + 1);
                asked.borrow_mut().push(format!("pane@{}", step.get()));
            })
            .detach();
        }
        {
            let (counted, step, asked) = (frames.clone(), step.clone(), asked.clone());
            cx.observe(&pane.terminal, move |_, _| {
                counted.set(counted.get() + 1);
                asked.borrow_mut().push(format!("terminal@{}", step.get()));
            })
            .detach();
        }
    });
    // Two seconds of a window at rest, a step of the clock for each frame of a sixty to the second.
    let two_seconds = |cx: &mut TestAppContext| {
        frames.set(0);
        for _ in 0..120 {
            step.set(step.get() + 1);
            cx.executor().advance_clock(Duration::from_millis(16));
            crate::widgets::advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
        }
        frames.get()
    };
    // A change of what the pane shows may be followed by a frame of its own, once; the two seconds after that are the pane at rest.
    let at_rest = |cx: &mut TestAppContext| (two_seconds(cx), two_seconds(cx));
    let without = at_rest(cx);
    pane.fold(cx, 9_300_001, true);
    pane.draw(cx);
    assert!(pane.drawn(cx).is_some(), "the fold stands");
    let folded = at_rest(cx);
    pane.fold(cx, 9_300_001, false);
    pane.draw(cx);
    let unfolded = at_rest(cx);
    // The same as the pane that never had a fold, which is none or whatever the pane asks for by itself.
    assert_eq!(
        (folded.1, unfolded.1),
        (without.1, without.1),
        "frames in two seconds at rest, after the first two (no fold, a fold, none again): {without:?}, {folded:?}, {unfolded:?}; asked by {:?}",
        asked.borrow()
    );
}
