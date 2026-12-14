//! Does a helper's banner interrupt a person while its Manager works (build145, t8)? A Manager at work and two helpers that it began, in a window that is away
//! (behind another program), each told how it stands as the server tells a window (`TerminalEvent::Status`, then `status_changed`: the road of every banner of an
//! agent). What the system was told is read from `WorkspaceEvent::Notify`; what the Board's cards say is read from the layout that draws them (`board_layout`:
//! `Laid::needs` is the number on the bar's button, and a card calls for the person where `Laid::calls` says it does). `TABLE` is the two side by side, a row for
//! each thing that can happen to a family.
//!
//! What the first run of the proof showed, before the mend (on `bd7c98d0d`): a helper that asks or fails has a banner of its own and a card that calls of its own, so
//! the numbers were the same; a pane that only ENDED was told to the system whatever its family did, while the Board counts a family that has a pane that asks or
//! failed as one call and lets the ends travel with it (`lay_out`). So `one helper asks, the other ends`, `one helper fails, the other ends` and `the Manager ends
//! while a helper asks` raised 2 banners against 1 card. The end of a pane of such a family is now marked and not told (`family_speaks` in `status_changed`); the one
//! row that stays 2 against 1 is `one helper ends, then the other asks`: the first banner was right when it came, and a banner that was said is not taken back.

use super::names_tests::{Opened, attach_seen_tab, pane_info, quiet_workspace, status_of};
use super::*;
use crate::notify::Kind;
use crate::terminal::TerminalEvent;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

const MANAGER: PaneId = 1;
const FIRST: PaneId = 2;
const SECOND: PaneId = 3;

/// The Manager and the two helpers that it began: each pane and the pane that began it.
const FAMILY: [(PaneId, Option<PaneId>); 3] = [(MANAGER, None), (FIRST, Some(MANAGER)), (SECOND, Some(MANAGER))];

/// The window is said to be away for as long as this lives (a failing test puts it back too).
struct Away;

impl Away {
    fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

type Told = Rc<RefCell<Vec<(PaneId, Kind)>>>;

/// A window of a tab for each of `panes`, which a person has seen, each at work, in a window that is away; each is told to have been begun by the pane that
/// is given for it. What the window says to the system is kept.
fn family(cx: &mut TestAppContext, panes: &[(PaneId, Option<PaneId>)]) -> (Opened, Told, Away) {
    let away = Away::new();
    let panes = panes.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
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
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) = event {
                log.borrow_mut().push((note.pane, note.kind));
            }
        })
        .detach();
    });
    (opened, told, away)
}

/// The server says how the agent of `pane` is now, as it does when the agent's hook reports: the word is set and the window is told, which is the road of
/// every banner of an agent (`TerminalEvent::Status`, then `status_changed`).
fn says(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId, state: AgentState, said: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        let was = terminal.status.as_ref().map(|status| status.state);
        terminal.status = Some(status_of(state, said, "the task", 2));
        cx.emit(TerminalEvent::Status { was });
        cx.notify();
    });
    cx.run_until_parked();
}

/// How many cards of the Board call for the person now, and which tabs (by the order of the tabs).
fn calling(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> (usize, Vec<usize>) {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        (laid.needs(), (0..laid.calls.len()).filter(|&ix| laid.calls[ix]).collect())
    })
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Waiting => "asks",
        Kind::Failed => "failed",
        Kind::Finished => "ended",
        _ => "other",
    }
}

/// What a thing that happens to the panes `panes` did: the steps (a pane and how it stands then), the banners that the system was told in the order they
/// came, and how many cards call for the person at the end. The window is let go of when this ends, so that another can be opened.
fn run(cx: &mut TestAppContext, panes: &[(PaneId, Option<PaneId>)], steps: &[(PaneId, AgentState)]) -> (Vec<(PaneId, Kind)>, usize, Vec<usize>) {
    let (opened, told, _away) = family(cx, panes);
    for &(pane, state) in steps {
        says(cx, &opened, pane, state, "said");
    }
    let (needs, which) = calling(cx, &opened);
    let banners = told.borrow().clone();
    (banners, needs, which)
}

/// A line of the table: `what happened: banners (pane word) | cards that call (tabs)`.
fn line(what: &str, banners: &[(PaneId, Kind)], needs: usize, which: &[usize]) -> String {
    let told: Vec<String> = banners.iter().map(|(pane, kind)| format!("{pane} {}", word(*kind))).collect();
    format!("{what}: banners {} [{}] | cards that call {needs} {which:?}", banners.len(), told.join(", "))
}

