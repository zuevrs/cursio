//! The workers of a Manager that run on other Computers, as a reply to them has to know them (`shown::Helper`): which worker each is by its assignment, where it is exactly, and how it stood when it was
//! last looked at, read from the ledger away from the window. The Computers are simulated; nothing here reaches a network or runs an agent.

use super::super::drive::{request, tick};
use super::super::facts::Doing;
use super::super::ledger::{Assignment, Request, State, Store};
use super::super::shown::{self, helper_of, helpers_for, helpers_of};
use crate::testkit::dispatch_sim::{Sim, ask, store as ledger_for};

/// This Computer full and devbox with room: the Manager in pane 7 handed one worker out, and it began there as pane `pane`.
fn begun(name: &str, of: Request) -> (Sim, Store, String, u32) {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = ledger_for(&sim, &format!("helpers-{name}"));
    let placed = request(&store, &sim, of).unwrap().0;
    let State::Started { computer: Some(there), pane, .. } = placed.state.clone() else { panic!("{placed:?}") };
    assert_eq!(there, "devbox");
    (sim, store, placed.id, pane)
}

fn item(store: &Store, id: &str) -> Assignment {
    store.read().unwrap().get(id).unwrap().clone()
}

/// One beat of the timer: a quarter of a minute goes by, and the steps of a placement go through the ledger.
fn beat(sim: &Sim, store: &Store) {
    sim.tick(15);
    tick(store, sim).unwrap();
}

#[test]
fn a_worker_on_another_computer_is_a_helper_that_says_where_it_is_and_what_a_look_bound_to_it() {
    let (sim, store, id, pane) = begun("fresh", ask("w"));
    let helper = helper_of(&item(&store, &id)).expect("a worker that began on another Computer is a helper of its Manager");
    assert_eq!((helper.id.as_str(), helper.manager, helper.computer.as_str(), helper.pane), (id.as_str(), 7, "devbox", pane));
    assert_eq!((helper.name.as_str(), helper.agent.as_str(), helper.project.as_str(), helper.terminal), ("w", "claude", "app", false));
    assert_eq!(helper.bound, None, "nothing was looked at yet: nothing says that the number is the worker's");
    assert!(helper.followed && !helper.ended);
    assert_eq!(helper.doing, None);
    beat(&sim, &store);
    let helper = helper_of(&item(&store, &id)).unwrap();
    assert_eq!(helper.bound.map(|bound| bound.server), Some(100), "the first look binds the run of the far session server");
    assert_eq!(helper.doing, Some(Doing::Working));
}

#[test]
fn a_helper_holds_no_prompt_and_no_word_of_what_its_manager_told_it() {
    let (_sim, store, id, _) = begun("private", ask("w"));
    let helper = helper_of(&item(&store, &id)).unwrap();
    let held = format!("{helper:?}");
    assert!(!held.contains("Do the work"), "the prompt of the work is the ledger's and nobody else's: {held}");
}

#[test]
fn a_worker_that_finished_is_a_helper_while_it_is_followed_and_is_none_once_its_program_ended() {
    let (sim, store, id, pane) = begun("finished", ask("w"));
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Finished, Some("Done.")));
    beat(&sim, &store);
    let after = item(&store, &id);
    assert!(matches!(after.state, State::Over { .. }), "its place is free once it has done what it was asked: {:?}", after.state);
    let helper = helper_of(&after).expect("it waits for the next thing, and its Manager may write to it");
    assert_eq!(helper.doing, Some(Doing::Finished));
    assert!(helper.followed && !helper.ended);
    sim.with(Some("devbox"), |host| host.worker_ends(pane, 0));
    beat(&sim, &store);
    assert_eq!(helper_of(&item(&store, &id)), None, "a program that ended takes no words, and is no row to write to");
}

#[test]
fn a_worker_whose_pane_is_not_known_to_be_its_own_any_more_is_no_helper() {
    let (sim, store, id, _) = begun("moved", ask("w"));
    beat(&sim, &store);
    assert!(helper_of(&item(&store, &id)).is_some());
    // The far session server was started again: the number belongs to no worker of this assignment any more.
    sim.with(Some("devbox"), |host| host.restart_server());
    beat(&sim, &store);
    let after = item(&store, &id);
    assert!(matches!(after.state, State::Over { .. }), "{:?}", after.state);
    assert_eq!(helper_of(&after), None, "the ledger's own look found that its pane is not its own: a reply is not aimed at the number");
}

#[test]
fn work_that_waits_and_work_that_began_on_this_computer_are_no_helpers_to_write_to() {
    let full = Sim::new();
    full.add("devbox", 1);
    for name in [None, Some("devbox")] {
        full.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let waiting = request(&ledger_for(&full, "helpers-waits"), &full, ask("a")).unwrap().0;
    assert_eq!(waiting.state, State::Waiting);
    assert_eq!(helper_of(&waiting), None, "it has no pane anywhere yet");
    let here = Sim::new();
    // Work is refused where the person allowed no Computer at all, so one is allowed; this Computer is tried before it.
    here.add("devbox", 1);
    let began_here = request(&ledger_for(&here, "helpers-here"), &here, ask("a")).unwrap().0;
    assert!(matches!(began_here.state, State::Started { computer: None, .. }), "{:?}", began_here.state);
    assert_eq!(helper_of(&began_here), None, "its pane is in the session of this window, where the Manager lists it as a Thread");
}

#[test]
fn the_helpers_of_a_manager_are_the_ones_it_asked_for_in_the_run_of_the_session_server_it_is_in() {
    let (_sim, store, _id, _) = begun("manager", ask("w"));
    let helpers = helpers_of(&store.read().unwrap().items);
    assert_eq!(helpers.len(), 1);
    assert_eq!(helpers_for(&helpers, 7, None).count(), 1);
    assert_eq!(helpers_for(&helpers, 8, None).count(), 0, "the helpers of another Manager are not its");
    let mut asked_in_run_five = helpers.clone();
    asked_in_run_five[0].server = Some(5);
    assert_eq!(helpers_for(&asked_in_run_five, 7, Some(5)).count(), 1);
    assert_eq!(helpers_for(&asked_in_run_five, 7, Some(6)).count(), 0, "the session server was started again: the pane 7 of now is another pane than the Manager that asked");
    assert_eq!(helpers_for(&asked_in_run_five, 7, None).count(), 1, "where a run is not known, the number decides");
}

#[test]
fn a_look_hands_over_the_helpers_with_the_rows_and_only_when_the_file_changed() {
    let (sim, store, _id, _) = begun("look", ask("w"));
    let first = shown::look(&store, None);
    assert_eq!(first.helpers.as_ref().map(Vec::len), Some(1));
    let second = shown::look(&store, first.seen);
    assert_eq!(second.helpers, None, "the file is the one that was read the last time: nothing is read again");
    let nothing = shown::look(&ledger_for(&sim, "helpers-no-file"), None);
    assert_eq!(nothing.helpers, Some(Vec::new()), "no file: no worker");
}
