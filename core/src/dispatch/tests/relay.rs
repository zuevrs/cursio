//! A worker that began on another Computer comes back to the Manager that handed it out: what it asks and how it ends are told to the Manager's pane by the Computer that placed the work, over the
//! link that placed it, once each, and only over a link that is confirmed. Nothing is started a second time, and nothing that a pane says is told as the worker's when the pane may be another
//! program's. Computers and the Manager's pane are simulated; nothing here reaches a network or runs an agent.

use super::super::drive::{Ask, Computers, Told, request, tick};
use super::super::facts::{Doing, Standing, Worker};
use super::super::ledger::{Assignment, Order, Request, State, Store};
use super::super::relay::{BIND_WITHIN, CLAIM_STALE, FOLLOW_MOST, NOTICE_MOST, Relay};
use super::super::shown::{self, Watching};
use super::super::words;
use crate::testkit::dispatch_sim::{Sim, ask, order, store as ledger_for};

/// This Computer full and devbox with room: the Manager in pane 7 handed one worker out, and it began there as pane `pane`, at work.
fn begun(name: &str, of: Request) -> (Sim, Store, String, u32) {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = ledger_for(&sim, &format!("relay-{name}"));
    let placed = request(&store, &sim, of).unwrap().0;
    let State::Started { computer: Some(there), pane, .. } = placed.state.clone() else { panic!("{placed:?}") };
    assert_eq!(there, "devbox");
    (sim, store, placed.id, pane)
}

fn follows(name: &str) -> (Sim, Store, String, u32) {
    begun(name, ask("w"))
}

fn item(store: &Store, id: &str) -> Assignment {
    store.read().unwrap().get(id).unwrap().clone()
}

fn relay_of(store: &Store, id: &str) -> Relay {
    item(store, id).relay.expect("a worker on another Computer is followed")
}

/// One beat of the timer: a quarter of a minute goes by, and the steps of a placement go through the ledger.
fn beat(sim: &Sim, store: &Store) {
    sim.tick(15);
    tick(store, sim).unwrap();
}

/// The agent in pane `pane` of devbox says how it stands.
fn says(sim: &Sim, pane: u32, doing: Doing, said: Option<&str>) {
    sim.with(Some("devbox"), |host| host.worker_says(pane, doing, said));
}

/// The lines that the Manager took, each for pane 7.
fn lines(sim: &Sim) -> Vec<String> {
    sim.told()
        .into_iter()
        .map(|(manager, text)| {
            assert_eq!(manager, 7, "only the Manager that handed the work out is told");
            text
        })
        .collect()
}

#[test]
fn a_question_of_a_worker_on_another_computer_comes_back_to_its_manager_once_and_again_when_it_asks_again() {
    let (sim, store, id, pane) = follows("asks");
    assert_eq!(relay_of(&store, &id).bound, None, "nothing is looked at before the first beat");
    beat(&sim, &store);
    assert_eq!(relay_of(&store, &id).bound.map(|bound| bound.server), Some(100), "the first look binds the run of the far session server");
    assert!(lines(&sim).is_empty(), "at work, nothing is wanted of anyone");
    says(&sim, pane, Doing::Asking, Some("Which branch should I use?"));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("[cursio] "), "marked as a report of Cursio, not as a pane's words: {}", told[0]);
    for part in ["devbox", &pane.to_string(), "Which branch should I use?", "--machine devbox"] {
        assert!(told[0].contains(part), "{part}: {}", told[0]);
    }
    assert!(!told[0].contains('\n'), "one line");
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1, "what it still asks is not told again");
    says(&sim, pane, Doing::Working, None);
    beat(&sim, &store);
    says(&sim, pane, Doing::Asking, Some("Which tests?"));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[1].contains("Which tests?"), "{}", told[1]);
    assert!(matches!(item(&store, &id).state, State::Started { .. }), "asking does not free its place");
    let relay = relay_of(&store, &id);
    assert_eq!((relay.told, relay.notice), (2, None));
}

