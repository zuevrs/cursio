//! The ends of a Manager's helpers that come together are ONE notice in the Manager's name (`helper_notice.rs`; the rule itself is `notify::helpers`, with its own table). A Manager with
//! one, three and ten helpers, whose ends come five seconds apart and in one second, in a window that is away and in one that is in front, and the helper that asks or fails among them.
//! What the system is told is read from the workspace's events in the order they come (`Notify` is the line of one pane, `NotifyHelpers` the Manager's notice, `Tone` a sound), each helper
//! told how it stands as the server tells a window (`TerminalEvent::Status`, then `status_changed`: the road of every banner of an agent). The time is the window's clock, which a test
//! moves (`widgets::advance_clock`). The windows are GPUI's test platform with plain panes that say how they stand.

use super::names_tests::{Opened, attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::config::{Config, DockCounts};
use crate::notify::Kind;
use crate::terminal::TerminalEvent;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const MANAGER: PaneId = 1;

/// What the window told the system, as the shell hears it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    /// The line of one pane, as it always was: the pane, and how it stands.
    Line(PaneId, Kind),
    /// The Manager's notice of its helpers: the pane that it is told in the name of, its words (what comes before the folder) and the helpers that it speaks for.
    Together(PaneId, String, Vec<PaneId>),
    /// A sound, for a pane.
    Tone(PaneId),
}

type Log = Rc<RefCell<Vec<Said>>>;

/// What a window of these tests holds for as long as it lives: the window's clock, which only a test moves, and whether the window is said to be away (a failing test puts it back too).
struct Held {
    _clock: crate::widgets::TestStepClockGuard,
}

impl Held {
    fn new(active: bool) -> Held {
        let clock = crate::widgets::step_clock_in_test();
        crate::notify::pretend_active(Some(active));
        Held { _clock: clock }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// A window of a tab for each of `panes`, which a person has seen, each at work; each is told to have been begun by the pane that is given for it. The sound of Done is on, so that a
/// test hears how many sounds an end makes. What the window says to the system is kept.
fn family_of(cx: &mut TestAppContext, panes: &[(PaneId, Option<PaneId>)], active: bool) -> (Opened, Log, Held) {
    let held = Held::new(active);
    let panes = panes.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.notifications.done_sound = true;
        for &(id, _) in &panes {
            let info = pane_info(id, "claude", Some(status_of(AgentState::Working, "Working", "the task", 1)));
            attach_seen_tab(&mut ws, &info, Some(&format!("pane {id}")), window, cx);
        }
        for &(id, parent) in &panes {
            if let Some(parent) = parent {
                ws.session.set_parent_pane(id, parent);
            }
        }
        ws.active = 0;
        ws
    });
    let log: Log = Rc::default();
    let heard = log.clone();
    cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            let said = match event {
                WorkspaceEvent::Notify(note) => Said::Line(note.pane, note.kind),
                WorkspaceEvent::NotifyHelpers { note, helpers } => {
                    // Mended to the new fact: who speaks (the Manager's agent) comes before the words of the count in the body, so the words are the last of its parts.
                    let words = note.body.rsplit(" \u{b7} ").next().unwrap_or_default().to_string();
                    Said::Together(note.pane, words, helpers.clone())
                }
                WorkspaceEvent::Tone(note) => Said::Tone(note.pane),
                _ => return,
            };
            heard.borrow_mut().push(said);
        })
        .detach();
    });
    (opened, log, held)
}

/// A Manager (pane 1) and `helpers` helpers that it began (panes 2 and on).
fn family(cx: &mut TestAppContext, helpers: u32, active: bool) -> (Opened, Log, Held) {
    let mut panes = vec![(MANAGER, None)];
    panes.extend((0..helpers).map(|n| (MANAGER + 1 + n, Some(MANAGER))));
    family_of(cx, &panes, active)
}

/// The server says how the agent of `pane` is now, as it does when the agent's hook reports.
fn says(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId, state: AgentState) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        let was = terminal.status.as_ref().map(|status| status.state);
        terminal.status = Some(status_of(state, "said", "the task", 2));
        cx.emit(TerminalEvent::Status { was });
        cx.notify();
    });
    cx.run_until_parked();
}

fn ends(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) {
    says(cx, opened, pane, AgentState::Done);
}

/// Time goes by on the window's clock.
fn pass(cx: &mut TestAppContext, by: Duration) {
    crate::widgets::advance_clock(by);
    cx.run_until_parked();
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The line of one pane's end, with the sound that it makes.
fn alone(pane: PaneId) -> [Said; 2] {
    [Said::Line(pane, Kind::Finished), Said::Tone(pane)]
}

/// The Manager's notice of `count` of its helpers, in the words that the window has for it (the sentence is read from the window, not copied).
fn together(count: usize, helpers: std::ops::Range<PaneId>) -> Said {
    Said::Together(MANAGER, crate::workspace::helper_notice::finished_words(count), helpers.collect())
}

#[gpui_kit::test]
fn a_helper_that_ends_alone_is_told_as_it_always_was(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 1, false);
    ends(cx, &opened, 2);
    assert_eq!(*log.borrow(), alone(2));
}

#[gpui_kit::test]
fn three_helpers_that_end_five_seconds_apart_are_one_notice_that_grows_and_one_sound(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 3, false);
    ends(cx, &opened, 2);
    pass(cx, secs(5));
    ends(cx, &opened, 3);
    pass(cx, secs(5));
    ends(cx, &opened, 4);
    let mut expected = alone(2).to_vec();
    expected.push(together(2, 2..4));
    expected.push(together(3, 2..5));
    assert_eq!(*log.borrow(), expected, "the first end is a line as ever, with its sound; the next two are the Manager's notice told again with the count, and make no sound");
}

