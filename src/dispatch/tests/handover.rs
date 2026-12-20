//! A start that was answered is a Thread on its way to a Computer, and it counts there from the moment it began: its pane is there, but its program has not run yet, so it holds no place among the
//! Threads that the Computer counts (`acp::places`), and a look at the Computer that comes between the two says too few. The ledger counts the worker itself until the Computer shows a place for it,
//! which is when it says more Threads at work than it did when the worker was placed (`Assignment::counted`), and for `SHOWS_WITHIN` at most. The Computer says what it holds by the places that are held
//! in a folder of the test (`launching::Counting`, which is what `fit_here` reads); every other part of the world is simulated (`testkit::dispatch_sim`), and nothing here starts an agent or
//! reaches a network.

use super::super::SHOWS_WITHIN;
use super::super::drive::{Ask, Computers, request, tick};
use super::super::facts::Standing;
use super::super::judge::Why;
use super::super::ledger::{Inputs, Looks, Reserved, State, Store};
use super::launching::{AFTER_THE_PAUSE, Counting, alone, is_started, state_of};
use crate::acp::places::{self, Places};
use crate::testkit::dispatch_sim::{Sim, Start, ask, store};
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// This Computer with the limit that the person set on it (and one that is down, so that a start that it cannot take waits), the folder that its places are held in, and a ledger.
fn world(limit: u32, name: &str) -> (Sim, Scratch, PathBuf, Store) {
    let sim = alone(limit);
    let scratch = Scratch::new(name);
    let dir = scratch.create().to_path_buf();
    let store = store(&sim, name);
    (sim, scratch, dir, store)
}

/// How many Threads were counted at work on its Computer when the worker `id` was placed, as the ledger keeps it.
fn counted_of(store: &Store, id: &str) -> Option<u32> {
    store.read().unwrap().get(id).unwrap().counted
}

/// The pane that the worker `id` began as.
fn pane_of(store: &Store, id: &str) -> u32 {
    match state_of(store, id) {
        State::Started { pane, .. } => pane,
        other => panic!("{id} did not begin: {other:?}"),
    }
}

#[test]
fn a_look_that_comes_after_a_start_and_before_its_program_has_taken_its_place_is_not_room() {
    let (sim, _scratch, dir, store) = world(1, "handover-gap");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    // Its pane is there and its shell has not run the program yet, so no place is held; the next look at the Computer is a moment later than the answer to the start.
    sim.tick(2);
    assert_eq!(places::held_in(&dir), Some(0), "the program has not reached its launch");
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "the Computer is limited to one Thread and one is on its way: {second:?} (began {})", sim.began());
    assert!(second.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "{:?}", second.reasons);
    assert_eq!(sim.began(), 1, "nothing was sent for it");
}

#[test]
fn each_start_is_counted_once_from_its_answer_to_the_place_that_shows_for_it() {
    let (sim, _scratch, dir, store) = world(2, "handover-once");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let places = Places::new(dir.clone(), || Some(2));
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    assert_eq!(counted_of(&store, &first.id), Some(0), "no Thread was counted at work when it was placed");
    // Nothing is held yet and the limit is two: the next start fits, and is placed with the first counted.
    sim.tick(2);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert!(is_started(&second.state), "{second:?}");
    assert_eq!(counted_of(&store, &second.id), Some(1), "the first was counted when it was placed");
    // Two are on their way and the limit is two: the third is told two, though the Computer says none.
    sim.tick(2);
    let third = request(&store, &world, ask("third")).unwrap().0;
    assert_eq!(third.state, State::Waiting, "{third:?}");
    assert!(third.reasons.contains(&(None, Why::HostFull { working: 2, limit: 2 })), "{:?}", third.reasons);
    assert_eq!(sim.began(), 2);
    // Both programs take their places: the Computer says two, which is what the ledger counted, and not four.
    let first_thread = places.for_a_launch();
    let second_thread = places.for_a_launch();
    assert_eq!(places::held_in(&dir), Some(2));
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert_eq!(state_of(&store, &third.id), State::Waiting);
    assert_eq!(sim.began(), 2, "two Threads work and the limit is two");
    assert_eq!(counted_of(&store, &first.id), None, "its place has shown: the Computer counts it from now on");
    assert_eq!(counted_of(&store, &second.id), None);
    // One of them ends: there is room for exactly one, and the pass that finds it starts the third.
    drop(first_thread);
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &third.id)), "{:?}", state_of(&store, &third.id));
    assert_eq!(sim.began(), 3);
    drop(second_thread);
}

