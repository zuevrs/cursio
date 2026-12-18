//! Computers that fail in five ways, each simulated on its own (offline, another commit, an agent that cannot run there, a race for the last place, and a Computer that the person took back): what one
//! says never decides what another says, and the work goes to the first that fits and to no other.

use super::super::facts::Seen;
use super::super::drive::{request, tick};
use super::super::judge::Why;
use super::super::ledger::State;
use crate::testkit::dispatch_sim::{FIRST, Sim, ask, store};

fn started_on<'a>(state: &'a State) -> Option<&'a str> {
    match state {
        State::Started { computer, .. } => Some(computer.as_deref().unwrap_or("this computer")),
        _ => None,
    }
}

/// This Computer full, and one Computer of each kind of trouble, allowed in this order.
fn troubled() -> Sim {
    let sim = Sim::new();
    sim.add("offline", 1).add("behind", 1).add("no-agent", 1).add("other-account", 1).add("spent", 1).add("full", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("offline"), |host| {
        host.up = false;
        host.why_down = "ssh: connect to host offline port 22: Connection refused".to_string();
    });
    sim.with(Some("behind"), |host| host.folders[0].seen = Seen::Repo { first: FIRST.to_string(), head: "older".to_string(), dirty: false });
    sim.with(Some("no-agent"), |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("other-account"), |host| host.agent.as_mut().unwrap().account = Some("personal".to_string()));
    sim.with(Some("spent"), |host| host.agent.as_mut().unwrap().spent = true);
    sim.with(Some("full"), |host| {
        host.working = Some(4);
        host.limit = Some(4);
    });
    sim
}

#[test]
fn each_computer_fails_in_its_own_way_and_says_so() {
    let sim = troubled();
    let store = store(&sim, "five-ways");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting, "offline, spent and full may pass, so it waits");
    assert_eq!(sim.began(), 0);
    let why = |name: &str| placed.reasons.iter().find(|(computer, _)| computer.as_deref() == Some(name)).map(|(_, why)| why.clone()).unwrap();
    assert!(matches!(why("offline"), Why::Offline { said } if said.contains("Connection refused")));
    assert!(matches!(why("behind"), Why::Revision { there, .. } if there == "older"));
    assert!(matches!(why("no-agent"), Why::NoAgent { .. }));
    assert!(matches!(why("other-account"), Why::Account { here: None, there: Some(account) } if account == "personal"));
    assert_eq!(why("spent"), Why::Spent);
    assert_eq!(why("full"), Why::HostFull { working: 4, limit: 4 });
    assert!(placed.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })));
}

#[test]
fn mending_one_computer_places_the_work_there_and_leaves_what_the_others_said_alone() {
    let sim = troubled();
    let store = store(&sim, "mend-one");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    sim.with(Some("behind"), |host| host.folders[0].seen = Seen::Repo { first: FIRST.to_string(), head: crate::testkit::dispatch_sim::HEAD.to_string(), dirty: false });
    sim.tick(30);
    tick(&store, &sim).unwrap();
    let now = store.read().unwrap().get(&placed.id).unwrap().state.clone();
    assert_eq!(started_on(&now), Some("behind"), "{now:?}");
    assert_eq!(sim.began(), 1);
    for other in ["offline", "no-agent", "other-account", "spent", "full"] {
        assert_eq!(sim.of(Some(other), |host| host.began.len()), 0, "{other} began nothing");
    }
}

#[test]
fn a_computer_that_is_only_wrong_for_this_work_still_takes_other_work() {
    let sim = troubled();
    let store = store(&sim, "other-work");
    let mut other = ask("b");
    other.need.account = Some("personal".to_string());
    let placed = request(&store, &sim, other).unwrap().0;
    assert_eq!(started_on(&placed.state), Some("other-account"), "{placed:?}");
}

#[test]
fn many_requests_at_once_take_each_place_exactly_once() {
    let sim = Sim::new();
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "race");
    let placed: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|number| {
                let (store, sim) = (&store, &sim);
                scope.spawn(move || request(store, sim, ask(&format!("worker-{number}"))).unwrap().0)
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    let began = placed.iter().filter(|item| matches!(item.state, State::Started { .. })).count();
    assert_eq!(began, 3, "{:?}", placed.iter().map(|item| item.state.clone()).collect::<Vec<_>>());
    assert_eq!(sim.began(), 3);
    let ledger = store.read().unwrap();
    assert_eq!(ledger.ours_on(Some("devbox"), None), 3);
    assert_eq!(ledger.items.iter().filter(|item| item.state == State::Waiting).count(), 5);
    let mut keys: Vec<String> = sim.of(Some("devbox"), |host| host.began.iter().map(|(key, ..)| key.clone()).collect());
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 3, "three different assignments began, none twice");
}

#[test]
fn a_computer_taken_back_while_work_waits_for_it_is_never_sent_to() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "revoked-waiting");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    sim.take_back("devbox");
    sim.with(Some("devbox"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &sim).unwrap();
    assert_eq!(sim.began(), 0);
    let now = store.read().unwrap().get(&placed.id).unwrap().clone();
    assert_eq!(now.state, State::Waiting);
    assert!(now.reasons.iter().all(|(name, _)| name.is_none()), "{:?}: a Computer that is not allowed is not looked at", now.reasons);
}

#[test]
fn a_computer_taken_back_keeps_counting_the_workers_that_are_still_there() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "revoked-counted");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(started_on(&placed.state), Some("devbox"));
    sim.take_back("devbox");
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 1, "taking the Computer back does not make the worker that runs there disappear");
}
