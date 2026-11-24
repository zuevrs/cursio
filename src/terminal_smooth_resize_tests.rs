//! A program told the size of its pane only once the size has stood still (`terminal.smooth_resize`, b3500). The text of the pane has the size of every frame whatever the setting says, and what
//! the setting moves is when the server is told that size (`Terminal::sent`). The first tests give the time to `set_size_at`, so that they walk it with no sleep; the last one is a window
//! that is dragged, and it moves the clock of the window's waits by hand.

use super::*;
use crate::resize_settle::QUIET;
use crate::theme::{Appearance, Theme};
use crate::view::TerminalView;
use crate::wire::{PaneInfo, pane_info_for_test};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, px, size};
use std::time::{Duration, Instant};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 100, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The pane at a frame of `when`, 30 rows and `cols` columns of 8 by 16: whether its text had to be laid out again.
fn frame(cx: &mut TestAppContext, terminal: &Entity<Terminal>, cols: u16, when: Instant) -> bool {
    cx.update(|cx| terminal.update(cx, |t, _| t.set_size_at(cols, 30, 8.0, 16.0, when)))
}

/// The columns that the pane's own copy of the screen has, and the columns of the size that the server was last told.
fn seen(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (usize, Option<u16>) {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        (terminal.term.lock().columns(), terminal.sent.map(|sent| sent.0))
    })
}

fn smooth(cx: &mut TestAppContext, terminal: &Entity<Terminal>, on: bool) {
    cx.update(|cx| terminal.update(cx, |t, _| t.set_smooth_resize(on)));
}

#[gpui_kit::test]
fn with_the_setting_off_the_server_is_told_every_size_as_the_pane_takes_it(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(61, cx);
    let start = Instant::now();
    for (step, cols) in [100u16, 99, 98, 97].into_iter().enumerate() {
        frame(cx, &terminal, cols, start + ms(16 * step as u64));
        assert_eq!(seen(cx, &terminal), (cols as usize, Some(cols)), "told as it came, which is what a pane has always done");
    }
}

#[gpui_kit::test]
fn with_the_setting_on_the_text_follows_each_frame_and_the_server_is_told_the_size_that_stood_still(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(62, cx);
    smooth(cx, &terminal, true);
    let start = Instant::now();
    // The first size is told at once: a program that was told none is not drawing yet.
    frame(cx, &terminal, 100, start);
    assert_eq!(seen(cx, &terminal), (100, Some(100)));
    // A drag: a column narrower at each frame.
    for step in 1..=20u16 {
        assert!(frame(cx, &terminal, 100 - step, start + ms(16 * step as u64)), "the text is laid out again at each frame");
        assert_eq!(seen(cx, &terminal), ((100 - step) as usize, Some(100)), "the text has this frame's size, and the server has still the first");
    }
    let end = start + ms(16 * 20);
    frame(cx, &terminal, 80, end + ms(60));
    assert_eq!(seen(cx, &terminal), (80, Some(100)), "60 ms of stillness is not enough");
    frame(cx, &terminal, 80, end + QUIET);
    assert_eq!(seen(cx, &terminal), (80, Some(80)), "and the quiet time is");
}

#[gpui_kit::test]
fn a_size_that_the_drag_comes_back_from_is_never_told(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(63, cx);
    smooth(cx, &terminal, true);
    let start = Instant::now();
    frame(cx, &terminal, 100, start);
    frame(cx, &terminal, 90, start + ms(16));
    frame(cx, &terminal, 100, start + ms(32));
    frame(cx, &terminal, 100, start + ms(600));
    assert_eq!(seen(cx, &terminal), (100, Some(100)), "the pane was dragged out and back: the program has never heard of 90");
}

#[gpui_kit::test]
fn turning_the_setting_off_while_a_size_is_held_tells_it_at_the_next_frame(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(64, cx);
    smooth(cx, &terminal, true);
    let start = Instant::now();
    frame(cx, &terminal, 100, start);
    frame(cx, &terminal, 90, start + ms(16));
    assert_eq!(seen(cx, &terminal), (90, Some(100)), "held");
    smooth(cx, &terminal, false);
    frame(cx, &terminal, 90, start + ms(32));
    assert_eq!(seen(cx, &terminal), (90, Some(90)), "told at once, with no wait of the quiet time");
}

#[gpui_kit::test]
fn a_change_of_the_cell_is_a_size_like_any_other_and_is_held_as_well(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(65, cx);
    smooth(cx, &terminal, true);
    let start = Instant::now();
    frame(cx, &terminal, 100, start);
    // A larger font changes the cell, and the columns with it: it is a size like any other.
    cx.update(|cx| terminal.update(cx, |t, _| t.set_size_at(90, 30, 9.0, 18.0, start + ms(16))));
    let told = cx.update(|cx| terminal.read(cx).sent);
    assert_eq!(told, Some((100, 30, 8, 16)), "the server has the size of the first frame until the new one has stood");
    cx.update(|cx| terminal.update(cx, |t, _| t.set_size_at(90, 30, 9.0, 18.0, start + ms(16) + QUIET)));
    let told = cx.update(|cx| terminal.read(cx).sent);
    assert_eq!(told, Some((90, 30, 9, 18)), "and then it has the new one, the cell with it");
}

/// A window of one pane that is a terminal's view, as the tests of the cursor have it.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
}

impl Pane {
    fn open(id: u32, cx: &mut TestAppContext) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = pane_info_for_test(id);
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        Pane { handle, terminal, view }
    }

    /// The window is this wide and this high, and two frames are drawn at it, as they are while an edge is dragged.
    fn resize(&self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.update_window(self.handle, |_, window, cx| {
            window.resize(size(px(width), px(height)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    fn seen(&self, cx: &mut TestAppContext) -> (usize, Option<u16>) {
        seen(cx, &self.terminal)
    }

    /// Whether the pane has asked to be drawn again at a time of its own.
    fn waits(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).wake_pending())
    }
}

#[gpui_kit::test]
fn a_dragged_window_tells_the_program_the_size_it_stopped_at_by_the_frame_the_pane_asked_for(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // The clock of the window's waits moves only when the test moves it.
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(66, cx);
    pane.resize(cx, 900.0, 600.0);
    let (first_columns, told) = pane.seen(cx);
    assert_eq!(told.map(usize::from), Some(first_columns), "with the setting off, the size of the window is told at once");
    smooth(cx, &pane.terminal, true);
    let mut columns = first_columns;
    for step in 1..=5 {
        pane.resize(cx, 900.0 - 40.0 * step as f32, 600.0);
        crate::widgets::advance_clock(ms(16));
        let now = pane.seen(cx).0;
        assert!(now < columns, "the text of the pane follows the edge at each step: {now} columns after {columns}");
        columns = now;
    }
    assert_eq!(pane.seen(cx), (columns, told), "and the server has been told none of the sizes on the way");
    assert!(pane.waits(cx), "the pane asked for a frame at the time the size will have stood still, because a window that is let alone draws none");
    // The drag ends, and nobody draws anything: the frame that was asked for is the one.
    crate::widgets::advance_clock(ms(200));
    cx.executor().advance_clock(ms(200));
    cx.run_until_parked();
    assert!(!pane.waits(cx), "the wake went off");
    pane.draw(cx);
    assert_eq!(pane.seen(cx), (columns, Some(columns as u16)), "and the frame told the server the size the pane stopped at");
}