#[test]
fn the_end_of_a_worker_on_another_computer_is_told_once_and_a_second_end_of_the_same_worker_is_told_again() {
    let (sim, store, id, pane) = follows("ends");
    beat(&sim, &store);
    says(&sim, pane, Doing::Finished, Some("Done: the tests pass."));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("Done: the tests pass."), "{}", told[0]);
    assert!(matches!(item(&store, &id).state, State::Over { .. }), "its place is free");
    assert!(item(&store, &id).followed().is_some(), "and it is still followed: the Manager may give it more work");
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1, "an end is told once");
    // The Manager gave it more work, and it ended again between two looks: the count that its server keeps says it is another end.
    says(&sim, pane, Doing::Working, None);
    says(&sim, pane, Doing::Finished, Some("Done again."));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[1].contains("Done again."), "{}", told[1]);
}

#[test]
fn a_notice_that_the_managers_pane_did_not_take_is_handed_over_again_later_and_told_once() {
    let (sim, store, id, pane) = follows("retry");
    beat(&sim, &store);
    sim.tells.lock().unwrap().extend([Told::Refused("it waits for its user".to_string()), Told::Refused("its inbox is full".to_string())]);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert_eq!((sim.handed_over(), lines(&sim).len()), (1, 0), "the first hand-over was not taken");
    let notice = relay_of(&store, &id).notice.expect("it stands until it is taken");
    assert_eq!((notice.tries, notice.claimed), (1, None));
    // The same second: the next try is not due, and nothing is handed over.
    tick(&store, &sim).unwrap();
    assert_eq!(sim.handed_over(), 1);
    for _ in 0..12 {
        beat(&sim, &store);
    }
    assert_eq!((sim.handed_over(), lines(&sim).len()), (3, 1), "refused twice, then taken, and not handed over again after that");
    let relay = relay_of(&store, &id);
    assert_eq!((relay.told, relay.lost, relay.notice), (1, 0, None));
}

#[test]
fn a_notice_that_is_never_taken_is_let_go_of_after_an_hour_and_the_next_one_is_still_told() {
    let (sim, store, id, pane) = follows("never");
    beat(&sim, &store);
    *sim.refuses.lock().unwrap() = Some("it waits for its user".to_string());
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    for _ in 0..NOTICE_MOST / 15 - 10 {
        beat(&sim, &store);
    }
    assert!(relay_of(&store, &id).notice.is_some(), "it is handed over again for as long as the Manager may be away");
    assert!(sim.handed_over() > 50, "{}", sim.handed_over());
    for _ in 0..30 {
        beat(&sim, &store);
    }
    let relay = relay_of(&store, &id);
    assert_eq!((relay.lost, relay.told, relay.notice), (1, 0, None), "it is counted as lost, not as told");
    let handed = sim.handed_over();
    beat(&sim, &store);
    assert_eq!(sim.handed_over(), handed, "and not handed over any more");
    *sim.refuses.lock().unwrap() = None;
    says(&sim, pane, Doing::Working, None);
    beat(&sim, &store);
    says(&sim, pane, Doing::Asking, Some("Which tests?"));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("Which tests?"), "{}", told[0]);
}

#[test]
fn a_claim_that_no_program_answered_is_taken_again_after_a_while_and_not_before() {
    let (sim, store, _id, pane) = follows("stale");
    beat(&sim, &store);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    sim.tick(15);
    // A program decides and claims the notice, and ends before it hands it over.
    let facts = sim.look(Some("devbox"), &Ask { folders: &[], agent: "", panes: &[pane] });
    let claimed = store
        .change(|ledger, now| {
            ledger.relay_decide("devbox", &[pane], &facts, now);
            Ok(ledger.relay_take(now))
        })
        .unwrap();
    assert_eq!(claimed.len(), 1);
    sim.tick(CLAIM_STALE - 5);
    tick(&store, &sim).unwrap();
    assert_eq!(sim.handed_over(), 0, "a claim that is young is another program's to answer");
    sim.tick(10);
    tick(&store, &sim).unwrap();
    assert_eq!(lines(&sim).len(), 1, "taken again, the notice is told");
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1, "and only once");
}

#[test]
fn two_programs_that_see_the_same_end_at_the_same_moment_tell_it_once() {
    let (sim, store, id, pane) = follows("twice");
    beat(&sim, &store);
    says(&sim, pane, Doing::Finished, Some("Done."));
    sim.tick(15);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let _ = tick(&store, &sim);
            });
        }
    });
    assert_eq!(lines(&sim).len(), 1, "{:?}", sim.handed.lock().unwrap());
    assert_eq!(relay_of(&store, &id).told, 1);
}

