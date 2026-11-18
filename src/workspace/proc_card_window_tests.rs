//! The card of a pane's programs in a window of GPUI's test platform: a stand-in pane whose processes are given (nothing is started and no
//! signal is sent: the window reaches programs through a stand-in that notes what it was told), the card opened, and what a person does
//! with it, a press at a time, through the real input path. What the rows are made of is `proc_rows_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, open_chip, press_chip, spots, window};
use super::proc_card::{Reach, set_reach_for_test};
use super::proc_rows::{DONE_FOR, STOP_WAIT};
use super::proc_rows_tests::thread_with_a_server;
use super::proc_thread_window_tests::{BUILD, THREAD, a_thread_that_runs, the_agent_with_a_build, the_build_left};
use super::*;
use crate::project::ProcStat;
use crate::running::StopState;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;

/// The shell of the stand-in pane: the parent of what `thread_with_a_server` has.
pub(super) const SHELL: u32 = 100;
/// The agent's row, and a program's: the pids of `thread_with_a_server`.
pub(super) const AGENT: u32 = 300;
pub(super) const SERVER: u32 = 201;

thread_local! {
    /// What the window told programs to do, as (the pane's shell, the programs, whether it was a Stop anyway).
    static TOLD: RefCell<Vec<(u32, Vec<u32>, bool)>> = const { RefCell::new(Vec::new()) };
    /// The programs that are there still.
    static THERE: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

fn tell(shell: u32, pids: &[u32], force: bool) -> Result<(), String> {
    TOLD.with(|told| told.borrow_mut().push((shell, pids.to_vec(), force)));
    Ok(())
}

fn is_there(pid: u32) -> bool {
    THERE.with(|there| there.borrow().contains(&pid))
}

/// The window reaches the stand-in and no program: every pid of `procs` is there until the test says it went.
pub(super) fn reach_the_stand_in(procs: &[ProcStat]) {
    TOLD.with(|told| told.borrow_mut().clear());
    THERE.with(|there| *there.borrow_mut() = procs.iter().map(|proc| proc.pid).collect());
    set_reach_for_test(Reach { stop: tell, alive: is_there });
}

pub(super) fn told() -> Vec<(u32, Vec<u32>, bool)> {
    TOLD.with(|told| told.borrow().clone())
}

fn goes(pids: &[u32]) {
    THERE.with(|there| there.borrow_mut().retain(|pid| !pids.contains(pid)));
}

/// A window with one tab of one pane that runs `procs`, the card of the pane's programs shut.
pub(super) fn a_pane_with(cx: &mut TestAppContext, procs: Vec<ProcStat>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId) {
    const PANE: PaneId = 61;
    reach_the_stand_in(&procs);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "one", window, cx);
        ws
    });
    super::panes::set_pane_procs_for_test(PANE, SHELL, procs);
    (guard, handle, workspace, PANE)
}

/// The same, with the card of the pane's programs open.
fn a_pane_that_runs(cx: &mut TestAppContext, procs: Vec<ProcStat>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId) {
    let (guard, handle, workspace, pane) = a_pane_with(cx, procs);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(pane, cx)));
    (guard, handle, workspace, pane)
}

/// Time passes for the window: the clock that rows are timed by, and the timers that look at a program that was told to stop.
fn pass(cx: &mut TestAppContext, by: Duration) {
    let step = Duration::from_millis(100);
    let mut passed = Duration::ZERO;
    while passed < by {
        widgets::advance_clock(step);
        cx.executor().advance_clock(step);
        cx.run_until_parked();
        passed += step;
    }
}

fn names_of(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    drawn(cx, handle, prefix)
}

fn rows_of_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(u32, super::proc_rows::RowState)> {
    cx.update(|cx| workspace.read(cx).settled_rows(pane, false, cx).into_iter().map(|row| (row.pid, row.state)).collect())
}

#[gpui_kit::test]
fn stop_is_a_word_on_every_row(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    let boxes = spots(cx, handle, "pane-proc-");
    for pid in [AGENT, SERVER] {
        let [_, _, width, height] = *boxes.get(&format!("pane-proc-stop-{pane}-{pid}")).unwrap_or_else(|| panic!("no Stop on the row of {pid}: {boxes:?}"));
        assert!(height >= controls::HIT, "the Stop of {pid} is {height} points high, the least that a hand finds is {}", controls::HIT);
        assert!(width > controls::HIT, "the Stop of {pid} is {width} wide: a word is wider than the 24-point square that was there before");
    }
    // A row for the agent and one for the program, and no row for Cursio's helpers.
    let rows: Vec<&String> = boxes.keys().filter(|name| name.starts_with(&format!("pane-proc-row-{pane}-"))).collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
}

