//! What the window keeps of why a start did not finish (`Stopped`), read from a real pane at the look that ends the start: a Thread whose program ended before it was up, one that asks to
//! be signed in, and a pane of this computer that nothing was heard from. The pane is a stand-in that runs nothing; the Thread's words are told to it as its engine would tell them.

use super::*;
use crate::chat::Event;
use crate::switch_timeline::{Clock, Way};
use crate::testkit::steps::with;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab and one pane in it, `pane`: a stand-in that no server knows and that runs nothing.
fn scene(cx: &mut TestAppContext, pane: PaneId) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The row that the window kept for a new Thread of `agent` in pane `pane`, after `told` was said to the Thread, at the first look after it had been on the clock for more than `GIVE_UP`.
fn kept_after(cx: &mut TestAppContext, pane: PaneId, agent: &str, local: bool, told: Vec<Event>) -> switch_timeline::Record {
    let (guard, handle, workspace) = scene(cx, pane);
    with(cx, handle, &workspace, |ws, _, cx| {
        if !told.is_empty() {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        }
        let began = Instant::now().checked_sub(GIVE_UP + Duration::from_secs(1)).expect("the computer has been up for more than a minute and a half");
        let clock = Clock::press(Way::NewThread, agent, switch_timeline::unix_ms());
        GOING.with(|all| all.borrow_mut().insert(pane, Going { clock, pressed: began, local, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() }));
        assert!(!ws.look_at_start(pane, cx), "the start ended at this look and is off the clock");
    });
    drop(guard);
    switch_timeline::read_in(&switch_timeline::path()).into_iter().rev().find(|record| record.agent == agent).expect("the start was kept")
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Gemini CLI".into(), cwd: "/w".into(), ready, session: None }
}

#[gpui_kit::test]
fn a_thread_whose_program_ended_before_it_was_up_is_kept_as_a_start_that_the_agent_ended(cx: &mut TestAppContext) {
    let told = vec![Event::Reset, hello(false), Event::Note { text: "no session: it would not start".into(), bad: true }, Event::Over];
    let record = kept_after(cx, 4281, "stopped_ended", false, told);
    assert!(!record.done);
    assert_eq!(record.stopped, Some(Stopped::AgentEnded), "the pane's Thread is over and was never ready");
}

#[gpui_kit::test]
fn a_thread_that_asks_to_be_signed_in_is_kept_as_a_start_that_waited_for_the_person(cx: &mut TestAppContext) {
    let record = kept_after(cx, 4282, "stopped_signin", false, vec![Event::Reset, hello(false), Event::Login { on: true }]);
    assert!(!record.done);
    assert_eq!(record.stopped, Some(Stopped::SignIn), "the Thread was asking for a sign-in when the window stopped looking");
}

#[gpui_kit::test]
fn a_pane_of_this_computer_that_no_program_said_anything_for_is_kept_as_a_silent_start(cx: &mut TestAppContext) {
    // Nothing is told to the pane and no note of any program is on this computer's disk for it: a start seen in a real window's file had exactly this.
    let record = kept_after(cx, 4283, "stopped_silent", true, Vec::new());
    assert!(!record.done && record.how.is_empty());
    assert_eq!(record.stopped, Some(Stopped::Silent));
}