#[test]
fn a_pane_of_another_run_of_the_far_server_is_not_followed_and_what_it_says_is_not_told() {
    let (sim, store, id, pane) = follows("restarted");
    beat(&sim, &store);
    // The session server there was started again, and its first pane has the same number, even the same process number, and asks a question of its own.
    let pid = sim.of(Some("devbox"), |host| host.workers[0].pid);
    sim.with(Some("devbox"), |host| {
        host.restart_server();
        host.workers.push(Worker { pane, pid, doing: Some(Doing::Asking), serial: 1, said: Some("another program's own question".to_string()), ended: None });
        host.panes = Some(vec![(pane, Standing::AtWork)]);
    });
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!told[0].contains("own question"), "nothing that pane says is told as the worker's: {}", told[0]);
    assert!(matches!(item(&store, &id).state, State::Over { .. }), "a pane that is not known to be the worker's is not known to work");
    assert!(item(&store, &id).followed().is_none());
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1, "it is told once, and nothing more is looked at");
}

#[test]
fn a_server_that_was_started_again_says_nothing_of_a_worker_by_having_no_such_pane() {
    let (sim, store, id, _pane) = follows("restarted-empty");
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.restart_server());
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1, "{:?}", lines(&sim));
    assert!(relay_of(&store, &id).ended.as_deref().is_some_and(|why| why.contains("started again")), "not a pane that is gone, but another run of the server: {:?}", relay_of(&store, &id).ended);
    assert!(matches!(item(&store, &id).state, State::Over { .. }));
}

#[test]
fn another_process_in_the_pane_of_the_same_run_is_not_the_worker_either() {
    let (sim, store, id, pane) = follows("other-process");
    beat(&sim, &store);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    sim.with(Some("devbox"), |host| host.workers[0].pid += 1);
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!told[0].contains("Which branch?"), "{}", told[0]);
    assert!(item(&store, &id).followed().is_none());
}

#[test]
fn nothing_is_followed_over_a_link_that_does_not_say_which_run_of_the_server_answered() {
    let (sim, store, id, pane) = follows("unconfirmed");
    sim.with(Some("devbox"), |host| host.confirmed = false);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert!(lines(&sim).is_empty(), "{:?}", lines(&sim));
    assert_eq!(relay_of(&store, &id).bound, None);
    assert!(item(&store, &id).followed().is_some(), "it is looked at again at the next beat");
    sim.with(Some("devbox"), |host| host.confirmed = true);
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1, "a link that says its run is followed over, and the question is told");
}

#[test]
fn a_first_look_that_comes_too_late_is_no_proof_that_the_pane_is_the_worker_and_says_so_once() {
    let (sim, store, id, pane) = follows("late");
    says(&sim, pane, Doing::Asking, Some("another program's own question"));
    sim.tick(BIND_WITHIN);
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!told[0].contains("own question"), "{}", told[0]);
    assert!(item(&store, &id).followed().is_none());
    for _ in 0..2 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1);
}

#[test]
fn a_pane_that_is_closed_is_told_as_gone_once_and_so_is_one_that_was_gone_at_the_first_look() {
    let (sim, store, id, pane) = follows("closed-pane");
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.worker_goes(pane));
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1, "{:?}", lines(&sim));
    assert!(matches!(item(&store, &id).state, State::Over { .. }));
    assert!(item(&store, &id).followed().is_none());
    for _ in 0..2 {
        beat(&sim, &store);
    }
    assert_eq!(lines(&sim).len(), 1);

    let (sim, store, id, pane) = follows("gone-first");
    sim.with(Some("devbox"), |host| host.worker_goes(pane));
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1, "{:?}", lines(&sim));
    assert_eq!(relay_of(&store, &id).bound, None, "a pane that was not there was never bound");
}

