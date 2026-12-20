//! What the window does for the starts that are no pane yet (`dispatch_rows.rs`): the rows of a Manager are the starts in the ledger of this Computer that have no pane, and only its own; a timer
//! reads the file every few seconds while the window is open and never in the window of another Computer; `Stop` takes a start back away from the window's thread and the rows are read again at
//! once; and a Computer that was freed takes the work that waited for it, once, without a command being run. The ledger and the Computers are stand-ins that the test gives the window: no
//! Computer is asked, no agent runs and no program is started.

use super::dispatch_rows::LOOK_EVERY;
use super::*;
use crate::dispatch::drive::request;
use crate::dispatch::facts::Doing;
use crate::dispatch::judge::Why;
use crate::dispatch::ledger::{Assignment, Ledger, Request, State as Assigned, Store};
use crate::testkit::dispatch_sim::{Sim, ask, need, order};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use std::sync::atomic::Ordering;

/// The Manager that the window's first tab is.
const MANAGER: PaneId = 4;

/// A window whose tab 0 is the Manager in pane `MANAGER`, with a ledger of its own that nothing but this test writes, and the simulated Computers that its timer goes through.
fn manager_window(cx: &mut TestAppContext, name: &str, sim: &Arc<Sim>) -> (crate::probe::WindowGuard, Entity<Workspace>, Store) {
    let folder = crate::testkit::scratch::fresh(&format!("dispatch-window-{name}"));
    let store = Store::at(folder.join("assignments.json")).with_clock(sim.clock());
    let (guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[MANAGER], "omp", window, cx);
        ws.active = 0;
        ws
    });
    let (given, world) = (store.clone(), sim.clone());
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            ws.dispatch.store = Some(given);
            ws.dispatch.world = Some(world);
        })
    });
    (guard, workspace, store)
}

/// A simulated world where this Computer and devbox are both full, so that nothing fits and both may have room later.
fn both_full() -> Arc<Sim> {
    let sim = Sim::new();
    sim.add("devbox", 1);
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    Arc::new(sim)
}

/// Lets `beats` beats of the window's timer go by, each followed to its end.
fn wait_for(cx: &mut TestAppContext, beats: u32) {
    for _ in 0..beats {
        cx.executor().advance_clock(LOOK_EVERY + Duration::from_millis(1));
        cx.run_until_parked();
    }
}

fn waiting_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, manager: PaneId) -> Vec<(String, bool)> {
    cx.update(|cx| workspace.read(cx).chat_waiting(manager).into_iter().map(|row| (row.id, row.waits)).collect())
}

/// An assignment of `manager` as the ledger would hold it, in `state`, with the reason that devbox is full.
fn assignment(id: &str, manager: u32, state: Assigned) -> Assignment {
    Assignment {
        id: id.to_string(),
        manager,
        key: None,
        made: 1,
        updated: 1,
        need: need(),
        order: order("scout"),
        state,
        reasons: vec![(Some("devbox".to_string()), Why::HostFull { working: 1, limit: 1 })],
        looked: 1,
        relay: None,
        manager_server: None,
        counted: None,
    }
}

