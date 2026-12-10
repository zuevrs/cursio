//! What the look at the screens costs (`screen_driver.rs`). The window looks at every pane about once a second, and reading a pane's screen as text is the dearest part of that look. Whether the
//! program drew is asked only while the agent that was typed its way back is waited for (`while_waking`); at every other look no screen is read. The panes are stand-ins on GPUI's test
//! platform; what is counted is the reads of a pane's screen (`SCREEN_READS`).

use super::screen::{Screen, Stage};
use crate::terminal::SCREEN_READS;
use crate::testkit::steps::with;
use crate::workspace::asleep_watch_tests::thread_window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane that holds a program's own screen; pane 91 beside it has the keyboard.
const PROGRAM: PaneId = 94;

fn reads() -> usize {
    SCREEN_READS.with(|reads| reads.get())
}

/// A window with one tab of two panes (stand-ins: nothing runs in them), the second with a program of its own in front: no shell, no Thread.
fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = thread_window(cx, &[91, PROGRAM]);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&PROGRAM].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.info_is("claude", Some("/tmp/project"), None, cx));
    });
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn a_look_at_the_screens_reads_none_while_no_agent_is_being_brought_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        let before = reads();
        for _ in 0..5 {
            ws.let_idle_threads_sleep(window, cx);
        }
        assert_eq!(reads(), before, "five looks at a pane with a program in front read no screen: nothing waits for the answer");
    });
}

#[gpui_kit::test]
fn a_look_at_a_pane_whose_agent_is_being_brought_back_reads_its_screen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        let stage = Stage::Waking { typed_at: Duration::ZERO, seen_at: None, told: 0 };
        ws.idle.screens.insert(PROGRAM, Screen { stage, ..Screen::new(Duration::ZERO, 0) });
        let before = reads();
        ws.let_idle_threads_sleep(window, cx);
        assert!(reads() > before, "the wait for the agent's screen to be up ends by what the program drew, so that screen is read");
    });
}

#[test]
fn only_the_stage_that_waits_for_the_agents_screen_is_waking() {
    assert!(Stage::Waking { typed_at: Duration::ZERO, seen_at: None, told: 0 }.is_waking());
    assert!(!Stage::Awake.is_waking());
    assert!(!Stage::Exiting { typed_at: Duration::ZERO }.is_waking());
    assert!(!Stage::Asleep { in_front_since: None }.is_waking());
}