#[test]
fn a_program_that_ended_is_told_with_its_code_and_a_clean_end_only_where_ends_are_wanted() {
    let (sim, store, _id, pane) = follows("code");
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.worker_ends(pane, 0));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("ended with 0"), "{}", told[0]);

    let stuck = || Request { order: Order { notify: Some("stuck".to_string()), ..order("w") }, ..ask("w") };
    let (sim, store, id, pane) = begun("code-stuck-clean", stuck());
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.worker_ends(pane, 0));
    beat(&sim, &store);
    assert!(lines(&sim).is_empty(), "a Manager that wants to be told when it is stuck is not told of a clean end");
    assert!(relay_of(&store, &id).ended.is_some(), "and there is nothing more to follow");

    let (sim, store, _id, pane) = begun("code-stuck-fault", stuck());
    beat(&sim, &store);
    sim.with(Some("devbox"), |host| host.worker_ends(pane, 2));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("ended with 2"), "{}", told[0]);
}

#[test]
fn with_notify_stuck_a_question_and_a_failure_are_told_and_a_finish_is_not() {
    let (sim, store, _id, pane) = begun("stuck", Request { order: Order { notify: Some("stuck".to_string()), ..order("w") }, ..ask("w") });
    beat(&sim, &store);
    says(&sim, pane, Doing::Finished, Some("All done."));
    beat(&sim, &store);
    assert!(lines(&sim).is_empty(), "{:?}", lines(&sim));
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1);
    says(&sim, pane, Doing::Failed, Some("The build broke."));
    beat(&sim, &store);
    let told = lines(&sim);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[1].contains("The build broke."), "{}", told[1]);
}

#[test]
fn work_that_no_manager_asked_for_or_that_wants_no_notice_or_began_here_is_not_followed() {
    let (_sim, store, id, _pane) = begun("nobody", Request { manager: 0, ..ask("w") });
    assert!(item(&store, &id).relay.is_none(), "a person's own command has no Manager to tell");
    let (_sim, store, id, _pane) = begun("off", Request { order: Order { notify: Some("off".to_string()), ..order("w") }, ..ask("w") });
    assert!(item(&store, &id).relay.is_none(), "a Manager that said it wants nothing is told nothing");
    let sim = Sim::new();
    sim.add("devbox", 1);
    let store = ledger_for(&sim, "relay-here");
    let placed = request(&store, &sim, ask("w")).unwrap().0;
    assert!(matches!(placed.state, State::Started { computer: None, .. }), "{placed:?}");
    assert!(placed.relay.is_none(), "a worker that began here wakes its Manager by itself");
}

#[test]
fn a_manager_that_was_closed_is_not_told_and_its_worker_is_followed_no_more() {
    let (sim, store, id, pane) = follows("closed-manager");
    beat(&sim, &store);
    sim.closed.lock().unwrap().push(7);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert_eq!(sim.handed_over(), 0, "nobody is left to tell");
    let relay = relay_of(&store, &id);
    assert!(relay.ended.is_some() && relay.notice.is_none(), "{relay:?}");
}

#[test]
fn a_managers_pane_that_is_gone_or_is_no_agent_ends_the_following_and_is_not_asked_again() {
    let (sim, store, id, pane) = follows("manager-gone");
    beat(&sim, &store);
    sim.tells.lock().unwrap().push_back(Told::Gone("the Manager's pane is gone".to_string()));
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert_eq!(sim.handed_over(), 1);
    let relay = relay_of(&store, &id);
    assert!(relay.ended.is_some() && relay.notice.is_none() && relay.told == 0, "{relay:?}");
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert_eq!(sim.handed_over(), 1);
}

#[test]
fn a_computer_that_cannot_be_reached_tells_nothing_and_the_next_look_tells_what_was_missed() {
    let (sim, store, id, pane) = follows("down");
    beat(&sim, &store);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    sim.with(Some("devbox"), |host| {
        host.up = false;
        host.why_down = "timed out".to_string();
    });
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert!(lines(&sim).is_empty());
    assert!(relay_of(&store, &id).ended.is_none(), "a Computer that does not answer says nothing of its worker");
    sim.with(Some("devbox"), |host| host.up = true);
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1);
}

