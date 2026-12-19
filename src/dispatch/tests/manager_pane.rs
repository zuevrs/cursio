//! The pane that a Manager is told in when its worker on another Computer asks or ends (`real::may_be_told`): the pane that is the Manager now, even when its agent was put in another pane in the
//! same place, an agent's pane, and never a shell. The panes are listed as a session server lists them; nothing is run.

use super::super::drive::{Ask, Computers, Sent, Told as Handed, request, tick};
use super::super::facts::{Doing, Facts};
use super::super::judge::Allowance;
use super::super::ledger::{Assignment, Sending, State};
use super::super::real;
use crate::testkit::dispatch_sim::{Sim, ask, store as ledger_for};
use crate::testkit::small::status;
use crate::wire::{AgentState, PaneInfo};
use std::sync::Mutex;

/// A pane with `program` in front that has said nothing and is marked as nothing.
fn pane(id: u32, program: &str) -> PaneInfo {
    PaneInfo { process: program.into(), ..crate::wire::pane_info_for_test(id) }
}

/// A Thread that took the place of the panes `took`.
fn thread_in_place_of(id: u32, took: &[u32]) -> PaneInfo {
    PaneInfo { thread: true, replaced: took.to_vec(), ..pane(id, "cursio") }
}

#[test]
fn a_manager_whose_pane_was_replaced_is_told_in_the_pane_that_took_its_place() {
    let panes = [pane(3, "zsh"), thread_in_place_of(12, &[7])];
    assert_eq!(real::manager_pane(&panes, 7).map(|pane| pane.id), Some(12));
    assert_eq!(real::may_be_told(&panes, 7), Ok(12), "the Thread that the person is looking at now");
    assert_eq!(real::may_be_told(&panes, 12), Ok(12), "and that pane is still itself");
    assert!(matches!(real::may_be_told(&panes, 9), Err(Handed::Gone(_))), "another number is another pane");
}

#[test]
fn a_manager_replaced_more_than_once_is_told_in_the_last_pane_of_its_places() {
    // 7 was replaced by 12, and 12 by 15: the pane that stands there now says both.
    let panes = [thread_in_place_of(15, &[7, 12])];
    assert_eq!(real::may_be_told(&panes, 7), Ok(15));
    assert_eq!(real::may_be_told(&panes, 12), Ok(15));
    // While the pane that was replaced last is still listed, the later one is the Manager.
    let both = [thread_in_place_of(12, &[7]), thread_in_place_of(15, &[7, 12])];
    assert_eq!(real::may_be_told(&both, 7), Ok(15));
}

#[test]
fn a_manager_that_was_not_replaced_is_the_pane_of_its_number() {
    let panes = [PaneInfo { thread: true, ..pane(7, "cursio") }, thread_in_place_of(12, &[4])];
    assert_eq!(real::may_be_told(&panes, 7), Ok(7));
    assert_eq!(real::manager_pane(&panes, 4).map(|pane| pane.id), Some(12));
    assert!(real::manager_pane(&[], 7).is_none(), "no pane lists it: it is gone");
}

#[test]
fn a_manager_whose_pane_was_replaced_is_not_taken_for_a_closed_one() {
    let panes = [pane(3, "zsh"), thread_in_place_of(12, &[7]), PaneInfo { thread: true, ..pane(5, "cursio") }];
    assert_eq!(real::closed_among(&panes, &[7, 5, 9]), [9], "7 stands in pane 12, 5 is there, and nothing lists 9");
    assert!(real::closed_among(&[], &[7]).is_empty(), "a server with no pane at all says nothing of a Manager: its panes may not be back yet");
}

#[test]
fn a_manager_replaced_by_a_shell_is_told_nothing_there() {
    let shell = PaneInfo { replaced: vec![7], ..pane(12, "zsh") };
    assert!(matches!(real::may_be_told(&[shell], 7), Err(Handed::Gone(why)) if why.contains("shell")), "what is typed into a shell runs there");
}

#[test]
fn a_pane_marked_as_a_manager_whose_agent_ended_and_left_its_shell_is_refused_and_never_typed_into() {
    // The mark is the person's and stays when the agent ends: with the shell back in front the line is held off (the agent may be started in that pane again) and never typed.
    for shell in ["zsh", "bash", "-fish", "/bin/sh"] {
        let marked = PaneInfo { manager: true, ..pane(7, shell) };
        assert!(matches!(real::may_be_told(&[marked], 7), Err(Handed::Refused(why)) if why.contains("shell")), "{shell}");
    }
    let started_again = PaneInfo { manager: true, ..pane(7, "claude") };
    assert_eq!(real::may_be_told(&[started_again], 7), Ok(7), "told once an agent is in front again");
    // A pane that is no Manager and says nothing is no agent's at all: the end of the telling.
    assert!(matches!(real::may_be_told(&[pane(7, "zsh")], 7), Err(Handed::Gone(_))));
}

