//! A sheet of the shell over the window tells the window under it that it is covered, and says when it is gone, so the notice that a newer
//! Cursio is out waits while one is open (`Workspace::update_covered`, `Shell::render`; what the notice does with it is pinned beside the
//! notice, in `workspace/update_card_tests.rs`). The shell is GPUI's test platform over a session that is closed; the first screen shows
//! agents that the test gives (`welcome_ui::stand_in_agents`), so nothing of this Mac is asked. These run in the offscreen shape, which has the
//! kit's test context.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, and a first screen with no agents to ask about.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the window under the sheets is told after a frame: the shell says it as it draws, in a deferred step, which is let run.
fn covered(cx: &mut TestAppContext, o: &Opened) -> bool {
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.run_until_parked();
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).update_covered())
}

#[gpui_kit::test]
fn the_window_under_the_first_screen_is_told_while_it_is_open_and_when_it_is_gone(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(!covered(cx, &o), "nothing is over the window yet");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_welcome(window, cx))).expect("the window is open");
    assert!(covered(cx, &o), "the first screen is a sheet over the window");
    // Gone, without the way that writes down that it was seen (that is the data folder of whoever runs the tests).
    o.shell.update(cx, |shell, cx| {
        shell.welcome = None;
        shell._welcome_events = None;
        cx.notify();
    });
    assert!(!covered(cx, &o), "and the window is told when it is gone");
}
