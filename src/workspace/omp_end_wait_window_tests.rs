//! A pane of omp that goes to its other form is held until the program it leaves is gone (`omp_end_wait`). The window is GPUI's test platform with panes
//! that are stand-ins (a closed session: nothing is spawned in them); the program that "was in the pane" is a `sleep` of the test's own, which is no agent, and
//! the start that follows is written down and not made (`keep_starts`: a test of this Mac starts no shell on a pseudo-terminal).

use super::tests::keep_starts;
#[cfg(unix)]
use super::tests::says_pane_runs;
use super::*;
use crate::agents::Form;
use crate::chat;
#[cfg(unix)]
use crate::sessions::Product;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const ID: &str = "0195a000-0000-7000-8000-00000000a1d0";
/// What the Thread of omp is configured to be in these tests: a stand-in, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"omp\" -- /tmp/standin-omp-acp";

/// A window with one tab and one pane in it, `pane`: omp in `from`, at `session` when it has one.
fn scene(cx: &mut TestAppContext, pane: PaneId, from: Form, session: Option<&str>) -> Scene {
    let session = session.map(str::to_string);
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "omp".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| match from {
            Form::Chat => {
                terminal.started_as(STAND_IN);
                terminal.hears(&[chat::Event::Reset, chat::Event::Hello { who: "omp".into(), cwd: "/tmp/project".into(), ready: true, session }], cx);
            }
            Form::Terminal => {
                terminal.process = Some("omp".to_string());
                if let Some(session) = session {
                    terminal.resumes(session);
                }
            }
        });
        ws
    })
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> PaneId {
    let opening = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.switch_form_with(pane, None, false, window, cx);
                ws.tabs[0].focused
            })
        })
        .expect("the window is open");
    assert_ne!(opening, pane, "the pane is replaced by the one that opens the other form");
    opening
}

fn held(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).is_held_for_stagger())
}

/// A program of the test's own that lasts `seconds`, which the pane is said to run, and the thread that takes its end as the system does when the parent asks after it
/// (an ended program that nobody has asked after is still a number that is there).
#[cfg(unix)]
fn program_in(pane: PaneId, seconds: &str) -> std::thread::JoinHandle<()> {
    let mut child = std::process::Command::new("sleep").arg(seconds).spawn().expect("sleep starts");
    says_pane_runs(pane, child.id());
    std::thread::spawn(move || {
        child.wait().expect("sleep ends");
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_of_omp_that_goes_back_to_its_screen_is_held_until_the_program_it_leaves_is_gone(cx: &mut TestAppContext) {
    let starts = keep_starts();
    let (_guard, handle, workspace) = scene(cx, 51, Form::Chat, Some(ID));
    let ending = program_in(51, "0.6");
    let began = Instant::now();
    let opening = press(cx, handle, &workspace, 51);

    assert!(held(cx, &workspace, opening), "the screen of omp is not started while the Thread's program may still hold the file");
    let command = cx.update(|cx| workspace.read(cx).panes[&opening].terminal.read(cx).initial_command().unwrap_or_default().to_string());
    assert_eq!(command, format!("{}\r", Product::Omp.terminal(Some(ID)).expect("omp goes back to a session")), "it is the session that is gone back to");
    assert!(starts.released().is_empty(), "nothing is started before the old program is gone");

    cx.run_until_parked();
    ending.join().expect("the program of the test ended");
    assert_eq!(starts.released(), vec![opening], "released once, when the old program was gone");
    assert!(began.elapsed() >= Duration::from_millis(500), "and not before it was gone: {:?}", began.elapsed());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_of_omp_that_goes_back_to_its_thread_is_held_the_same_way(cx: &mut TestAppContext) {
    let starts = keep_starts();
    let (_guard, handle, workspace) = scene(cx, 52, Form::Terminal, Some(ID));
    let ending = program_in(52, "0.6");
    let began = Instant::now();
    let opening = press(cx, handle, &workspace, 52);

    assert!(held(cx, &workspace, opening), "the Thread is not started while omp's screen may still hold the file");
    let command = cx.update(|cx| workspace.read(cx).panes[&opening].terminal.read(cx).initial_command().unwrap_or_default().to_string());
    assert!(command.contains(&format!("--resume {ID}")), "it is the session that is gone back to: {command}");
    cx.run_until_parked();
    ending.join().expect("the program of the test ended");
    assert_eq!(starts.released(), vec![opening]);
    assert!(began.elapsed() >= Duration::from_millis(500), "{:?}", began.elapsed());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_that_begins_a_conversation_anew_is_not_held(cx: &mut TestAppContext) {
    let starts = keep_starts();
    // A Thread with no session has no file that the other form could find held, whatever program the pane runs.
    let (_guard, handle, workspace) = scene(cx, 53, Form::Chat, None);
    let _ending = program_in(53, "0.2");
    let opening = press(cx, handle, &workspace, 53);
    assert!(!held(cx, &workspace, opening), "no session, nothing to wait for");
    cx.run_until_parked();
    assert!(starts.released().is_empty(), "nothing was held, so nothing was released: {:?}", starts.released());
}

/// One window at a time may be open in a test (`probe::lock_window`), so the second case is a test of its own.
#[gpui_kit::test]
fn a_switch_of_a_pane_whose_program_the_server_never_told_of_is_not_held(cx: &mut TestAppContext) {
    let starts = keep_starts();
    let (_guard, handle, workspace) = scene(cx, 54, Form::Chat, Some(ID));
    let opening = press(cx, handle, &workspace, 54);
    assert!(!held(cx, &workspace, opening), "the pane's program is not known: the switch is what it was");
    cx.run_until_parked();
    assert!(starts.released().is_empty(), "nothing was held, so nothing was released: {:?}", starts.released());
}