fn write(store: &Store, items: Vec<Assignment>) {
    store
        .change(|ledger: &mut Ledger, _| {
            ledger.items = items;
            Ok(())
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_rows_of_a_manager_are_the_starts_in_the_ledger_that_have_no_pane_yet_and_only_its_own(cx: &mut TestAppContext) {
    let sim = both_full();
    let (_guard, workspace, store) = manager_window(cx, "rows", &sim);
    write(
        &store,
        vec![
            assignment("dsp-000000000001", 4, Assigned::Waiting),
            assignment("dsp-000000000002", 4, Assigned::Started { computer: None, pane: 9, at: 5 }),
            assignment("dsp-000000000003", 8, Assigned::Waiting),
            assignment("dsp-000000000004", 4, Assigned::Unknown { computer: Some("devbox".into()), why: "the connection broke".into(), at: 5 }),
            assignment("dsp-000000000005", 4, Assigned::Cancelled { at: 5 }),
        ],
    );
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dispatch_look(cx)));
    cx.run_until_parked();
    // The Manager's own, in the order they were asked: the one that waits and the one that is held. The one with a pane and the one that was taken back have no row here.
    assert_eq!(waiting_of(cx, &workspace, 4), vec![("dsp-000000000001".to_string(), true), ("dsp-000000000004".to_string(), false)]);
    assert_eq!(waiting_of(cx, &workspace, 8), vec![("dsp-000000000003".to_string(), true)]);
    assert!(waiting_of(cx, &workspace, 5).is_empty(), "a Manager that asked for nothing has none");
    // What a row says is what the command line says of the same assignment: the Computer it waits for and why; and where a held one may be running.
    let said = cx.update(|cx| workspace.read(cx).chat_waiting(4));
    assert_eq!(said[0].says.as_deref(), Some(crate::dispatch::words::why(Some("devbox"), &Why::HostFull { working: 1, limit: 1 }).as_str()));
    assert!(said[1].says.as_deref().is_some_and(|words| words.contains("devbox")), "{:?}", said[1].says);
    // The roster over the field is told of them as it is of the panes.
    let bar = cx.update(|cx| workspace.read(cx).chat_family(4, cx));
    assert_eq!((bar.waiting.len(), bar.waits(), bar.is_empty()), (2, 1, false));
}

#[gpui_kit::test]
fn stop_takes_a_start_back_and_its_row_goes_at_once_and_a_start_that_was_sent_stays(cx: &mut TestAppContext) {
    let sim = both_full();
    let (_guard, workspace, store) = manager_window(cx, "stop", &sim);
    write(&store, vec![assignment("dsp-00000000000a", 4, Assigned::Waiting), assignment("dsp-00000000000b", 4, Assigned::Sent { computer: Some("devbox".into()), folder: None, at: 5 })]);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dispatch_look(cx)));
    cx.run_until_parked();
    assert_eq!(waiting_of(cx, &workspace, 4).len(), 2);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dispatch_cancel("dsp-00000000000a".to_string(), cx)));
    cx.run_until_parked();
    let held = store.read().unwrap();
    assert_eq!(held.get("dsp-00000000000a").map(|item| item.state.clone()), Some(Assigned::Cancelled { at: sim.now.load(Ordering::SeqCst) }));
    assert_eq!(waiting_of(cx, &workspace, 4), vec![("dsp-00000000000b".to_string(), false)], "the row of the one that was taken back is gone, and the sent one is left as it was");
    // A start that was sent cannot be taken back: Stop on it changes nothing.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.dispatch_cancel("dsp-00000000000b".to_string(), cx)));
    cx.run_until_parked();
    assert!(matches!(store.read().unwrap().get("dsp-00000000000b").map(|item| &item.state), Some(Assigned::Sent { .. })));
}

#[gpui_kit::test]
fn the_timer_reads_the_file_while_the_window_is_open_and_is_not_started_in_the_window_of_a_computer(cx: &mut TestAppContext) {
    let sim = both_full();
    let (_guard, workspace, store) = manager_window(cx, "timer", &sim);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.start_dispatch_watch(cx)));
    assert!(cx.update(|cx| workspace.read(cx).dispatch.is_looking()), "started");
    write(&store, vec![assignment("dsp-00000000000c", 4, Assigned::Unknown { computer: None, why: "the connection broke".into(), at: 5 })]);
    assert!(waiting_of(cx, &workspace, 4).is_empty(), "nothing is read between two beats");
    wait_for(cx, 1);
    assert_eq!(waiting_of(cx, &workspace, 4).len(), 1, "the next beat read the file");

    // The window of a Computer has no ledger of this one to look at.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.dispatch = Default::default();
            ws.dispatch.store = Some(store.clone());
            ws.machine = Some("elsewhere".to_string());
            ws.start_dispatch_watch(cx);
        })
    });
    assert!(!cx.update(|cx| workspace.read(cx).dispatch.is_looking()));
}