#[gpui_kit::test]
fn a_plain_row_stops_on_one_press_and_says_stopping(cx: &mut TestAppContext) {
    // A row that was told to stop says that it did not after `STOP_WAIT` of the motion clock, which is the wall's unless it is pinned: a
    // machine that did not run the test for three seconds between the press and the look had `DidNotStop` where `Stopping` was asked for.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{SERVER}"));
    assert_eq!(told(), [(SHELL, vec![SERVER], false)], "one press tells the program once, and asks nothing first");
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-state-{pane}-{SERVER}")), "the row says Stopping: {shown:?}");
    assert!(!shown.contains(&format!("pane-proc-stop-{pane}-{SERVER}")), "and has no Stop to press again: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-stop-{pane}-{AGENT}")), "the other row is as it was");
    assert_eq!(rows_of_pane(cx, &workspace, pane)[1], (SERVER, super::proc_rows::RowState::Stopping));
}

#[gpui_kit::test]
fn a_row_goes_away_when_the_program_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{SERVER}"));
    pass(cx, Duration::from_millis(500));
    assert!(names_of(cx, handle, "pane-proc-row-").contains(&format!("pane-proc-row-{pane}-{SERVER}")), "it is there while it is");
    goes(&[SERVER]);
    pass(cx, Duration::from_millis(300));
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(!shown.iter().any(|name| name.contains(&format!("-{pane}-{SERVER}"))), "the row is gone as soon as the program is: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{AGENT}")), "the agent's row stays");
    assert_eq!(rows_of_pane(cx, &workspace, pane).len(), 1);
}

#[gpui_kit::test]
fn a_program_that_does_not_stop_says_so_and_offers_stop_anyway(cx: &mut TestAppContext) {
    // The margin before the offer is half a second of the motion clock, which is the wall's plus what `pass` adds: a machine that did not
    // run the test for that long between the press and the look (as a loaded one does) had the Stop anyway offered too early. The clock
    // moves only by `pass`.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{SERVER}"));
    pass(cx, STOP_WAIT - Duration::from_millis(500));
    assert!(!names_of(cx, handle, "pane-proc-").contains(&format!("pane-proc-force-{pane}-{SERVER}")), "not yet: it is still given time");
    pass(cx, Duration::from_secs(1));
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-force-{pane}-{SERVER}")), "after three seconds it offers Stop anyway: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-state-{pane}-{SERVER}")), "and says that it did not stop");
    assert_eq!(rows_of_pane(cx, &workspace, pane)[1], (SERVER, super::proc_rows::RowState::DidNotStop));
    // Stop anyway tells it again, as a kill, and the row goes back to Asked to stop until the program is gone.
    click(cx, handle, "pane-proc-", &format!("pane-proc-force-{pane}-{SERVER}"));
    assert_eq!(told(), [(SHELL, vec![SERVER], false), (SHELL, vec![SERVER], true)]);
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-force-{pane}-{SERVER}")), "{shown:?}");
    goes(&[SERVER]);
    pass(cx, Duration::from_millis(300));
    assert_eq!(rows_of_pane(cx, &workspace, pane).len(), 1);
}

