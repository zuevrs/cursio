//! The system's word that it is short of memory reaches every window of the shell (`memory_notice.rs`, `Shell::memory_told`): a level with room asks nothing of any, and a level of trouble is
//! handed to each machine's window. What a window lets go of at each level is `workspace::memory_notice_tests`. The shell is GPUI's test platform over a session that is closed, and a test says
//! what the system says: the shell hears nothing of the machine that runs it.

use super::*;
use crate::config::{Config, State};
use crate::memory::pressure::Pressure;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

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

/// The system says it is at `level`: how many windows were told.
fn the_system_says(cx: &mut TestAppContext, o: &Opened, level: Pressure) -> usize {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.memory_told(level, window, cx))).expect("the window is open")
}

/// How many windows of the shell are up: each machine that is ready has one.
fn windows_up(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.list.iter().filter(|machine| matches!(machine.slot, Slot::Ready { .. })).count())
}

#[gpui_kit::test]
fn a_system_with_room_asks_nothing_of_any_window(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert_eq!(the_system_says(cx, &o, Pressure::Normal), 0, "there is room: no window is told to let go of anything");
}

#[gpui_kit::test]
fn a_system_that_is_short_of_memory_is_answered_by_every_window_of_the_shell(cx: &mut TestAppContext) {
    let o = opened(cx);
    let up = windows_up(cx, &o);
    assert!(up >= 1, "the shell has its own machine's window");
    assert_eq!(the_system_says(cx, &o, Pressure::Warn), up, "the first word of trouble reaches each of them");
    assert_eq!(the_system_says(cx, &o, Pressure::Critical), up, "and so does the last");
    assert_eq!(the_system_says(cx, &o, Pressure::Normal), 0, "and the system's room again asks nothing");
}
