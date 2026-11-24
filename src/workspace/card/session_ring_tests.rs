//! The ring round the dot of a running row (b3717, his A1065a-b): how far the agent has come, read from the plan of its turn or from the number its program writes. The
//! numbers and the way round are logic and are pinned; how thick the line is and what colour is the look and is not.

use super::progress_ring::{arc, fraction, fraction_of};
use super::session_flat_tests::panel_at_work;
use super::*;
use crate::progress::{Progress, State};
use crate::workspace::popover_kit::spots;
use gpui_kit::{Entity, TestAppContext};

fn agent(look: rail::Look, plan: Option<(usize, usize)>, key: rail::Key) -> rail::Agent {
    rail::Agent {
        key,
        name: "Claude Code".to_string(),
        seat: None,
        place: None,
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan,
        gone: None,
    }
}

#[test]
fn a_plan_is_read_before_the_number_of_a_program_and_neither_runs_past_its_end() {
    assert_eq!(fraction_of(Some((3, 4)), Some(10)), Some(0.75), "the plan is what the agent itself means by how far it has come");
    assert_eq!(fraction_of(Some((0, 5)), None), Some(0.0), "a plan with no step done is a ring with nothing gone round it, not no ring");
    assert_eq!(fraction_of(Some((9, 5)), None), Some(1.0), "a plan past its end is its end");
    assert_eq!(fraction_of(Some((0, 0)), Some(40)), Some(0.4), "a plan with no steps says nothing, and the number of the program is read instead");
    assert_eq!(fraction_of(Some((0, 0)), None), None, "a plan with no steps and no number says nothing");
    assert_eq!(fraction_of(None, Some(250)), Some(1.0), "a number past a hundred is the end");
    assert_eq!(fraction_of(None, Some(0)), Some(0.0), "a program that says nought per cent has said a number");
    assert_eq!(fraction_of(None, None), None);
}

#[test]
fn only_an_agent_that_works_or_waits_wears_the_ring_and_the_plan_comes_before_its_number() {
    // The slot of the numbers belongs to the thread of the test, and the key is one that no pane of any other test has.
    let key: rail::Key = (Some("ring-test".to_string()), 7);
    rail::set_progress(&key, Some(60));
    let wears = |look: rail::Look, plan: Option<(usize, usize)>| fraction(&agent(look, plan, key.clone()));

    assert_eq!(wears(rail::Look::Working, None), Some(0.6), "an agent at work in a terminal wears the number its program writes");
    assert_eq!(wears(rail::Look::Working, Some((1, 4))), Some(0.25), "the plan of its turn is read first");
    assert_eq!(wears(rail::Look::Waiting, None), Some(0.6), "an agent that waits for the person keeps how far it had come");
    for look in [rail::Look::Done, rail::Look::Error, rail::Look::Idle] {
        assert_eq!(wears(look, Some((1, 4))), None, "{look:?}: the dot alone says how it stands, and no ring is left over it");
    }
    rail::set_progress(&key, None);
    assert_eq!(wears(rail::Look::Working, None), None, "no plan and no number: the dot is what it always was");
}

#[test]
fn the_ring_goes_from_the_top_clockwise_as_far_as_the_fraction_and_a_whole_turn_ends_where_it_began() {
    let near = |(x, y): (f32, f32), (ex, ey): (f32, f32)| (x - ex).abs() < 1e-4 && (y - ey).abs() < 1e-4;
    let quarter = arc(0.25);
    assert!(near(quarter[0], (0.0, -1.0)), "it begins at the top: {:?}", quarter[0]);
    assert!(near(*quarter.last().unwrap(), (1.0, 0.0)), "a quarter ends on the right, which is the way a clock goes: {:?}", quarter.last());
    assert!(near(*arc(0.5).last().unwrap(), (0.0, 1.0)), "a half ends at the bottom");
    assert!(near(*arc(0.75).last().unwrap(), (-1.0, 0.0)), "three quarters end on the left");
    let whole = arc(1.0);
    assert!(near(whole[0], *whole.last().unwrap()), "a whole turn ends where it began");
    assert!(arc(0.0).iter().all(|point| near(*point, (0.0, -1.0))), "nothing gone is the one place at the top");
    assert!(arc(0.9).len() > arc(0.3).len(), "more of the turn is more pieces");
    assert!(near(*arc(7.0).last().unwrap(), *whole.last().unwrap()), "a fraction past the end is the whole turn");
}

/// The program of pane `pane` says how far it has come (`OSC 9;4`).
fn hear(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: Progress) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hear_progress_in_test(said, cx));
    });
}

/// What the panel says of itself now, as a script reads it.
fn dumped(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).card_describe(View::Sessions, &mut out, cx);
        out
    })
}

#[gpui_kit::test]
fn a_row_at_work_wears_a_ring_as_far_as_its_program_says_and_a_row_with_no_number_has_the_dot_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_at_work(cx, &[("first", "Claude"), ("second", "Claude")], Vec::new());

    // Nobody has said a number: the rows are as they were, and nothing is drawn round a dot.
    let before = dumped(cx, &view);
    assert!(!before.contains("sessions progress:"), "no number, no ring: {before}");
    assert!(spots(cx, handle, "running-ring-").is_empty(), "no ring is painted for a row that has no number");

    // The program of the first pane says 40: its row has a ring, and the second row has none.
    hear(cx, &view, 1, Progress { state: State::Normal, percent: Some(40) });
    let said = dumped(cx, &view);
    assert!(said.contains("sessions progress: pane 1 40%\n"), "the dump says how far the first has come: {said}");
    assert!(!said.contains("sessions progress: pane 2"), "the second says no number: {said}");

    let rows = spots(cx, handle, "session-running-");
    let rings = spots(cx, handle, "running-ring-");
    assert_eq!(rings.len(), 1, "one ring, round the dot of the one row that has a number: {rings:?}");
    let (name, ring) = rings.iter().next().unwrap();
    let ix: usize = name.trim_start_matches("running-ring-").parse().expect("a ring is named by its row");
    let row = rows[&format!("session-running-{ix}")];
    assert!(ring[0] >= row[0] - 1.0 && ring[0] + ring[2] <= row[0] + row[2] + 1.0, "the ring is inside the width of its row: {ring:?} in {row:?}");
    assert!(ring[1] >= row[1] - 1.0 && ring[1] + ring[3] <= row[1] + row[3] + 1.0, "and inside its height: {ring:?} in {row:?}");
    let first = cx.update(|cx| {
        let ws = view.read(cx);
        let root = ws.sessions_root().expect("the panel is of a folder");
        ws.running_shown(&root, cx).iter().position(|line| line.agent.key.1 == 1).expect("the first agent has a row")
    });
    assert_eq!(ix, first, "the ring is on the row of the pane that said the number");

    // A program that takes its number away takes the ring with it.
    hear(cx, &view, 1, Progress { state: State::Remove, percent: None });
    let after = dumped(cx, &view);
    assert!(!after.contains("sessions progress:"), "a number taken back is no ring: {after}");
    assert!(spots(cx, handle, "running-ring-").is_empty(), "and none is painted");
}