#[gpui_kit::test]
fn the_agents_row_asks_before_it_stops(cx: &mut TestAppContext) {
    // The agent's row says Stopping after the answer, and `DidNotStop` after `STOP_WAIT` of the motion clock, which is the wall's unless
    // it is pinned: a machine that did not run the test for three seconds between the answer and the look had the second where the first
    // was asked for.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{AGENT}"));
    assert!(told().is_empty(), "the first press only asks: {:?}", told());
    let shown = names_of(cx, handle, "pane-proc-");
    for name in [format!("pane-proc-ask-{pane}-{AGENT}"), format!("pane-proc-confirm-{pane}-{AGENT}"), format!("pane-proc-cancel-{pane}-{AGENT}")] {
        assert!(shown.contains(&name), "{name} is not there: {shown:?}");
    }
    assert!(shown.contains(&format!("pane-proc-stop-{pane}-{SERVER}")), "the other rows are not asked about");
    // The question has two answers of 24 points at least, and a word each.
    let boxes = spots(cx, handle, "pane-proc-");
    for name in [format!("pane-proc-confirm-{pane}-{AGENT}"), format!("pane-proc-cancel-{pane}-{AGENT}")] {
        let [_, _, width, height] = boxes[&name];
        assert!(height >= controls::HIT && width > controls::HIT, "{name}: {width} x {height}");
    }
    // Cancel changes nothing.
    click(cx, handle, "pane-proc-", &format!("pane-proc-cancel-{pane}-{AGENT}"));
    assert!(told().is_empty(), "{:?}", told());
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-stop-{pane}-{AGENT}")), "the row is as it was: {shown:?}");
    assert!(!shown.contains(&format!("pane-proc-ask-{pane}-{AGENT}")));
    assert_eq!(rows_of_pane(cx, &workspace, pane), [(AGENT, super::proc_rows::RowState::Running), (SERVER, super::proc_rows::RowState::Running)]);
    // Asked again, and this time the answer is Stop: it ends the agent and what belongs to it, the agent first.
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{AGENT}"));
    click(cx, handle, "pane-proc-", &format!("pane-proc-confirm-{pane}-{AGENT}"));
    assert_eq!(told(), [(SHELL, vec![AGENT, 200, 400], false)]);
    assert_eq!(rows_of_pane(cx, &workspace, pane)[0], (AGENT, super::proc_rows::RowState::Stopping));
}

#[gpui_kit::test]
fn a_program_that_ends_by_itself_says_done_and_goes_after_a_few_seconds(cx: &mut TestAppContext) {
    // A Done row goes after `DONE_FOR` of the motion clock, which is the wall's unless it is pinned: a machine that did not run the test
    // for that long between two frames had the row gone before the look at it. The clock moves only by `pass`.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, workspace, pane) = a_pane_that_runs(cx, thread_with_a_server());
    // The server ends: the sample that the window keeps no longer has it.
    let rest: Vec<ProcStat> = thread_with_a_server().into_iter().filter(|proc| proc.pid != SERVER).collect();
    super::panes::set_pane_procs_for_test(pane, SHELL, rest);
    cx.update(|cx| workspace.update(cx, |_, cx| cx.notify()));
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-state-{pane}-{SERVER}")), "its row says Done: {shown:?}");
    assert!(!shown.contains(&format!("pane-proc-stop-{pane}-{SERVER}")), "and has nothing to stop: {shown:?}");
    pass(cx, DONE_FOR + Duration::from_secs(1));
    let shown = names_of(cx, handle, "pane-proc-");
    assert!(!shown.iter().any(|name| name.contains(&format!("-{pane}-{SERVER}"))), "a few seconds later it is gone: {shown:?}");
}

/// Where a part of a row stands, from the top left corner of its row (two cards are not as wide, so their rows are laid side by side by their own
/// corners): how far in and down it begins, and how big it is.
fn from_the_row(boxes: &BTreeMap<String, [f32; 4]>, row: &str, part: &str) -> Option<[f32; 4]> {
    let (row, part) = (boxes.get(row)?, boxes.get(part)?);
    Some([part[0] - row[0], part[1] - row[1], part[2], part[3]])
}

/// The same for what a row has at its end: how far its right edge is from the right edge of the row.
fn from_the_end(boxes: &BTreeMap<String, [f32; 4]>, row: &str, part: &str) -> Option<[f32; 4]> {
    let (row, part) = (boxes.get(row)?, boxes.get(part)?);
    Some([(row[0] + row[2]) - (part[0] + part[2]), part[1] - row[1], part[2], part[3]])
}