#[test]
fn a_program_that_looks_later_with_its_own_handle_on_the_file_still_counts_the_start() {
    let (sim, _scratch, dir, store) = world(1, "handover-restart");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    sim.tick(2);
    // The window is restarted, or another program of Cursio asks: what is counted is in the file, and not in the program that made the start.
    let again = Store::at(store.file().to_path_buf()).with_clock(sim.clock());
    let second = request(&again, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "{second:?}");
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_thread_that_works_for_someone_else_is_counted_by_the_computer_and_the_start_on_its_way_by_the_ledger() {
    let (sim, _scratch, dir, store) = world(2, "handover-other");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let places = Places::new(dir.clone(), || Some(2));
    let other = places.for_a_launch();
    assert!(other.is_some());
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "one of two places was free: {first:?}");
    assert_eq!(counted_of(&store, &first.id), Some(1), "the other Thread was counted when it was placed");
    // The other Thread works, and the first is on its way: two, and the limit is two.
    sim.tick(2);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "{second:?}");
    assert!(second.reasons.contains(&(None, Why::HostFull { working: 2, limit: 2 })), "{:?}", second.reasons);
    // The first takes its place: the Computer says two, as the ledger did, and the start is not counted a second time.
    let first_thread = places.for_a_launch();
    assert_eq!(places::held_in(&dir), Some(2));
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert_eq!(state_of(&store, &second.id), State::Waiting);
    assert_eq!(sim.began(), 1);
    // The other Thread ends: one is free.
    drop(other);
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &second.id)), "{:?}", state_of(&store, &second.id));
    drop(first_thread);
}

#[test]
fn work_that_ends_while_a_start_is_on_its_way_holds_the_next_one_back_only_for_the_bound() {
    // The bound is what this costs: a Thread that was at work when the first was placed ends before the first takes its place, so the Computer says as many Threads at work as it did then, and nothing
    // tells the one place that shows from the one that was there before. The next start waits for the bound, and is not kept for ever.
    let (sim, _scratch, dir, store) = world(2, "handover-ends");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let places = Places::new(dir.clone(), || Some(2));
    let other = places.for_a_launch();
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    drop(other);
    let first_thread = places.for_a_launch();
    assert_eq!(places::held_in(&dir), Some(1));
    sim.tick(2);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "one Thread works and one is counted: {second:?}");
    assert!(second.reasons.contains(&(None, Why::HostFull { working: 2, limit: 2 })), "{:?}", second.reasons);
    sim.tick(SHOWS_WITHIN);
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &second.id)), "{:?}", state_of(&store, &second.id));
    assert_eq!(sim.began(), 2);
    drop(first_thread);
}

#[test]
fn a_place_that_never_shows_is_not_kept_back_for_ever_and_the_bound_is_at_most() {
    let (sim, _scratch, dir, store) = world(1, "handover-never");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    // Its program never took a place (it did not start, or it found none free): at the bound it is still counted, and a second after it is not.
    sim.tick(SHOWS_WITHIN);
    let at_the_bound = request(&store, &world, ask("at-the-bound")).unwrap().0;
    assert_eq!(at_the_bound.state, State::Waiting, "{at_the_bound:?}");
    sim.tick(1);
    let past_it = request(&store, &world, ask("past-it")).unwrap().0;
    assert!(is_started(&past_it.state), "{past_it:?}");
    assert_eq!(sim.began(), 2);
    assert!(is_started(&state_of(&store, &first.id)), "the ledger does not say that the first is over: it only no longer waits for its place");
    assert_eq!(places::held_in(&dir), Some(0));
}