#[gpui_kit::test]
fn what_a_family_says_to_the_system_and_what_its_cards_say_to_the_person(cx: &mut TestAppContext) {
    use AgentState::*;
    let cases: [(&str, Vec<(PaneId, AgentState)>); 8] = [
        ("one helper asks", vec![(FIRST, Waiting)]),
        ("two helpers ask", vec![(FIRST, Waiting), (SECOND, Waiting)]),
        ("two helpers end", vec![(FIRST, Done), (SECOND, Done)]),
        ("one helper asks, the other ends", vec![(FIRST, Waiting), (SECOND, Done)]),
        ("one helper fails, the other ends", vec![(FIRST, Error), (SECOND, Done)]),
        ("one helper ends, then the other asks", vec![(SECOND, Done), (FIRST, Waiting)]),
        ("the Manager ends while a helper asks", vec![(FIRST, Waiting), (MANAGER, Done)]),
        ("nobody does anything", Vec::new()),
    ];
    let mut table = Vec::new();
    for (what, steps) in &cases {
        let (banners, needs, which) = run(cx, &FAMILY, steps);
        table.push(line(what, &banners, needs, &which));
    }
    let table = table.join("\n");
    assert_eq!(table, TABLE, "the table of what is told:\n{table}");
}

/// The table, as it is now. The Manager is pane 1 and tab 0, the helpers are panes 2 and 3 and tabs 1 and 2. Mended to the new fact in build145 (t8): the three rows
/// that were `banners 2 [2 asks, 3 ended]`, `banners 2 [2 failed, 3 ended]` and `banners 2 [2 asks, 1 ended]` say the ask or the failure once, as the card does.
/// Mended again to the new fact of the Manager's notice: `two helpers end` was `banners 2 [2 ended, 3 ended]`. The second end of two that come together is no line of its own now, it is the
/// Manager's one notice of its helpers (`WorkspaceEvent::NotifyHelpers`, read in `family_notice_tests.rs`), which this log of the lines of single panes does not count.
const TABLE: &str = "\
one helper asks: banners 1 [2 asks] | cards that call 1 [1]
two helpers ask: banners 2 [2 asks, 3 asks] | cards that call 2 [1, 2]
two helpers end: banners 1 [2 ended] | cards that call 2 [1, 2]
one helper asks, the other ends: banners 1 [2 asks] | cards that call 1 [1]
one helper fails, the other ends: banners 1 [2 failed] | cards that call 1 [1]
one helper ends, then the other asks: banners 2 [3 ended, 2 asks] | cards that call 1 [1]
the Manager ends while a helper asks: banners 1 [2 asks] | cards that call 1 [1]
nobody does anything: banners 0 [] | cards that call 0 []";

#[gpui_kit::test]
fn the_end_that_is_not_told_is_still_marked_for_a_look_and_is_told_again_once_nothing_of_the_family_asks(cx: &mut TestAppContext) {
    use AgentState::*;
    let (opened, told, _away) = family(cx, &FAMILY);
    says(cx, &opened, FIRST, Waiting, "asks");
    says(cx, &opened, SECOND, Done, "done");
    assert_eq!(*told.borrow(), [(FIRST, Kind::Waiting)]);
    let marked = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| opened.2.read(cx).panes[&pane].attention);
    assert!(marked(cx, SECOND), "the tab, the rail and the Dock still say that it ended unseen");
    // The ask is answered and the helpers go on: an end that comes now is told as an end is.
    says(cx, &opened, FIRST, Working, "working");
    says(cx, &opened, SECOND, Working, "working");
    says(cx, &opened, SECOND, Done, "done");
    assert_eq!(*told.borrow(), [(FIRST, Kind::Waiting), (SECOND, Kind::Finished)]);
}

#[gpui_kit::test]
fn a_family_is_the_panes_under_one_head_all_the_way_up_and_one_that_goes_round_or_has_no_head_here_is_alone(cx: &mut TestAppContext) {
    use AgentState::*;
    // A helper of a helper asks and a helper of the Manager ends: one family, one call, one banner.
    let deeper = [(MANAGER, None), (FIRST, Some(MANAGER)), (SECOND, Some(MANAGER)), (4, Some(FIRST))];
    let (banners, needs, _) = run(cx, &deeper, &[(4, Waiting), (SECOND, Done)]);
    assert_eq!((banners, needs), (vec![(4, Kind::Waiting)], 1));
    // Two panes that each say the other began them have no head: each is alone, and an end is told as ever.
    let round = [(FIRST, Some(SECOND)), (SECOND, Some(FIRST))];
    let (banners, _, _) = run(cx, &round, &[(FIRST, Waiting), (SECOND, Done)]);
    assert_eq!(banners, [(FIRST, Kind::Waiting), (SECOND, Kind::Finished)]);
    // Two helpers of a Manager that this window does not hold are alone as well: the Board has no head to put them under either.
    let away = [(FIRST, Some(9)), (SECOND, Some(9))];
    let (banners, needs, _) = run(cx, &away, &[(FIRST, Waiting), (SECOND, Done)]);
    assert_eq!((banners, needs), (vec![(FIRST, Kind::Waiting), (SECOND, Kind::Finished)], 2));
}
