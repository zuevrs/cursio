//! One Manager's request for a place anywhere, followed from the first look to the answer that is lost: Computers that are busy, at another commit, not allowed or that deny access turn it away before
//! anything is sent, the one that fits is sent it once, and an answer that is lost or that comes late never makes a second start. Simulated Computers only: no worker is started anywhere.

use super::super::ACK_WAIT;
use super::super::drive::{Computers, Sent, request, tick};
use super::super::facts::Seen;
use super::super::judge::Why;
use super::super::ledger::{State, Store};
use super::super::real::{Ran, sent_from};
use crate::testkit::dispatch_sim::{FIRST, Sim, Start, ask, hold_a_place, store};

fn state(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

/// Time passes in steps, each with a pass of the driver, as a window's timer or `cursio agent dispatch run` would make them.
fn pass_through(sim: &Sim, store: &Store, steps: &[u64]) {
    for seconds in steps {
        sim.tick(*seconds);
        tick(store, sim).unwrap();
    }
}

#[test]
fn one_request_is_turned_away_by_busy_behind_not_allowed_and_denying_computers_and_is_started_once_where_it_fits() {
    let sim = Sim::new();
    sim.add("busy", 1).add("behind", 1).add("not-allowed", 0).add("denied", 1).add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("busy"), |host| {
        host.working = Some(3);
        host.limit = Some(3);
    });
    sim.with(Some("behind"), |host| host.folders[0].seen = Seen::Repo { first: FIRST.to_string(), head: "older".to_string(), dirty: false });
    sim.with(Some("denied"), |host| {
        host.up = false;
        host.why_down = "devbox: Permission denied (publickey).".to_string();
    });
    sim.with(Some("devbox"), |host| {
        host.up = false;
        host.why_down = "ssh: connect to host devbox port 22: Operation timed out".to_string();
        host.start = Start::LosesAnswer;
    });
    let store = store(&sim, "one-request");
    let (placed, new) = request(&store, &sim, ask("a")).unwrap();
    assert!(new);
    assert_eq!(placed.state, State::Waiting, "all but one of the reasons may pass, so it waits");
    let why = |name: Option<&str>| placed.reasons.iter().find(|(computer, _)| computer.as_deref() == name).map(|(_, why)| why.clone()).expect("a reason for each Computer");
    assert_eq!(why(None), Why::HostFull { working: 1, limit: 1 });
    assert_eq!(why(Some("busy")), Why::HostFull { working: 3, limit: 3 });
    assert!(matches!(why(Some("behind")), Why::Revision { there, .. } if there == "older"));
    assert_eq!(why(Some("not-allowed")), Why::NotAllowed);
    assert!(matches!(why(Some("denied")), Why::Offline { said } if said.contains("Permission denied")));
    assert!(matches!(why(Some("devbox")), Why::Offline { said } if said.contains("timed out")));
    assert_eq!(sim.began(), 0);
    for name in [None, Some("busy"), Some("behind"), Some("not-allowed"), Some("denied"), Some("devbox")] {
        assert!(sim.of(name, |host| host.sent.is_empty()), "{name:?} was sent nothing");
    }

    // The Computer that was down comes back: the work goes there and to no other, and its answer is lost on the way back.
    sim.with(Some("devbox"), |host| host.up = true);
    pass_through(&sim, &store, &[60]);
    let issued = state(&store, &placed.id);
    assert!(matches!(&issued, State::Unknown { computer, .. } if computer.as_deref() == Some("devbox")), "{issued:?}");
    assert_eq!(sim.began(), 1, "it began there; only the answer was lost");

    // However long it is left, and however often the Manager asks for it again with its key, it is begun that once.
    pass_through(&sim, &store, &[ACK_WAIT + 1, 600, 3_600]);
    let (again, new) = request(&store, &sim, ask("a")).unwrap();
    assert!(!new, "the same key is the same assignment");
    assert_eq!(again.id, placed.id);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![placed.id.clone()], "one start, with the key that is the id");
    assert_eq!(sim.began(), 1);
    for name in [None, Some("busy"), Some("behind"), Some("not-allowed"), Some("denied")] {
        assert!(sim.of(name, |host| host.sent.is_empty()), "{name:?} was sent nothing, then or later");
    }
}