#[test]
fn a_ledger_written_before_workers_were_followed_is_read_and_its_workers_are_left_alone() {
    let (sim, store, id, pane) = follows("older");
    let mut value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(store.file()).unwrap()).unwrap();
    for item in value["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("relay");
    }
    std::fs::write(store.file(), serde_json::to_string(&value).unwrap()).unwrap();
    assert!(item(&store, &id).relay.is_none(), "an older ledger has no relay, and reads");
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    for _ in 0..3 {
        beat(&sim, &store);
    }
    assert!(lines(&sim).is_empty(), "such a worker is looked for with ps, as before");
    let note = words::elsewhere_note(&item(&store, &id)).unwrap();
    assert!(note.contains("cursio ps --machine devbox"), "{note}");
}

#[test]
fn what_is_followed_is_kept_in_the_ledger_and_another_program_goes_on_from_it() {
    let (sim, store, id, pane) = follows("handed-on");
    beat(&sim, &store);
    sim.tells.lock().unwrap().push_back(Told::Refused("it waits for its user".to_string()));
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 0);
    let other = Store::at(store.file().to_path_buf()).with_clock(sim.clock());
    assert_eq!(item(&other, &id).relay, item(&store, &id).relay, "the binding and what is still to be told are in the file");
    sim.tick(30);
    tick(&other, &sim).unwrap();
    assert_eq!(lines(&sim).len(), 1, "the program that comes after tells what the first could not");
    sim.tick(15);
    tick(&store, &sim).unwrap();
    assert_eq!(lines(&sim).len(), 1, "and the first does not tell it again");
}

#[test]
fn a_worker_is_followed_for_a_day_and_not_longer() {
    let (sim, store, id, pane) = follows("a-day");
    beat(&sim, &store);
    sim.tick(FOLLOW_MOST);
    says(&sim, pane, Doing::Asking, Some("Which branch?"));
    beat(&sim, &store);
    assert!(lines(&sim).is_empty());
    assert!(relay_of(&store, &id).ended.is_some());
    assert!(item(&store, &id).followed().is_none());
}

#[test]
fn the_timer_looks_closely_at_a_worker_at_work_now_and_then_at_one_that_is_over_and_not_at_all_at_one_that_is_not_followed() {
    let (sim, store, id, pane) = follows("watching");
    let looked = shown::look(&store, None);
    assert_eq!(looked.watching, Some(Watching::Active), "no row waits, and a worker on another Computer is at work");
    assert_eq!(shown::look(&store, looked.seen).watching, None, "the file did not change");
    beat(&sim, &store);
    // It ends, and the Manager's pane does not take the notice at first: the notice is still to be handed over.
    sim.tells.lock().unwrap().push_back(Told::Refused("it waits for its user".to_string()));
    says(&sim, pane, Doing::Finished, Some("Done."));
    beat(&sim, &store);
    assert_eq!(shown::look(&store, None).watching, Some(Watching::Active));
    beat(&sim, &store);
    beat(&sim, &store);
    assert_eq!(lines(&sim).len(), 1);
    assert_eq!(shown::look(&store, None).watching, Some(Watching::Idle), "it is over and may be given more work, whose end is told: it is looked at now and then");
    sim.closed.lock().unwrap().push(7);
    beat(&sim, &store);
    assert!(relay_of(&store, &id).ended.is_some());
    assert_eq!(shown::look(&store, None).watching, Some(Watching::Off), "nothing more is followed or to be told");

    let sim = Sim::new();
    sim.add("devbox", 1);
    let here = ledger_for(&sim, "relay-watching-here");
    request(&here, &sim, ask("w")).unwrap();
    assert_eq!(shown::look(&here, None).watching, Some(Watching::Off), "a worker that began here wakes its Manager by itself");
}

#[test]
fn the_note_of_a_followed_worker_does_not_send_its_manager_to_ps_and_one_that_is_not_does() {
    let (_sim, store, id, _pane) = follows("note");
    let note = words::elsewhere_note(&item(&store, &id)).unwrap();
    assert!(note.contains("--machine devbox"), "{note}");
    assert!(!note.contains("cursio ps"), "{note}");
    let (_sim, store, id, _pane) = begun("note-off", Request { order: Order { notify: Some("off".to_string()), ..order("w") }, ..ask("w") });
    let note = words::elsewhere_note(&item(&store, &id)).unwrap();
    assert!(note.contains("cursio ps --machine devbox"), "{note}");
}
