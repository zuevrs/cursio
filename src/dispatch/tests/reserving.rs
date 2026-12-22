//! Choosing a Computer and holding its place: this Computer first and then each that the person allowed in the order of the file, the first that fits; a place taken by one request is not
//! taken by another; the person's cap on each Computer and the cap on a Manager's workers are both kept; and asking again with the key finds the assignment and never makes a second.

use super::super::drive::{request, tick};
use super::super::judge::Why;
use super::super::ledger::{Fault, Request, State, id_from};
use crate::testkit::dispatch_sim::{Sim, ask, need, order, store};

fn started_on(state: &State) -> Option<(Option<&str>, u32)> {
    match state {
        State::Started { computer, pane, .. } => Some((computer.as_deref(), *pane)),
        _ => None,
    }
}

#[test]
fn work_goes_to_this_computer_first_when_it_fits() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    let store = store(&sim, "here-first");
    let (placed, new) = request(&store, &sim, ask("a")).unwrap();
    assert!(new);
    assert_eq!(started_on(&placed.state).map(|(computer, _)| computer), Some(None));
    assert_eq!(sim.of(None, |host| host.began.len()), 1);
    assert_eq!(sim.of(Some("devbox"), |host| host.began.len()), 0);
}

#[test]
fn work_goes_to_the_first_allowed_computer_that_fits_in_the_order_of_the_file() {
    let sim = Sim::new();
    sim.add("first", 2).add("second", 2).add("third", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("first"), |host| host.up = false);
    sim.with(Some("second"), |host| host.agent.as_mut().unwrap().found = false);
    let store = store(&sim, "order");
    let (placed, _) = request(&store, &sim, ask("a")).unwrap();
    assert_eq!(started_on(&placed.state).map(|(computer, _)| computer), Some(Some("third")), "{placed:?}");
    assert_eq!(sim.began(), 1);
}

#[test]
fn the_folder_that_the_start_gets_is_the_computers_own_and_not_the_managers() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "folder");
    request(&store, &sim, ask("a")).unwrap();
    let (_, _, _, folder) = sim.of(Some("devbox"), |host| host.began[0].clone());
    assert_eq!(folder.as_deref(), Some("/work/app"), "the folder on devbox, not /home/me/app, which is the Manager's");
}

#[test]
fn a_place_taken_by_one_request_is_not_taken_by_the_next() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "one-place");
    let (first, _) = request(&store, &sim, ask("a")).unwrap();
    let (second, _) = request(&store, &sim, ask("b")).unwrap();
    assert!(started_on(&first.state).is_some());
    assert_eq!(second.state, State::Waiting);
    assert!(second.reasons.contains(&(Some("devbox".to_string()), Why::OwnerFull { ours: 1, workers: 1 })), "{:?}", second.reasons);
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_manager_is_held_to_its_own_cap_across_every_computer() {
    let sim = Sim::new();
    sim.add("devbox", 5);
    *sim.cap.lock().unwrap() = 2;
    let store = store(&sim, "manager-cap");
    let one = request(&store, &sim, ask("a")).unwrap().0;
    let two = request(&store, &sim, ask("b")).unwrap().0;
    let three = request(&store, &sim, ask("c")).unwrap().0;
    assert!(started_on(&one.state).is_some() && started_on(&two.state).is_some());
    assert_eq!(three.state, State::Waiting);
    assert!(three.reasons.iter().all(|(_, why)| *why == Why::ManagerFull { at_work: 2, cap: 2 }), "{:?}", three.reasons);
    // Another Manager has its own count.
    let other = request(&store, &sim, Request { manager: 8, ..ask("d") }).unwrap().0;
    assert!(started_on(&other.state).is_some());
}

#[test]
fn the_workers_of_a_manager_that_were_started_the_usual_way_count_against_its_cap() {
    let sim = Sim::new();
    sim.add("devbox", 5);
    *sim.cap.lock().unwrap() = 2;
    *sim.elsewhere.lock().unwrap() = 2;
    let store = store(&sim, "elsewhere");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    assert_eq!(sim.began(), 0);
}