#[gpui_kit::test]
fn ten_helpers_that_end_in_one_second_are_one_notice(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 10, false);
    for pane in 2..12 {
        ends(cx, &opened, pane);
        pass(cx, Duration::from_millis(100));
    }
    let log = log.borrow();
    assert_eq!(log[..2], alone(2), "the first helper's end is told as it always was");
    let rest = &log[2..];
    assert_eq!(rest.len(), 9, "every end after it is the Manager's notice told again: {rest:?}");
    assert_eq!(rest[0], together(2, 2..4));
    assert_eq!(rest[8], together(10, 2..12), "the last says all ten, and the Manager's name is the one it is told in");
    assert_eq!(log.iter().filter(|said| matches!(said, Said::Tone(_))).count(), 1, "one sound for the burst");
    assert_eq!(log.iter().filter(|said| matches!(said, Said::Line(..))).count(), 1, "one line of a pane for the burst");
}

#[gpui_kit::test]
fn ends_that_come_far_apart_are_each_told_as_they_always_were(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 2, false);
    ends(cx, &opened, 2);
    pass(cx, secs(100));
    ends(cx, &opened, 3);
    let mut expected = alone(2).to_vec();
    expected.extend(alone(3));
    assert_eq!(*log.borrow(), expected);
}

#[gpui_kit::test]
fn a_helper_that_fails_or_asks_keeps_its_own_notice_and_does_not_break_the_ends_round_it(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 4, false);
    ends(cx, &opened, 2);
    pass(cx, secs(1));
    ends(cx, &opened, 3);
    pass(cx, secs(1));
    says(cx, &opened, 4, AgentState::Error);
    let mut expected = alone(2).to_vec();
    expected.push(together(2, 2..4));
    expected.push(Said::Line(4, Kind::Failed));
    assert_eq!(*log.borrow(), expected, "the failure is a line of its own, and is in no count of what finished");
    log.borrow_mut().clear();
    says(cx, &opened, 5, AgentState::Waiting);
    assert_eq!(*log.borrow(), [Said::Line(5, Kind::Waiting)], "an ask is told by its own line, whoever ended before it");
}

#[gpui_kit::test]
fn a_thread_with_no_manager_here_keeps_the_notice_of_each_end(cx: &mut TestAppContext) {
    // Two helpers of a Manager that this window does not hold, and two Threads that nobody began: each end is a line of its own.
    let (opened, log, _held) = family_of(cx, &[(2, Some(9)), (3, Some(9)), (4, None), (5, None)], false);
    for pane in [2, 3, 4, 5] {
        ends(cx, &opened, pane);
    }
    let expected: Vec<Said> = (2..6).flat_map(alone).collect();
    assert_eq!(*log.borrow(), expected);
}

#[gpui_kit::test]
fn the_manager_that_ends_after_its_helpers_has_a_line_of_its_own(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 2, false);
    ends(cx, &opened, 2);
    ends(cx, &opened, 3);
    ends(cx, &opened, MANAGER);
    let mut expected = alone(2).to_vec();
    expected.push(together(2, 2..4));
    expected.extend(alone(MANAGER));
    assert_eq!(*log.borrow(), expected);
}

#[gpui_kit::test]
fn a_person_who_comes_back_has_the_next_notice_begin_afresh(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 3, false);
    ends(cx, &opened, 2);
    ends(cx, &opened, 3);
    assert_eq!(log.borrow().last(), Some(&together(2, 2..4)));
    // The person is back, at the window's frame: what was told was seen. They leave again, and the next end is a line as an end is.
    crate::notify::pretend_active(Some(true));
    let (handle, workspace) = (opened.1, opened.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, _| ws.finish_seen(window))).expect("the window is open");
    crate::notify::pretend_active(Some(false));
    log.borrow_mut().clear();
    ends(cx, &opened, 4);
    assert_eq!(*log.borrow(), alone(4), "the burst that the person saw is over");
}

#[gpui_kit::test]
fn a_window_in_front_tells_nothing_of_the_ends_and_keeps_nothing_of_them(cx: &mut TestAppContext) {
    let (opened, log, _held) = family(cx, 3, true);
    for pane in 2..5 {
        ends(cx, &opened, pane);
    }
    assert!(log.borrow().is_empty(), "the person is looking: the tabs show their dots and the system is told nothing: {:?}", log.borrow());
}

#[gpui_kit::test]
fn the_other_places_still_say_each_end_one_by_one(cx: &mut TestAppContext) {
    // One notice for the system does not make the window say less: each helper that ended and was not looked at wears its dot, the number on the Dock (with the Done cell on) counts each of
    // their tabs once, and the list of notices holds nothing of an end, as it never did.
    let (opened, log, _held) = family(cx, 3, false);
    for pane in 2..5 {
        ends(cx, &opened, pane);
        pass(cx, secs(5));
    }
    assert_eq!(log.borrow().iter().filter(|said| matches!(said, Said::Together(..))).count(), 2, "the system heard of them as one notice that grew");
    let workspace = &opened.2;
    let config = Config { dock_badge_counts: Some(DockCounts::WaitingAndDone), ..Config::default() };
    let (dots, number, listed) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let dots: Vec<PaneId> = (2..5).filter(|id| ws.panes[id].attention).collect();
        let number = crate::config::grid::dock_number(&ws.dock_standing(false, cx), &config.notifications, config.dock());
        (dots, number, ws.notices_unseen())
    });
    assert_eq!(dots, [2, 3, 4], "every helper that ended wears its dot");
    assert_eq!(number, 3, "the Dock counts each of their tabs, once");
    assert_eq!(listed, 0, "and no end is a row of the list of notices");
}