#[test]
fn a_place_that_showed_and_was_freed_is_not_counted_again_while_the_bound_runs() {
    let (sim, _scratch, dir, store) = world(1, "handover-shown");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let began_at = sim.now.load(Ordering::SeqCst);
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    sim.tick(2);
    let thread = Places::new(dir.clone(), || Some(1)).for_a_launch();
    assert!(thread.is_some());
    // A look that comes while the Thread holds its place shows it.
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "{second:?}");
    assert!(second.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "{:?}", second.reasons);
    assert_eq!(counted_of(&store, &first.id), None);
    // Its turn ends a moment later and the place is free, long before the bound is over: the Computer says none, and the ledger does not read that as a start that is on its way again.
    drop(thread);
    sim.tick(AFTER_THE_PAUSE);
    assert!(sim.now.load(Ordering::SeqCst) - began_at < SHOWS_WITHIN, "the bound is still running");
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &second.id)), "{:?}", state_of(&store, &second.id));
    assert_eq!(sim.began(), 2);
}

#[test]
fn a_worker_that_ends_before_its_place_shows_frees_it_at_once_inside_the_bound() {
    let (sim, _scratch, dir, store) = world(1, "handover-ended");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    sim.tick(2);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "{second:?}");
    // The first worker ends without ever having held a place: its pane is over, and the pass that sees it lets its place go, long before the bound is over.
    let pane = pane_of(&store, &first.id);
    sim.with(None, |host| host.pane_is(pane, Some(Standing::Over)));
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert!(matches!(state_of(&store, &first.id), State::Over { .. }), "{:?}", state_of(&store, &first.id));
    assert!(is_started(&state_of(&store, &second.id)), "{:?}", state_of(&store, &second.id));
    assert_eq!(sim.began(), 2);
    // The second holds that place now, as the first did: one more start in the same second is told so.
    let third = request(&store, &world, ask("third")).unwrap().0;
    assert_eq!(third.state, State::Waiting, "{third:?}");
    assert!(third.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "{:?}", third.reasons);
}

#[test]
fn a_start_that_the_computer_refuses_began_nothing_and_leaves_nothing_counted() {
    let (sim, _scratch, dir, store) = world(1, "handover-refused");
    let world = Counting { sim: &sim, dir: dir.clone() };
    sim.with(None, |host| host.start = Start::Refuses("not here".to_string()));
    let refused = request(&store, &world, ask("first")).unwrap().0;
    assert!(matches!(refused.state, State::Refused { .. }), "{refused:?}");
    assert_eq!(counted_of(&store, &refused.id), None);
    sim.with(None, |host| host.start = Start::Works);
    sim.tick(2);
    let next = request(&store, &world, ask("second")).unwrap().0;
    assert!(is_started(&next.state), "nothing began, so nothing is on its way: {next:?}");
    assert_eq!(sim.began(), 1);
}

#[test]
fn work_without_a_first_message_or_with_its_agent_in_the_pane_is_not_waited_for() {
    // Neither takes a place as its program begins (a Thread that rests has none until a turn begins; an agent in the pane's own screen is no Thread), so no look is missing it.
    let (sim, _scratch, dir, store) = world(1, "handover-none");
    let world = Counting { sim: &sim, dir: dir.clone() };
    let mut resting = ask("resting");
    resting.order.prompt = None;
    let first = request(&store, &world, resting).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    assert_eq!(counted_of(&store, &first.id), None);
    sim.tick(2);
    let mut in_the_pane = ask("in-the-pane");
    in_the_pane.order.terminal = true;
    let second = request(&store, &world, in_the_pane).unwrap().0;
    assert!(is_started(&second.state), "the Computer says that none work: {second:?}");
    assert_eq!(counted_of(&store, &second.id), None);
    sim.tick(2);
    let third = request(&store, &world, ask("third")).unwrap().0;
    assert!(is_started(&third.state), "{third:?}");
    assert_eq!(sim.began(), 3);
}