#[test]
fn a_cap_that_was_lowered_while_work_waits_holds_it_back_when_a_place_frees_and_a_raised_one_lets_it_go_once() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    // One worker of the Manager is at work that was started the usual way, and every Computer is at its limit of Threads: the work waits.
    *sim.elsewhere.lock().unwrap() = 1;
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let store = store(&sim, "cap-lowered");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    // While it waits the person lowers the cap to the one worker that the Manager has, and devbox has room: the cap is read again when the place frees, and holds the work back everywhere.
    *sim.cap.lock().unwrap() = 1;
    sim.with(Some("devbox"), |host| {
        host.working = Some(0);
        host.limit = Some(0);
    });
    sim.tick(60);
    tick(&store, &sim).unwrap();
    let held = store.read().unwrap().get(&placed.id).unwrap().clone();
    assert_eq!(held.state, State::Waiting, "{held:?}");
    assert_eq!(held.reasons.len(), 2, "{:?}", held.reasons);
    assert!(held.reasons.iter().all(|(_, why)| *why == Why::ManagerFull { at_work: 1, cap: 1 }), "{:?}", held.reasons);
    assert_eq!(sim.began(), 0, "nothing is sent past a cap that is lower than what the Manager has at work");
    assert!(sim.of(Some("devbox"), |host| host.sent.is_empty()));
    // Raised again, the same work begins on devbox, once, however many passes go by.
    *sim.cap.lock().unwrap() = 2;
    for _ in 0..3 {
        sim.tick(600);
        tick(&store, &sim).unwrap();
    }
    let after = store.read().unwrap().get(&placed.id).unwrap().state.clone();
    assert_eq!(started_on(&after).map(|(computer, _)| computer), Some(Some("devbox")), "{after:?}");
    assert_eq!((sim.began(), sim.of(Some("devbox"), |host| host.sent.clone())), (1, vec![placed.id.clone()]));
}

#[test]
fn a_second_look_is_not_asked_of_what_was_said_a_moment_ago() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "looks");
    request(&store, &sim, ask("a")).unwrap();
    assert_eq!(sim.of(Some("devbox"), |host| host.looked), 1, "the look that chose it is the look that sends it, while it is a moment old");
}

#[test]
fn asking_again_with_the_same_key_finds_the_assignment_and_begins_nothing_more() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    let store = store(&sim, "same-key");
    let (first, new_first) = request(&store, &sim, ask("review")).unwrap();
    let (again, new_again) = request(&store, &sim, ask("review")).unwrap();
    assert!(new_first && !new_again);
    assert_eq!(first.id, again.id);
    assert_eq!(first.state, again.state);
    assert_eq!(sim.began(), 1);
}

#[test]
fn the_same_key_for_another_command_is_refused_and_names_the_first() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    let store = store(&sim, "other-command");
    let (first, _) = request(&store, &sim, ask("review")).unwrap();
    let mut other = ask("review");
    other.order.words = vec!["codex".to_string()];
    assert_eq!(request(&store, &sim, other).unwrap_err(), Fault::KeyUsed(first.id));
    assert_eq!(sim.began(), 1);
}

#[test]
fn the_id_of_a_keyed_assignment_is_made_from_the_key_so_a_lost_file_finds_the_same_one() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    let (a, b) = (store(&sim, "lost-a"), store(&sim, "lost-b"));
    let first = request(&a, &sim, ask("review")).unwrap().0;
    assert_eq!(first.id, id_from(7, "review"));
    // The file is gone. The same key asks again, in a ledger that knows nothing: the id is the same, and the Computer, which remembers the key, hands back the pane it began.
    let again = request(&b, &sim, ask("review")).unwrap().0;
    assert_eq!(again.id, first.id);
    assert_eq!(started_on(&again.state), started_on(&first.state));
    assert_eq!(sim.began(), 1, "one start began, and the second ask was answered with its pane");
    assert_ne!(id_from(7, "review"), id_from(8, "review"), "another Manager's key is another assignment");
}

#[test]
fn with_no_computer_allowed_anywhere_has_nothing_to_choose_from() {
    let sim = Sim::new();
    let store = store(&sim, "none-allowed");
    assert_eq!(request(&store, &sim, ask("a")).unwrap_err(), Fault::NoneAllowed);
    assert_eq!(sim.began(), 0);
    assert!(store.read().unwrap().items.is_empty(), "nothing is written down for work that has nowhere to go");
}

#[test]
fn work_that_no_computer_can_ever_take_is_refused_at_once_with_every_reason() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("devbox"), |host| host.folders[0].seen = super::super::facts::Seen::Repo { first: crate::testkit::dispatch_sim::FIRST.to_string(), head: "other".to_string(), dirty: false });
    let store = store(&sim, "refused");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    let State::Refused { why } = &placed.state else { panic!("{placed:?}") };
    assert!(why.contains("this computer") && why.contains("devbox"), "{why}");
    assert_eq!(sim.began(), 0);
}

#[test]
fn work_that_may_fit_later_waits_and_says_what_it_waits_for() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(2);
        host.limit = Some(2);
    });
    sim.with(Some("devbox"), |host| host.up = false);
    let store = store(&sim, "waits");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    assert_eq!(placed.reasons.len(), 2);
    assert!(placed.reasons.contains(&(None, Why::HostFull { working: 2, limit: 2 })));
    assert!(placed.reasons.iter().any(|(name, why)| name.as_deref() == Some("devbox") && matches!(why, Why::Offline { .. })));
}

#[test]
fn a_prompt_longer_than_an_assignment_keeps_is_refused_and_never_cut() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    let store = store(&sim, "long");
    let mut long = ask("a");
    long.order.prompt = Some("x".repeat(super::super::ledger::MOST_PROMPT + 1));
    assert_eq!(request(&store, &sim, long).unwrap_err(), Fault::TooLong);
    let _ = need();
    let _ = order("x");
}