#[gpui_kit::test]
fn a_computer_that_was_freed_takes_the_work_that_waited_for_it_once_and_the_row_goes(cx: &mut TestAppContext) {
    let sim = both_full();
    let (_guard, workspace, store) = manager_window(cx, "freed", &sim);
    // The Manager in pane 4 asked for a worker anywhere: nothing fits, so it waits, as the command line left it.
    let placed = request(&store, sim.as_ref(), Request { manager: MANAGER, ..ask("scout") }).unwrap().0;
    assert_eq!(placed.state, Assigned::Waiting);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.start_dispatch_watch(cx)));
    wait_for(cx, 1);
    assert_eq!(waiting_of(cx, &workspace, 4), vec![(placed.id.clone(), true)], "the roster shows the start that waits");

    // Time goes on and devbox stays full: it is looked at again and again, and nothing is sent.
    for _ in 0..4 {
        sim.tick(120);
        wait_for(cx, 6);
    }
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 0);
    assert_eq!(waiting_of(cx, &workspace, 4).len(), 1);

    // devbox is freed: the next go through what waits sends the start there, once.
    sim.with(Some("devbox"), |host| host.working = Some(0));
    for _ in 0..4 {
        sim.tick(120);
        wait_for(cx, 6);
    }
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![placed.id.clone()], "the key of the start is the id of the assignment, and it was sent once");
    assert_eq!(sim.of(Some("devbox"), |host| host.began.len()), 1);
    assert!(matches!(store.read().unwrap().get(&placed.id).map(|item| &item.state), Some(Assigned::Started { computer: Some(name), .. }) if name == "devbox"));
    assert!(waiting_of(cx, &workspace, 4).is_empty(), "the row of a start that began is the roster's own row of its pane now");
    // Time goes on: nothing is sent again.
    for _ in 0..3 {
        sim.tick(600);
        wait_for(cx, 6);
    }
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1);
    assert_eq!(sim.began(), 1);
}

/// This Computer full and devbox with room: the Manager in pane 4 handed a worker out and it began there, so no row waits and the worker is followed. Its pane there, and the simulated Computers.
fn followed_worker(cx: &mut TestAppContext, name: &str) -> (crate::probe::WindowGuard, Entity<Workspace>, Store, Arc<Sim>, u32) {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let sim = Arc::new(sim);
    let (guard, workspace, store) = manager_window(cx, name, &sim);
    let placed = request(&store, sim.as_ref(), Request { manager: MANAGER, ..ask("scout") }).unwrap().0;
    let Assigned::Started { pane, .. } = placed.state.clone() else { panic!("{placed:?}") };
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.start_dispatch_watch(cx)));
    (guard, workspace, store, sim, pane)
}

#[gpui_kit::test]
fn a_worker_on_another_computer_is_followed_while_the_window_is_open_and_its_question_reaches_its_manager_once(cx: &mut TestAppContext) {
    let (_guard, _workspace, _store, sim, pane) = followed_worker(cx, "followed");
    // Nothing waits, and the worker is at work: the timer goes through the ledger all the same, and the Manager is told nothing.
    for _ in 0..2 {
        sim.tick(120);
        wait_for(cx, 6);
    }
    assert!(sim.of(Some("devbox"), |host| host.looked) > 0, "its Computer was looked at");
    assert!(sim.told().is_empty(), "{:?}", sim.told());
    // The agent there stops to ask something: its Manager is told, in its own pane, once.
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("Which branch?")));
    for _ in 0..2 {
        sim.tick(120);
        wait_for(cx, 6);
    }
    let told = sim.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, MANAGER);
    assert!(told[0].1.contains("Which branch?"), "{}", told[0].1);
    for _ in 0..3 {
        sim.tick(600);
        wait_for(cx, 6);
    }
    assert_eq!(sim.told().len(), 1, "what it still asks is not told again");
    assert_eq!(sim.began(), 1, "and nothing is started again");
}

#[gpui_kit::test]
fn a_worker_that_is_over_is_looked_at_less_often_than_one_at_work(cx: &mut TestAppContext) {
    let (_guard, _workspace, _store, sim, pane) = followed_worker(cx, "paces");
    // The beats on which devbox was looked at, one by one.
    let looks_in = |cx: &mut TestAppContext, beats: u32| -> Vec<u32> {
        let mut at = Vec::new();
        let mut seen = sim.of(Some("devbox"), |host| host.looked);
        for beat in 0..beats {
            wait_for(cx, 1);
            let now = sim.of(Some("devbox"), |host| host.looked);
            if now != seen {
                at.push(beat);
                seen = now;
            }
        }
        at
    };
    let at = looks_in(cx, 40);
    assert!(at.len() >= 3, "a worker at work is looked at again and again: {at:?}");
    assert!(at.windows(2).all(|pair| pair[1] - pair[0] <= 6), "about every quarter of a minute: {at:?}");
    // It ends, and is told once: from then on it is looked at now and then.
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Finished, Some("Done.")));
    looks_in(cx, 30);
    assert_eq!(sim.told().len(), 1, "{:?}", sim.told());
    let at = looks_in(cx, 80);
    assert!(at.len() >= 2, "it is still looked at, for what it does next: {at:?}");
    assert!(at.windows(2).all(|pair| pair[1] - pair[0] >= 20), "but not every quarter of a minute: {at:?}");
}
