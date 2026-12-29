//! The controller as a host with many threads uses it: agents that ask all at once, a person whose hand comes and goes, and the one yes that many reach for.
//!
//! What each story says holds whichever thread runs first. They count what was done and what was told, and never wait for a moment to pass.

use super::fake::Fake;
use super::rig::Rig;
use super::{Asker, Authority, Caller, Event, Signal, State};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex, mpsc};
use std::time::Duration;

const THREAD: &str = "thread-1";

type Job = Box<dyn FnOnce() + Send>;

fn code(reply: &Value) -> String {
    reply["code"].as_str().unwrap_or("none").to_string()
}

/// Tells the test that a thread is over, whether it ran to its end or fell.
struct Over(mpsc::Sender<()>);

impl Drop for Over {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// Counts a thread out when it is over.
struct Leaving(Arc<AtomicUsize>);

impl Drop for Leaving {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Runs the jobs, each on a thread of its own, and waits for them all: a controller that locks itself up fails here and does not stop the run.
fn together(jobs: Vec<Job>) {
    let (sender, over) = mpsc::channel();
    let count = jobs.len();
    let handles: Vec<_> = jobs
        .into_iter()
        .map(|job| {
            let over = Over(sender.clone());
            std::thread::spawn(move || {
                let _over = over;
                job();
            })
        })
        .collect();
    for _ in 0..count {
        over.recv_timeout(Duration::from_secs(60)).expect("every thread comes to its end: nothing is locked up");
    }
    for handle in handles {
        handle.join().expect("no thread of the story fell");
    }
}

/// What the agents of one story were told, counted.
#[derive(Default)]
struct Told {
    looks: AtomicUsize,
    acts: AtomicUsize,
    refused: Mutex<BTreeSet<String>>,
}

#[test]
fn agents_asking_at_once_and_a_hand_that_comes_and_goes_leave_a_true_account() {
    const ROUNDS: usize = 100;
    let rig = Arc::new(Rig::new());
    rig.needs_approval_for(&["Delete"]);
    let grant = rig.grant_for(THREAD, Authority::Do, 1_200_000);
    let told = Arc::new(Told::default());
    let names = ["Save", "Save", "Delete", "Delete"];
    let agents_left = Arc::new(AtomicUsize::new(names.len()));
    let passes = Arc::new(AtomicUsize::new(0));
    let mut jobs: Vec<Job> = Vec::new();
    for name in names {
        let (rig, grant, told, left) = (rig.clone(), grant.clone(), told.clone(), agents_left.clone());
        jobs.push(Box::new(move || {
            let _leaving = Leaving(left);
            for _ in 0..ROUNDS {
                let seen = rig.look(THREAD, &grant);
                if seen["ok"] == true {
                    told.looks.fetch_add(1, Ordering::SeqCst);
                    let done = rig.click(THREAD, &grant, &seen["frame"], name);
                    if done["ok"] == true {
                        told.acts.fetch_add(1, Ordering::SeqCst);
                    } else {
                        told.refused.locked().insert(code(&done));
                    }
                } else {
                    told.refused.locked().insert(code(&seen));
                }
                // A look a second and a half apart is well within the most that a minute allows.
                rig.wait(1_500);
            }
        }));
    }
    {
        let (rig, passes, left) = (rig.clone(), passes.clone(), agents_left.clone());
        jobs.push(Box::new(move || {
            loop {
                if let Some(asking) = rig.controller.state(THREAD).asking {
                    let _ = rig.controller.approve(THREAD, &asking.id);
                }
                rig.controller.signal(Signal::ManualInput);
                std::thread::yield_now();
                rig.controller.signal(Signal::Resume);
                passes.fetch_add(1, Ordering::SeqCst);
                if left.load(Ordering::SeqCst) == 0 {
                    break;
                }
            }
        }));
    }
    together(jobs);

    let events = rig.told();
    let count = |is: fn(&Event) -> bool| events.iter().filter(|event| is(event)).count();
    let clicks = rig.fake.clicks();
    let worked = count(|event| matches!(event, Event::Worked { .. }));
    assert_eq!(clicks.len(), worked, "what reached the window is what the person was told of");
    assert_eq!(worked, told.acts.load(Ordering::SeqCst), "and what the agents were told was done");
    assert_eq!(count(|event| matches!(event, Event::Looked { .. })), told.looks.load(Ordering::SeqCst));

    let yes = count(|event| matches!(event, Event::Approved { .. }));
    let deletes = clicks.iter().filter(|name| *name == "Delete").count();
    assert!(deletes <= yes, "{deletes} risky clicks on {yes} yeses");

    let turns: Vec<bool> = events
        .iter()
        .filter_map(|event| match event {
            Event::Held { .. } => Some(true),
            Event::Resumed { .. } => Some(false),
            _ => None,
        })
        .collect();
    assert!(turns.iter().enumerate().all(|(at, held)| *held == (at % 2 == 0)), "held and gone on take turns: {turns:?}");
    let passes = passes.load(Ordering::SeqCst);
    assert_eq!((turns.len(), rig.fake.pauses() as usize, rig.fake.resumes() as usize), (passes * 2, passes, passes));

    let refused = told.refused.locked().clone();
    let known = ["stale", "paused", "needs_approval"];
    assert!(refused.iter().all(|code| known.contains(&code.as_str())), "only these were said: {refused:?}");

    let mut from_the_start = State::new(THREAD);
    for event in &events {
        from_the_start.apply(event);
    }
    from_the_start.last = None;
    assert_eq!(rig.controller.state(THREAD), from_the_start, "the strip is what the events said");
}

#[test]
fn one_yes_is_spent_once_however_many_ask_at_once() {
    let rig = Arc::new(Rig::over(Fake::new("Fixture").with_steady_frames()));
    rig.needs_approval_for(&["Delete"]);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval");
    let id = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes");

    let askers = 8;
    let start = Arc::new(Barrier::new(askers));
    let replies = Arc::new(Mutex::new(Vec::new()));
    let jobs: Vec<Job> = (0..askers)
        .map(|_| {
            let (rig, grant, frame, start, replies) = (rig.clone(), grant.clone(), frame.clone(), start.clone(), replies.clone());
            Box::new(move || {
                start.wait();
                let reply = rig.click(THREAD, &grant, &frame, "Delete");
                replies.locked().push(reply);
            }) as Job
        })
        .collect();
    together(jobs);

    let replies = replies.locked().clone();
    assert_eq!(replies.iter().filter(|reply| reply["ok"] == true).count(), 1, "{replies:?}");
    assert!(replies.iter().filter(|reply| reply["ok"] != true).all(|reply| code(reply) == "needs_approval"), "{replies:?}");
    assert_eq!(rig.fake.clicks(), ["Delete"], "the one yes was for one click");
}

#[test]
fn what_one_thread_holds_no_other_reaches_by_any_op_or_claim() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    rig.open("thread-2");
    let touched = rig.fake.seen().len();
    let before = rig.controller.state("thread-1");
    let steps = json!([{ "selector": { "role": "button", "name": "Save" }, "action": "click" }]);
    for op in ["preview", "show", "act", "pause", "stop", "resume", "replay"] {
        for claim in [None, Some("thread-1"), Some("thread-2")] {
            for lease in [Some(grant.lease.as_str()), None] {
                let mut request = json!({
                    "v": 1, "op": op, "window": grant.window, "generation": grant.generation, "frame": frame,
                    "selector": { "role": "button", "name": "Save" }, "action": "click", "recipe": steps,
                });
                if let Some(lease) = lease {
                    request["lease"] = json!(lease);
                }
                if let Some(claim) = claim {
                    request["thread"] = json!(claim);
                }
                for caller in [Caller::Agent, Caller::Bot] {
                    let reply = rig.ask(&Asker::new("thread-2", caller), request.clone());
                    assert_eq!(reply["ok"], false, "{op} as {caller:?} claiming {claim:?} with {lease:?}: {reply}");
                }
            }
        }
    }
    assert_eq!(rig.fake.seen().len(), touched, "the window was asked nothing on the word of a Thread that does not hold it");
    assert!(rig.fake.clicks().is_empty() && rig.fake.shown().is_empty());
    assert_eq!(rig.controller.state("thread-1"), before, "the lease is as it was");
    assert_eq!(rig.click("thread-1", &grant, &frame, "Save")["ok"], true);
}
