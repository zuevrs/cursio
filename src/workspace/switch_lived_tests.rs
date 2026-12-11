//! How long a start that did not finish went on, why it ended, and what a start waits for, as the window's looks say them (`advance`, `stopped_by`, `Workspace::look_at_notes`): the record of an
//! unfinished start says how long it was waited for (`Record::lived_ms`) where its last mark said only how far it got, and the cause is the one of the last look that found the pane (a Thread
//! that asked to be signed in and was then closed says so). The pane is told what its start waits for by the last note of the server, which the line of the start says once its count has begun
//! (`cards::awaiting_words`). The time and what is seen of the pane are given by the test.

use super::*;
use crate::switch_timeline::{Awaiting, Record, Stage, Stopped, Way};
use crate::testkit::steps::with;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn going(way: Way, pressed: Instant, local: bool) -> Going {
    Going { clock: Clock::press(way, "claude", 5_000), pressed, local, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() }
}

fn started(way: Way) -> (HashMap<PaneId, Going>, Instant) {
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(7, going(way, pressed, false));
    (all, pressed)
}

fn after(pressed: Instant, ms: u64) -> Instant {
    pressed + Duration::from_millis(ms)
}

fn ended(record: &Record) -> (bool, Option<u64>, Option<Stopped>) {
    (record.done, record.lived_ms, record.stopped)
}

#[test]
fn a_start_that_runs_out_of_the_clock_says_that_it_went_on_for_the_ninety_seconds() {
    let (mut all, pressed) = started(Way::NewThread);
    let field = Seen { field: true, ..Seen::default() };
    assert!(advance(&mut all, 7, Some(field), after(pressed, 54)).is_none());
    let record = advance(&mut all, 7, Some(field), after(pressed, 90_000)).expect("the clock stops");
    assert_eq!(ended(&record), (false, Some(90_000), Some(Stopped::GaveUp)));
    assert_eq!(record.ms_of(Stage::FieldReady), Some(54), "its last mark is how far it got, and that is 54 ms");
}

#[test]
fn a_pane_that_is_gone_says_that_it_was_closed_and_how_long_it_stood() {
    let (mut all, pressed) = started(Way::ToThread);
    advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 100));
    let record = advance(&mut all, 7, None, after(pressed, 540)).expect("the pane is gone");
    assert_eq!(ended(&record), (false, Some(540), Some(Stopped::PaneClosed)));
}

#[test]
fn a_thread_whose_program_ended_before_it_was_up_ends_its_clock_where_it_failed_and_says_so() {
    let (mut all, pressed) = started(Way::NewThread);
    advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 107));
    let record = advance(&mut all, 7, Some(Seen { rows: true, over: true, ..Seen::default() }), after(pressed, 288)).expect("a Thread that did not open is not waited for ninety seconds");
    assert_eq!(ended(&record), (false, Some(288), Some(Stopped::AgentEnded)));
    // The pane may go away after, and the start is already off the clock.
    assert!(advance(&mut all, 7, None, after(pressed, 5_000)).is_none());
}

#[test]
fn a_pane_that_was_over_at_the_last_look_and_is_then_gone_says_that_the_program_ended_and_not_that_it_was_closed() {
    let (mut all, pressed) = started(Way::ToThread);
    all.get_mut(&7).unwrap().last = Seen { over: true, ..Seen::default() };
    let record = advance(&mut all, 7, None, after(pressed, 300)).expect("the pane is gone");
    assert_eq!(ended(&record), (false, Some(300), Some(Stopped::AgentEnded)));
}

#[test]
fn the_agents_own_screen_whose_program_is_over_ends_its_clock_there_and_says_how_long_it_was_waited_for() {
    // A program that is over is no screen that came up (`terminal_screen_is_up`): the start of the Terminal that finds it so failed, and is not waited for ninety seconds.
    let (mut all, pressed) = started(Way::ToTerminal);
    let record = advance(&mut all, 7, Some(Seen { over: true, ..Seen::default() }), after(pressed, 120)).expect("the program is over");
    assert_eq!(ended(&record), (false, Some(120), Some(Stopped::AgentEnded)));
    // One that came up says nothing of how it ended.
    let (mut all, pressed) = started(Way::ToTerminal);
    let record = advance(&mut all, 7, Some(Seen { screen_up: true, ..Seen::default() }), after(pressed, 700)).expect("the screen is up");
    assert_eq!(ended(&record), (true, None, None));
}