/// What the agent of the Thread tells of the build it left running, with what its watch says of a Stop.
fn the_agent_tells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, stop: StopState) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        let mut left = the_build_left();
        left.stop = stop;
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![left] }], cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_foot_card_and_the_head_card_list_the_same_rows(cx: &mut TestAppContext) {
    // build157, Pack 1 item 5 (the study `research34`): a Thread's foot (`Running 1`, from what the agent told) and the head of a Terminal pane (from the
    // window's own sample of its processes) both list a program that runs. They were two functions that drew two rows, the name at another size, the folder
    // at another, the Stop in another box and the words of a Stop in another place. Here ONE build is listed by both cards (the head's is the one that a row
    // of the tab's card opens in a Thread), and each part of its row has to stand where the same part of the other's does.
    // Since b1422 the tray says what runs in the open and the chip is not drawn; this test is about the one drawing of the two cards, so the chip is put back.
    // MENDED to the new fact (b2647): the head's card of a Thread is made of the engine's list (the one the chip's card has), and not of the window's sample, so both cards
    // list the build that the engine told of; and a Stop on the head's row is told to the engine, as the foot's is: the window signals nothing for a Thread (`told()` is empty).
    let _chip = crate::chat_ui::ChipBack::put();
    let _clock = widgets::step_clock_in_test();
    let procs = the_agent_with_a_build();
    reach_the_stand_in(&procs);
    let (_guard, handle, workspace) = a_thread_that_runs(cx, procs);
    the_agent_tells(cx, &workspace, StopState::Running);
    let (foot_row, head_row) = (format!("chat-running-row-{BUILD}"), format!("pane-proc-row-{THREAD}-{BUILD}"));
    let foot_part = |part: &str| format!("chat-running-{part}-{BUILD}");
    let head_part = |part: &str| format!("pane-proc-{part}-{THREAD}-{BUILD}");
    let alike = |a: [f32; 4], b: [f32; 4], what: &str, widths: bool| {
        let same = a[..2].iter().zip(&b[..2]).all(|(x, y)| (x - y).abs() <= 0.5) && (a[3] - b[3]).abs() <= 0.5 && (!widths || (a[2] - b[2]).abs() <= 0.5);
        assert!(same, "{what} stands in one place in both cards (from the row, as [x, y, width, height]): the foot's {a:?}, the head's {b:?}");
    };

    // The card at the foot, as a press on its chip opens it; it is shut again before the other is open.
    open_chip(cx, handle, "chat-foot-chip-running", "chat-running-");
    let foot = spots(cx, handle, "chat-running-");
    press_chip(cx, handle, "chat-foot-chip-running");
    // The card at the head.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let head = spots(cx, handle, "pane-proc-");

    for part in ["name", "facts"] {
        let (a, b) = (from_the_row(&foot, &foot_row, &foot_part(part)), from_the_row(&head, &head_row, &head_part(part)));
        let (Some(a), Some(b)) = (a, b) else { panic!("the {part} of a row is named in both cards: the foot's {a:?}, the head's {b:?}") };
        alike(a, b, &format!("the {part}"), false);
    }
    let (stop_in_foot, stop_in_head) = (from_the_end(&foot, &foot_row, &foot_part("stop")), from_the_end(&head, &head_row, &head_part("stop")));
    let (Some(a), Some(b)) = (stop_in_foot, stop_in_head) else { panic!("both rows have a Stop: the foot's {stop_in_foot:?}, the head's {stop_in_head:?}") };
    alike(a, b, "the Stop", true);

    // What a Stop has come to: the head's is pressed and the Thread's engine is told which program (as the foot's press tells it), and then both cards are told what the
    // engine says of it: they say it in one place.
    ChatView::forget_told();
    click(cx, handle, "pane-proc-", &head_part("stop"));
    assert!(matches!(ChatView::said_so().as_slice(), [crate::chat::Input::StopRun { pid }] if *pid == BUILD as i32), "the press told the engine which program, once");
    assert!(told().is_empty(), "and the window signalled nothing itself");
    the_agent_tells(cx, &workspace, StopState::Asked);
    let head = spots(cx, handle, "pane-proc-");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(THREAD, cx)));
    open_chip(cx, handle, "chat-foot-chip-running", "chat-running-");
    let foot = spots(cx, handle, "chat-running-");
    let (a, b) = (from_the_row(&foot, &foot_row, &foot_part("state")), from_the_row(&head, &head_row, &head_part("state")));
    let (Some(a), Some(b)) = (a, b) else { panic!("what a Stop has come to is named in both cards: the foot's {a:?}, the head's {b:?}") };
    alike(a, b, "the words of how a Stop stands", false);
    let (name, facts) = (from_the_row(&foot, &foot_row, &foot_part("name")).unwrap(), from_the_row(&foot, &foot_row, &foot_part("facts")).unwrap());
    assert!(a[1] >= facts[1] + facts[3] - 0.5 && a[0] >= name[0] - 0.5, "and they are under the name and its facts, in line with the name: {a:?} {name:?} {facts:?}");
}
