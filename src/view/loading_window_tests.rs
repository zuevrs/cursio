//! A pane of another Computer that is still blank, waiting for the server's picture of it (`t5` of `build97_p3_threads_browser_computers`): after
//! `LOADING_AFTER` (400 ms) it says `Loading from NAME` at its top left, and the first screen takes the line away; a pane of this Mac, a
//! pane whose line is down and a pane that has its screen never say it. The windows are of GPUI's test platform; the session is one that is closed,
//! so the picture comes only when a test says that it did.
use super::*;
use crate::session::Session;
use crate::terminal::LOADING_AFTER;
use crate::theme::Appearance;
use crate::wire::{PaneInfo, pane_info_for_test};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window of one pane that was attached on a session of the Computer `machine` (of this Mac when there is none), and has been given no screen.
fn open(cx: &mut TestAppContext, machine: Option<&str>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>) {
    let guard = crate::probe::lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    if let Some(name) = machine {
        session.set_machine_for_test(name);
    }
    let info = PaneInfo { scrollback: 1000, ..pane_info_for_test(7) };
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
    session.unregister(7);
    let (handle, _view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
        })
        .expect("a window")
    });
    (guard, handle, terminal)
}

/// Whether the window draws the line: a frame is drawn twice, with the name taken away between them, so that what is read is what the last frame drew.
fn says_loading(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget_exact("terminal-loading");
        window.render_frame(cx);
        crate::probe::all().lines().any(|line| line.starts_with("terminal-loading: "))
    })
    .expect("the window is open")
}

/// Time goes by for the window's clock, the timers of the pane and the widgets' own.
fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

#[test]
fn the_words_say_where_the_screen_is_loaded_from() {
    assert_eq!(loading_words("devbox"), "Loading from devbox");
    assert_eq!(loading_words("build box 2"), "Loading from build box 2");
}

#[gpui_kit::test]
fn a_pane_of_a_computer_that_is_blank_for_400_ms_says_where_it_loads_from_and_the_first_screen_takes_the_line_away(cx: &mut TestAppContext) {
    let (_guard, handle, terminal) = open(cx, Some("devbox"));
    assert!(!says_loading(cx, handle), "a pane that has just asked is not yet loading, it is a blink");
    wait(cx, LOADING_AFTER - Duration::from_millis(100));
    assert!(!says_loading(cx, handle), "300 ms is still a blink");
    assert_eq!(cx.update(|cx| terminal.read(cx).loading_from()), None);
    wait(cx, Duration::from_millis(150));
    assert!(says_loading(cx, handle), "after 400 ms the blank pane says where it waits for");
    assert_eq!(cx.update(|cx| terminal.read(cx).loading_from()).as_deref(), Some("devbox"));

    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.first_screen_for_test(b"hello\r\n")));
    wait(cx, Duration::from_millis(20));
    assert!(!says_loading(cx, handle), "the first screen takes the line away");
    assert_eq!(cx.update(|cx| terminal.read(cx).loading_from()), None);
    wait(cx, Duration::from_secs(5));
    assert!(!says_loading(cx, handle), "and nothing brings it back");
}

#[gpui_kit::test]
fn a_screen_that_comes_inside_the_400_ms_never_has_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal) = open(cx, Some("devbox"));
    wait(cx, Duration::from_millis(200));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.first_screen_for_test(b"hello\r\n")));
    wait(cx, Duration::from_millis(20));
    for _ in 0..3 {
        assert!(!says_loading(cx, handle));
        wait(cx, Duration::from_millis(400));
    }
}

#[gpui_kit::test]
fn a_pane_of_this_mac_never_says_it_is_loading_however_long_it_is_blank(cx: &mut TestAppContext) {
    let (_guard, handle, terminal) = open(cx, None);
    wait(cx, Duration::from_secs(3));
    assert!(!says_loading(cx, handle));
    assert_eq!(cx.update(|cx| terminal.read(cx).loading_from()), None);
}

#[gpui_kit::test]
fn a_line_that_is_down_is_told_by_the_banner_of_the_pane_and_not_by_the_loading_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal) = open(cx, Some("devbox"));
    wait(cx, Duration::from_millis(500));
    assert!(says_loading(cx, handle));
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        terminal.reconnecting = true;
        cx.notify();
    }));
    assert!(!says_loading(cx, handle), "while the line is picked up again the banner says it");
    cx.update(|cx| terminal.update(cx, |terminal, cx| {
        terminal.reconnecting = false;
        cx.notify();
    }));
    assert!(says_loading(cx, handle), "and the wait that is still on goes on");
}