#[test]
fn a_program_that_said_how_it_stands_and_a_thread_are_told_whatever_is_in_front() {
    let said = PaneInfo { status: Some(status(AgentState::Working)), ..pane(7, "node") };
    assert_eq!(real::may_be_told(&[said], 7), Ok(7));
    let thread = PaneInfo { thread: true, ..pane(7, "cursio") };
    assert_eq!(real::may_be_told(&[thread], 7), Ok(7));
}

/// The Computers of `Sim`, with the Manager's side as a session server lists its panes: what the Manager is told goes where `real` says, and is kept, and nowhere else.
struct WithPanes<'a> {
    far: &'a Sim,
    panes: Mutex<Vec<PaneInfo>>,
    typed: Mutex<Vec<(u32, String)>>,
    /// The run of the session server that these panes are of, as the server says it (none: it cannot be asked).
    run: Mutex<Option<u64>>,
}

impl Computers for WithPanes<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.far.allowed()
    }

    fn cap(&self) -> u32 {
        self.far.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        self.far.elsewhere(manager)
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        real::closed_among(&self.panes.lock().unwrap(), managers)
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.far.look(computer, ask)
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.far.send(sending)
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Handed {
        // As `World::tell` does, over the conversation that says which run it is with: a Manager of another run is nobody to tell.
        if let Some(gone) = (*self.run.lock().unwrap()).and_then(|now| Handed::of_another_run(run, now)) {
            return gone;
        }
        match real::may_be_told(&self.panes.lock().unwrap(), manager) {
            Ok(pane) => {
                self.typed.lock().unwrap().push((pane, text.to_string()));
                Handed::Delivered
            }
            Err(not) => not,
        }
    }

    fn session_run(&self) -> Option<u64> {
        *self.run.lock().unwrap()
    }
}

/// The Computers of `Sim` with a session server in the run `run` whose panes are `panes`.
fn in_run(far: &Sim, run: Option<u64>, panes: Vec<PaneInfo>) -> WithPanes<'_> {
    WithPanes { far, panes: Mutex::new(panes), typed: Mutex::new(Vec::new()), run: Mutex::new(run) }
}

#[test]
fn a_question_that_comes_after_a_cut_link_and_after_the_manager_was_switched_is_told_once_in_the_pane_that_is_the_manager_now() {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let world = in_run(&sim, None, vec![PaneInfo { thread: true, ..pane(7, "cursio") }]);
    let store = ledger_for(&sim, "switched-after-cut");
    let placed = request(&store, &world, ask("w")).unwrap().0;
    let State::Started { computer: Some(_), pane: worker, .. } = placed.state.clone() else { panic!("{placed:?}") };
    let beat = || {
        sim.tick(15);
        tick(&store, &world).unwrap();
    };
    beat();
    // The link is cut, and the worker asks while nobody can hear it.
    sim.with(Some("devbox"), |host| {
        host.worker_says(worker, Doing::Asking, Some("Which branch?"));
        host.up = false;
        host.why_down = "ssh: connect to host devbox port 22: Operation timed out".to_string();
    });
    beat();
    assert!(world.typed.lock().unwrap().is_empty(), "nothing is told over a link that is cut");
    // Meanwhile the person switched the agent of the Manager: another Thread stands in its place, and the link comes back.
    *world.panes.lock().unwrap() = vec![thread_in_place_of(12, &[7])];
    sim.with(Some("devbox"), |host| host.up = true);
    beat();
    let typed = world.typed.lock().unwrap().clone();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert_eq!(typed[0].0, 12, "the Thread that stands in the Manager's place now");
    assert!(typed[0].1.starts_with("[cursio] ") && typed[0].1.contains("Which branch?"), "{}", typed[0].1);
    for _ in 0..3 {
        beat();
    }
    assert_eq!(world.typed.lock().unwrap().len(), 1, "told once");
    assert!(matches!(store.read().unwrap().get(&placed.id).unwrap().state, State::Started { .. }), "it is still the worker that began");
    assert_eq!(sim.began(), 1, "and nothing was started again");
}

/// This Computer and devbox, both full: what is asked waits.
fn all_full(sim: &Sim) {
    sim.add("devbox", 3);
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
}