#[test]
fn what_an_older_ledger_holds_and_a_look_in_the_same_second_are_counted_as_they_always_were() {
    let (sim, _scratch, dir, store) = world(1, "handover-older");
    let world = Counting { sim: &sim, dir: dir.clone() };
    // A look in the same second as the answer to the start does not have the worker: it is counted, with a baseline or without one.
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    let same_second = request(&store, &world, ask("same-second")).unwrap().0;
    assert_eq!(same_second.state, State::Waiting, "{same_second:?}");
    store
        .change(|ledger, _| {
            ledger.items.iter_mut().for_each(|item| item.counted = None);
            Ok(())
        })
        .unwrap();
    let legacy_same_second = request(&store, &world, ask("legacy-same-second")).unwrap().0;
    assert_eq!(legacy_same_second.state, State::Waiting, "{legacy_same_second:?}");
    // A ledger that an older build wrote says nothing of how many were counted, and is judged as it was: a later look that says none at work is taken at its word.
    sim.tick(2);
    let legacy_later = request(&store, &world, ask("legacy-later")).unwrap().0;
    assert!(is_started(&legacy_later.state), "{legacy_later:?}");
    // The file keeps the baseline out where there is none, and has it where there is one, so that a build that does not know it reads what it always read.
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(store.file()).unwrap()).unwrap();
    let item = |id: &str| written["items"].as_array().unwrap().iter().find(|item| item["id"] == id).unwrap().clone();
    assert!(item(&first.id).get("counted").is_none(), "{}", item(&first.id));
    assert_eq!(item(&legacy_later.id)["counted"], 0);
}

#[test]
fn a_look_that_is_older_than_the_answer_to_a_start_never_has_that_worker() {
    let (sim, _scratch, _dir, store) = world(1, "handover-snapshot");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    let State::Started { at: started, .. } = state_of(&store, &first.id) else { panic!("{first:?}") };
    // A snapshot that was taken a moment before the answer to the start and is judged after it says none at work, and the worker is in none of what it says: it is counted, whatever the baseline.
    let second = store.change(|ledger, now| ledger.request(ask("second"), None, now, || "dsp-second".to_string())).unwrap().0;
    let allowed = sim.allowed();
    let said = sim.look(None, &Ask { folders: &[], agent: "claude", panes: &[] });
    for legacy in [false, true] {
        if legacy {
            store.change(|ledger, _| Ok(ledger.items.iter_mut().for_each(|item| item.counted = None))).unwrap();
        }
        let looks = Looks { here: Some(said.clone().said_at(started - 5)), ..Looks::default() };
        let took = store.change(|ledger, now| Ok(ledger.reserve(&second, &Inputs { now, allowed: &allowed, looks: &looks, cap: 6, elsewhere: 0 }))).unwrap();
        assert_eq!(took, Reserved::Waits, "legacy {legacy}");
        let item = store.read().unwrap().get(&second).unwrap().clone();
        assert_eq!(item.state, State::Waiting);
        assert!(item.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "legacy {legacy}: {:?}", item.reasons);
    }
}

#[test]
fn the_next_start_goes_to_the_next_computer_and_a_model_is_still_chosen_by_who_offers_it() {
    // This Computer takes one Thread and has one on its way; devbox takes two. What is counted on one Computer is never counted on another, so a start that cannot go to this one goes to the next,
    // and the one that asks for a model goes where the model is offered.
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.limit = Some(1);
        host.agent.as_mut().unwrap().models = Some(vec!["fast".to_string()]);
    });
    sim.with(Some("devbox"), |host| host.limit = Some(2));
    let store = store(&sim, "handover-fallback");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    assert!(matches!(first.state, State::Started { computer: None, .. }), "{first:?}");
    sim.tick(2);
    let second = request(&store, &sim, ask("second")).unwrap().0;
    assert!(matches!(&second.state, State::Started { computer: Some(name), .. } if name == "devbox"), "this Computer has one on its way and takes one: {second:?}");
    let mut deep = ask("deep");
    deep.need.model = Some("deep".to_string());
    deep.order.model = Some("deep".to_string());
    sim.tick(2);
    let third = request(&store, &sim, deep).unwrap().0;
    assert!(matches!(&third.state, State::Started { computer: Some(name), .. } if name == "devbox"), "only devbox offers the model, and has room for one more: {third:?}");
    // Devbox has two on its way and takes two: the next start has nowhere to go, and says it for each Computer.
    sim.tick(2);
    let fourth = request(&store, &sim, ask("fourth")).unwrap().0;
    assert_eq!(fourth.state, State::Waiting, "{fourth:?}");
    assert!(fourth.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "{:?}", fourth.reasons);
    assert!(fourth.reasons.contains(&(Some("devbox".to_string()), Why::OwnerFull { ours: 2, workers: 2 })), "{:?}", fourth.reasons);
    assert_eq!(sim.of(None, |host| host.sent.len()), 1);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 2);
}