#[test]
fn a_start_that_the_computer_refuses_for_want_of_access_is_final_and_is_not_tried_again() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| host.start = Start::Refuses("refused: this Manager may not start agents on devbox".to_string()));
    let store = store(&sim, "denied-at-start");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Refused { why: "refused: this Manager may not start agents on devbox".to_string() });
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 0, "nothing began there, so no place is held");
    pass_through(&sim, &store, &[ACK_WAIT + 1, 3_600]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1, "a refusal is final: it is not tried again");
    assert_eq!(sim.began(), 0);
}

#[test]
fn a_success_that_comes_after_the_start_was_held_for_the_person_changes_nothing_and_sends_nothing_more() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "late-answer");
    let id = hold_a_place(&sim, &store, "a");
    // The program wrote the start down as sent and made it, and is a long while in hearing the answer (the machine slept in between).
    let sending = store.change(|ledger, now| Ok(ledger.mark_sent(&id, now))).unwrap().expect("the place was held");
    let answer = sim.send(&sending);
    assert!(matches!(answer, Sent::Pane(_)), "{answer:?}");
    pass_through(&sim, &store, &[ACK_WAIT + 2]);
    assert!(matches!(state(&store, &id), State::Unknown { .. }), "no answer was written for longer than the wait: it is held for the person");
    store.change(|ledger, now| {
        ledger.result(&id, answer, now);
        Ok(())
    })
    .unwrap();
    assert!(matches!(state(&store, &id), State::Unknown { .. }), "an answer to a start that is no longer waiting for one is dropped");
    // This test once went on to say that a late refusal after this success did not free the place either (a retry could begin a second worker beside the one that runs). A start is made once, so it has one
    // answer: a refusal after a success is none that a Computer gives, and a refusal that is the answer takes the place free (`a_refusal_that_comes_after_...` below). Only the success is left here.
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 1, "it runs there, so it still takes its place");
    pass_through(&sim, &store, &[600, 3_600]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![id.clone()], "one start was sent, and none after the late answer");
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_refusal_that_comes_after_the_start_was_held_for_the_person_ends_it_and_frees_its_place_once() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let said = "refused: pane 7 may not start agents on devbox";
    sim.with(Some("devbox"), |host| host.start = Start::Refuses(said.to_string()));
    let store = store(&sim, "late-refusal");
    let id = hold_a_place(&sim, &store, "a");
    // The program wrote the start down as sent and made it, devbox said no, and the program is a long while in hearing it (the machine slept in between).
    let sending = store.change(|ledger, now| Ok(ledger.mark_sent(&id, now))).unwrap().expect("the place was held");
    let answer = sim.send(&sending);
    assert_eq!(answer, Sent::Refused(said.to_string()));
    pass_through(&sim, &store, &[ACK_WAIT + 2]);
    assert!(matches!(state(&store, &id), State::Unknown { .. }), "no answer was written for longer than the wait: it is held for the person");
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 1, "while it is held it may be running, so it takes its place");
    // The refusal comes, and comes again as when the acknowledgement of the first is lost: nothing began, so the place is free and the work is refused, and the second finds it ended.
    for _ in 0..2 {
        store.change(|ledger, now| {
            ledger.result(&id, answer.clone(), now);
            Ok(())
        })
        .unwrap();
        assert_eq!(state(&store, &id), State::Refused { why: said.to_string() });
        assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 0, "nothing began there, so no place is held");
    }
    pass_through(&sim, &store, &[600, 3_600]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![id.clone()], "one start was sent, and none after the late refusal");
    assert_eq!(sim.began(), 0);
    // The Manager that asks again with its key is told the one answer.
    let (again, new) = request(&store, &sim, ask("a")).unwrap();
    assert!(!new, "the same key is the same assignment");
    assert_eq!(again.state, State::Refused { why: said.to_string() });
}

#[test]
fn a_start_whose_connection_was_denied_while_it_was_made_is_held_for_the_person_and_not_made_again() {
    // The command of the start fell with a fault of its own (2, not the 5 of a refusal), and its words say that the login was denied. Whether anything was begun before it fell is not told by
    // a code, so it is held and never sent a second time, as every start whose answer is not a clean no.
    let denied = Ran::Ended { code: Some(2), out: String::new(), err: "cursio: devbox: Permission denied (publickey).\n".to_string() };
    assert!(matches!(sent_from(denied), Sent::Lost(why) if why.contains("Permission denied")));
    let clean_no = Ran::Ended { code: Some(5), out: String::new(), err: "cursio: refused: pane 7 may not start agents\n".to_string() };
    assert!(matches!(sent_from(clean_no), Sent::Refused(why) if why.contains("may not start agents")), "only the answer that says nothing was started frees the place");
}