#[test]
fn work_that_waits_for_a_manager_of_an_earlier_run_of_the_session_server_is_let_go_of_and_not_started_for_the_pane_that_has_its_number_now() {
    let sim = Sim::new();
    all_full(&sim);
    let world = in_run(&sim, Some(100), vec![PaneInfo { thread: true, ..pane(7, "cursio") }]);
    let store = ledger_for(&sim, "earlier-run-waits");
    let asked = request(&store, &world, ask("w")).unwrap().0;
    assert_eq!(asked.state, State::Waiting);
    assert_eq!(asked.manager_server, Some(100), "the run that the Manager asked in is written down with its work");
    // The session server is started again: a Thread that asked for nothing has the number 7 in the run after, and there is room on devbox.
    *world.run.lock().unwrap() = Some(200);
    sim.with(Some("devbox"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &world).unwrap();
    let after = store.read().unwrap().get(&asked.id).unwrap().clone();
    assert!(matches!(&after.state, State::Refused { why } if why.contains("session")), "{after:?}");
    assert_eq!(sim.began(), 0, "nothing was started for a Manager that is not there, under the caps and the power of the pane that has its number now");
}

#[test]
fn work_that_waits_for_a_manager_of_the_same_run_is_started_when_there_is_room() {
    let sim = Sim::new();
    all_full(&sim);
    let world = in_run(&sim, Some(100), vec![PaneInfo { thread: true, ..pane(7, "cursio") }]);
    let store = ledger_for(&sim, "same-run-waits");
    let asked = request(&store, &world, ask("w")).unwrap().0;
    assert_eq!(asked.state, State::Waiting);
    sim.with(Some("devbox"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &world).unwrap();
    let after = store.read().unwrap().get(&asked.id).unwrap().clone();
    assert!(matches!(after.state, State::Started { computer: Some(_), .. }), "{after:?}");
    assert_eq!(sim.began(), 1);
}

#[test]
fn what_a_worker_asks_after_the_session_server_was_started_again_is_not_typed_into_the_pane_that_has_its_managers_number_now() {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let world = in_run(&sim, Some(100), vec![PaneInfo { thread: true, ..pane(7, "cursio") }]);
    let store = ledger_for(&sim, "earlier-run-asks");
    let placed = request(&store, &world, ask("w")).unwrap().0;
    let State::Started { computer: Some(_), pane: worker, .. } = placed.state.clone() else { panic!("{placed:?}") };
    let beat = || {
        sim.tick(15);
        tick(&store, &world).unwrap();
    };
    beat();
    // The session server is started again: the Manager of the run before is gone, and another Thread has the number 7 in this one. The worker asks, and nobody of the first run is left to hear it.
    *world.run.lock().unwrap() = Some(200);
    *world.panes.lock().unwrap() = vec![PaneInfo { thread: true, ..pane(7, "cursio") }];
    sim.with(Some("devbox"), |host| host.worker_says(worker, Doing::Asking, Some("Which branch?")));
    for _ in 0..4 {
        beat();
    }
    let typed = world.typed.lock().unwrap().clone();
    assert!(typed.is_empty(), "a Thread that never asked for this work is not told what its worker asks: {typed:?}");
    let item = store.read().unwrap().get(&placed.id).unwrap().clone();
    assert!(item.relay.as_ref().and_then(|relay| relay.ended.as_deref()).is_some_and(|why| why.contains("session")), "the following ended, and says why: {:?}", item.relay);
    assert!(matches!(item.state, State::Started { .. }), "the worker is left as it is");
    assert_eq!(sim.began(), 1, "and nothing was started again");
}

#[test]
fn work_with_no_run_written_down_goes_by_the_managers_number_alone_as_it_always_did() {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    // The server could not say which run it is when the Manager asked (an older ledger has none either): nothing is written down, and nothing is compared.
    let world = in_run(&sim, None, vec![PaneInfo { thread: true, ..pane(7, "cursio") }]);
    let store = ledger_for(&sim, "no-run-written");
    let placed = request(&store, &world, ask("w")).unwrap().0;
    assert_eq!(placed.manager_server, None);
    let State::Started { computer: Some(_), pane: worker, .. } = placed.state.clone() else { panic!("{placed:?}") };
    sim.tick(15);
    tick(&store, &world).unwrap();
    *world.run.lock().unwrap() = Some(200);
    sim.with(Some("devbox"), |host| host.worker_says(worker, Doing::Asking, Some("Which branch?")));
    for _ in 0..3 {
        sim.tick(15);
        tick(&store, &world).unwrap();
    }
    let typed = world.typed.lock().unwrap().clone();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert_eq!(typed[0].0, 7, "told in the pane of its number");
}

#[test]
fn the_run_that_a_manager_asked_in_is_written_to_the_ledger_when_it_is_known_and_an_older_ledger_reads_without_it() {
    let sim = Sim::new();
    sim.add("devbox", 3);
    let world = in_run(&sim, Some(100), Vec::new());
    let store = ledger_for(&sim, "run-in-the-file");
    let placed = request(&store, &world, ask("a")).unwrap().0;
    let mut written = serde_json::to_value(&placed).unwrap();
    assert_eq!(written["manager_server"], 100);
    // What an older build wrote has no such word: it reads as none, and none is not written.
    written.as_object_mut().unwrap().remove("manager_server");
    let older: Assignment = serde_json::from_value(written).unwrap();
    assert_eq!(older.manager_server, None);
    assert!(serde_json::to_value(&older).unwrap().get("manager_server").is_none());
}