#[test]
fn a_thread_that_asked_to_be_signed_in_and_was_left_says_so() {
    let (mut all, pressed) = started(Way::NewThread);
    advance(&mut all, 7, Some(Seen { rows: true, login: true, ..Seen::default() }), after(pressed, 2_000));
    let record = advance(&mut all, 7, None, after(pressed, 30_000)).expect("the pane was closed at the card");
    assert_eq!(ended(&record), (false, Some(30_000), Some(Stopped::SignIn)));
}

#[test]
fn a_start_that_finished_says_nothing_of_how_it_ended() {
    let (mut all, pressed) = started(Way::NewThread);
    advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 300));
    let record = advance(&mut all, 7, Some(Seen { rows: true, ready: true, ..Seen::default() }), after(pressed, 800)).expect("ready");
    assert_eq!(ended(&record), (true, None, None));
}

#[test]
fn the_notes_are_read_for_what_is_waited_for_when_they_have_grown_and_not_while_they_stand_still() {
    let mut look = WaitLook::default();
    assert!(look.is_to_read(0), "nothing is noted before the first look, and the shell is what is waited for: the first look reads once");
    assert!(!look.is_to_read(0), "and a file that is still not there is not read again");
    assert!(look.is_to_read(60));
    assert!(!look.is_to_read(60), "nothing was added since");
    assert!(look.is_to_read(120), "a stage came");
}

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

#[gpui_kit::test]
fn the_window_tells_the_pane_what_its_start_waits_for_by_the_last_note_of_the_server(cx: &mut TestAppContext) {
    // A pane number of this test's own: the notes are a file of it in the folder that the test process has.
    let pane = 4261;
    let (guard, handle, workspace) = scene(cx, pane);
    let pressed = Instant::now();
    with(cx, handle, &workspace, |ws, _, cx| {
        let unix = switch_timeline::unix_ms();
        GOING.with(|all| all.borrow_mut().insert(pane, Going { clock: Clock::press(Way::NewThread, "claude", unix), pressed, local: true, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() }));
        ws.look_at_notes(pane, cx);
        assert_eq!(ws.panes[&pane].terminal.read(cx).awaiting(), Some(Awaiting::Shell), "nothing is noted: the shell has not started the program");
        switch_timeline::notes(pane, &[(Stage::ShellUp, unix), (Stage::LineTyped, unix + 8), (Stage::AcpStarted, unix + 300), (Stage::AdapterSpawned, unix + 340)]);
        ws.look_at_notes(pane, cx);
        assert_eq!(ws.panes[&pane].terminal.read(cx).awaiting(), Some(Awaiting::Agent), "the adapter is running and its answer to initialize is what is waited for");
        switch_timeline::notes(pane, &[(Stage::Initialized, unix + 2_000), (Stage::LoadSent, unix + 2_010)]);
        ws.look_at_notes(pane, cx);
        assert_eq!(ws.panes[&pane].terminal.read(cx).awaiting(), Some(Awaiting::Session), "it answered, and the session is what is waited for");
        switch_timeline::notes(pane, &[(Stage::Ready, unix + 3_000)]);
        ws.look_at_notes(pane, cx);
        assert_eq!(ws.panes[&pane].terminal.read(cx).awaiting(), None, "the agent is up");
        GOING.with(|all| all.borrow_mut().remove(&pane));
    });
    switch_timeline::take(pane);
    drop(guard);
}

#[gpui_kit::test]
fn a_pane_of_another_computer_is_not_told_what_it_waits_for(cx: &mut TestAppContext) {
    let pane = 4262;
    let (guard, handle, workspace) = scene(cx, pane);
    let pressed = Instant::now();
    with(cx, handle, &workspace, |ws, _, cx| {
        let unix = switch_timeline::unix_ms();
        // The notes of a local pane with this number say the agent is waited for; the pane is another computer's, and these are not its notes.
        switch_timeline::notes(pane, &[(Stage::AcpStarted, unix)]);
        GOING.with(|all| all.borrow_mut().insert(pane, Going { clock: Clock::press(Way::NewThread, "claude", unix), pressed, local: false, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() }));
        ws.look_at_notes(pane, cx);
        assert_eq!(ws.panes[&pane].terminal.read(cx).awaiting(), None);
        GOING.with(|all| all.borrow_mut().clear());
    });
    switch_timeline::take(pane);
    drop(guard);
}
