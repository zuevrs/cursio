//! The assembly: what opens it, what the Threads' lives and the person's presses do to the controller, the platform and the agent's adapter, in what order, and what a call of
//! the tool is given.

use super::rig::ALONE;
use super::stand_in::{Handed, Machine, Port};
use super::{Adapter, Authority, Code, Consent, Ended, Event, Live, Pause, PausedBy, Picked, Refusal, Response, Signal, Standing, live, shared, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

const THREAD: &str = "thread-1";

fn policy() -> Arc<dyn Adapter> {
    Arc::new(|_: &Value| Response::yes("allowed").to_value())
}

/// An assembly that is open over the stand-ins. The one controller of the process is this one until it is dropped.
struct Opened {
    live: Arc<Live>,
    machine: Arc<Machine>,
    port: Arc<Port>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        uninstall();
    }
}

fn opened() -> Opened {
    let alone = ALONE.locked();
    uninstall();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    let live = Live::open(Consent::when(true), Some(policy()), machine.clone(), port.clone()).expect("it opens");
    Opened { live, machine, port, _alone: alone }
}

/// The same, with a Thread that a person is at, lent the window for a minute.
fn lent() -> Opened {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    open
}

fn held(open: &Opened) -> Option<Pause> {
    open.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
}

fn lease_of(open: &Opened) -> Option<String> {
    open.live.controller().lease_of(THREAD)
}

fn refusal_of(opened: Result<Arc<Live>, Refusal>) -> (Code, String) {
    match opened {
        Err(refusal) => (refusal.code, refusal.reason),
        Ok(_) => panic!("it was opened, and it should have been refused"),
    }
}

/// What is left of a lease that was lent, once the platform stood as `standing`: how it is held back, and whether it is still lent.
fn after(standing: Standing) -> (Option<Pause>, bool) {
    let open = lent();
    open.machine.stands(standing);
    open.live.poll();
    (held(&open), lease_of(&open).is_some())
}

#[test]
fn nothing_is_built_without_the_persons_switch_or_a_policy() {
    let _alone = ALONE.locked();
    uninstall();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    let (code, why) = refusal_of(Live::open(Consent::when(false), Some(policy()), machine.clone(), port.clone()));
    assert_eq!(code, Code::NotConnected);
    assert!(why.contains("switched"), "{why}");
    let (code, why) = refusal_of(Live::open(Consent::when(true), None, machine.clone(), port.clone()));
    assert_eq!(code, Code::NotConnected);
    assert!(why.contains("policy"), "{why}");
    assert!(shared().is_none() && live().is_none(), "no controller and no assembly stand in the process");
    assert!(port.said().is_empty() && machine.said().is_empty(), "nothing was connected and nothing was asked");
    assert!(Consent::when(false).is_none());
}

#[test]
fn opening_connects_the_door_installs_the_one_controller_and_a_second_is_refused() {
    let open = opened();
    assert_eq!(open.port.said(), ["connect"]);
    let controller = shared().expect("the controller is installed");
    assert!(Arc::ptr_eq(&controller, open.live.controller()));
    assert!(live().is_some_and(|handle| Arc::ptr_eq(&handle, &open.live)), "the assembly is found where the controller is");
    let other = Arc::new(Port::new());
    let (code, _) = refusal_of(Live::open(Consent::when(true), Some(policy()), Arc::new(Machine::new()), other.clone()));
    assert_eq!(code, Code::Busy);
    assert!(other.said().is_empty(), "a second assembly connects nothing");
}

#[test]
fn a_thread_is_open_for_a_lease_and_bound_to_the_adapter_and_the_door_until_it_ends() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({ "agentCapabilities": {} }), true).expect("bound");
    assert!(open.live.offers(THREAD));
    assert!(open.live.controller().is_open(THREAD));
    assert_eq!(open.port.said(), ["connect", "bind thread-1 claude-code person"]);

    open.live.thread_ended(THREAD);
    assert!(!open.live.offers(THREAD));
    assert!(!open.live.controller().is_open(THREAD));
    assert_eq!(open.port.said().last().map(String::as_str), Some("unbind thread-1"));
    let said = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!(said["isError"], true, "{said}");
}

#[test]
fn a_thread_that_begins_again_with_another_agent_does_not_keep_the_lease_of_the_one_that_went() {
    let open = lent();
    open.live.thread_began(THREAD, "codex", &json!({}), true).expect("bound again");
    assert!(lease_of(&open).is_none(), "the person's yes was for the agent that went");
    assert!(open.live.offers(THREAD));
    assert!(open.machine.said().iter().any(|line| line == "disarm"), "the platform let go of the window");
    let said = open.port.said();
    assert_eq!(said[said.len() - 2..], ["unbind thread-1", "bind thread-1 codex person"]);
}

#[test]
fn a_thread_whose_agent_cannot_be_bound_is_not_open() {
    let open = opened();
    *open.port.binds.locked() = Err("no card for that agent".to_string());
    let refusal = open.live.thread_began(THREAD, "unknown", &json!({}), true).expect_err("refused");
    assert_eq!((refusal.code, refusal.reason.as_str()), (Code::Failed, "no card for that agent"));
    assert!(!open.live.offers(THREAD));
    assert!(!open.live.controller().is_open(THREAD));
}

#[test]
fn a_yes_is_a_pick_then_a_lease_then_the_platform_armed_with_the_leases_own_id() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    let grant = open.live.share(THREAD, 7, Authority::Do, 90_000).expect("lent");
    assert_eq!(open.machine.said(), ["pick 7".to_string(), format!("arm {THREAD} {} acts=true seconds=90", grant.lease)]);
    assert_eq!((grant.window.as_str(), grant.generation.as_str()), ("w1", "g1"));
    assert_eq!(lease_of(&open), Some(grant.lease));

    open.live.thread_ended(THREAD);
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound again");
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("lent to look");
    assert!(open.machine.said().last().is_some_and(|line| line.ends_with("acts=false seconds=60")), "{:?}", open.machine.said());
}

#[test]
fn a_platform_that_cannot_be_armed_leaves_no_lease_and_the_next_yes_starts_afresh() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    *open.machine.arms.locked() = Err("accessibility is off".to_string());
    let refusal = open.live.share(THREAD, 7, Authority::Do, 60_000).expect_err("refused");
    assert_eq!((refusal.code, refusal.reason.as_str()), (Code::Failed, "accessibility is off"));
    assert!(lease_of(&open).is_none(), "the lease that was made is taken away again");

    *open.machine.arms.locked() = Ok(());
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("lent now");
    assert!(lease_of(&open).is_some());
}

#[test]
fn a_yes_that_does_not_come_to_be_says_why_it_took_a_lease_away_until_the_next_yes() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    assert_eq!(open.live.refused_yes(), None, "nothing was refused yet");
    // The platform cannot be armed: the lease that was made is taken back, and the words are there before the controller tells that it ended.
    *open.machine.arms.locked() = Err("accessibility is off".to_string());
    // What each end of a lease is told with: the words of a refusal, where there are any at the moment it is told.
    let told = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
    open.live.controller().subscribe({
        let (told, live) = (told.clone(), Arc::downgrade(&open.live));
        move |event| {
            if matches!(event, Event::Ended { why: Ended::Stopped, .. }) {
                told.locked().push(live.upgrade().and_then(|live| live.refused_yes()));
            }
        }
    });
    open.live.share(THREAD, 7, Authority::View, 60_000).expect_err("refused");
    assert_eq!(*told.locked(), [Some("accessibility is off".to_string())], "the end was told with the words that say why");
    assert_eq!(open.live.refused_yes().as_deref(), Some("accessibility is off"));

    *open.machine.arms.locked() = Ok(());
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("lent now");
    assert_eq!(open.live.refused_yes(), None, "the next yes starts afresh");
    // What the person stops later is the person's own stop, and says no word of a refusal.
    open.live.take_back();
    assert_eq!(*told.locked(), [Some("accessibility is off".to_string()), None]);
}

#[test]
fn a_look_that_is_replaced_by_a_yes_that_is_refused_goes_with_the_words_of_the_refusal() {
    let open = lent();
    *open.machine.picks.locked() = Err("the approved window is not on the screen".to_string());
    let refusal = open.live.share(THREAD, 7, Authority::Do, 60_000).expect_err("refused");
    assert_eq!(refusal.reason, "the approved window is not on the screen");
    assert_eq!(open.live.refused_yes().as_deref(), Some("the approved window is not on the screen"));
    assert!(lease_of(&open).is_none(), "nothing is left lent: what stood went with the yes that was to take its place");
}

#[test]
fn a_window_whose_leave_is_taken_back_ends_at_the_poll_and_the_next_yes_is_a_new_one() {
    let open = lent();
    open.live.poll();
    assert!(lease_of(&open).is_some(), "a window that can be read and worked goes on");
    *open.machine.access_lost.locked() = Some("accessibility was taken back".to_string());
    open.live.poll();
    assert!(lease_of(&open).is_none(), "what was said yes to is not carried on");
    assert_eq!(open.live.screen_lost().as_deref(), Some("accessibility was taken back"), "the person is told why");
    let late = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!(late["isError"], true, "an agent that looks after it is refused: {late}");

    // The leave comes back: nothing is lent until the person says yes, and what the person says is a new yes.
    *open.machine.access_lost.locked() = None;
    open.live.poll();
    assert!(lease_of(&open).is_none(), "nothing comes back by itself");
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("a new yes");
    assert!(lease_of(&open).is_some());
    assert_eq!(open.live.screen_lost(), None, "the next yes starts afresh");
}

#[test]
fn a_window_that_cannot_be_picked_or_is_cursios_own_is_not_lent_and_nothing_is_armed() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    *open.machine.picks.locked() = Err("no such window".to_string());
    let refusal = open.live.share(THREAD, 9, Authority::Do, 60_000).expect_err("refused");
    assert_eq!((refusal.code, refusal.reason.as_str()), (Code::Failed, "no such window"));

    let own = Picked { window: "w5".to_string(), generation: "g1".to_string(), app: "Cursio".to_string(), title: "Cursio".to_string() };
    *open.machine.picks.locked() = Ok(own);
    let refusal = open.live.share(THREAD, 5, Authority::Do, 60_000).expect_err("refused");
    assert_eq!(refusal.code, Code::OwnWindow);
    assert!(lease_of(&open).is_none());
    assert!(open.machine.said().iter().all(|line| !line.starts_with("arm")), "{:?}", open.machine.said());
}

#[test]
fn a_yes_for_another_thread_while_one_holds_the_screen_binds_no_window() {
    let open = lent();
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("bound");
    let before = open.machine.said();
    let refusal = open.live.share("thread-2", 9, Authority::Do, 60_000).expect_err("refused");
    assert_eq!(refusal.code, Code::Busy);
    assert_eq!(open.machine.said(), before, "the window that the first Thread works was not disturbed");
    assert!(lease_of(&open).is_some());
}

#[test]
fn a_second_yes_of_the_same_thread_takes_the_place_of_the_first_and_the_platform_lets_go_first() {
    let open = lent();
    let first = lease_of(&open).expect("lent");
    let told = Arc::new(Mutex::new(Vec::<Event>::new()));
    open.live.controller().subscribe({
        let told = told.clone();
        move |event| told.locked().push(event.clone())
    });
    let before = open.machine.said().len();
    let grant = open.live.share(THREAD, 9, Authority::View, 60_000).expect("lent again");
    assert_ne!(grant.lease, first);
    assert_eq!(lease_of(&open), Some(grant.lease));
    let said = open.machine.said()[before..].to_vec();
    let position = |word: &str| said.iter().position(|line| line.starts_with(word)).unwrap_or_else(|| panic!("no {word} in {said:?}"));
    assert!(position("disarm") < position("pick 9"), "{said:?}");
    assert!(position("pick 9") < position("arm "), "{said:?}");
    let told = told.locked().clone();
    assert!(matches!(told.as_slice(), [Event::Ended { why: Ended::Replaced, .. }, Event::Lent { .. }]), "{told:?}");
}

#[test]
fn a_second_yes_that_does_not_come_to_be_leaves_nothing_lent() {
    let open = lent();
    *open.machine.picks.locked() = Err("no such window".to_string());
    let refusal = open.live.share(THREAD, 9, Authority::Do, 60_000).expect_err("refused");
    assert_eq!((refusal.code, refusal.reason.as_str()), (Code::Failed, "no such window"));
    assert!(lease_of(&open).is_none(), "the platform let go of the first window, so the first lease is over");
    assert!(open.machine.said().iter().any(|line| line == "disarm"));
}

#[test]
fn what_the_platform_says_of_the_lease_goes_into_the_controller() {
    assert_eq!(after(Standing::Running), (None, true), "a lease that runs is not held");
    assert_eq!(after(Standing::Paused(PausedBy::Asked)), (Some(Pause::Person), true), "a pause asked of the platform, which the controller does not hold, is held as the person's own");
    assert_eq!(after(Standing::Paused(PausedBy::Manual)), (Some(Pause::Manual), true));
    assert_eq!(after(Standing::Paused(PausedBy::Focus)), (Some(Pause::Focus), true));
    assert_eq!(after(Standing::Revoked), (None, false), "the platform let go, so the lease is over");
    assert_eq!(after(Standing::Idle), (None, false), "the platform has nothing armed, so the lease is over");
    assert_eq!(after(Standing::Escaped), (None, false), "the platform counted two Escapes and let go, so the lease is over");
}

#[test]
fn a_lease_the_platform_says_escape_took_back_ends_as_a_double_escape_and_every_other_one_it_let_go_of_as_a_stop() {
    for (standing, ended_as) in [(Standing::Escaped, "Escape"), (Standing::Revoked, "Stopped"), (Standing::Idle, "Stopped")] {
        let open = lent();
        let told = Arc::new(Mutex::new(Vec::<Event>::new()));
        open.live.controller().subscribe({
            let told = told.clone();
            move |event| told.locked().push(event.clone())
        });
        open.machine.stands(standing);
        open.live.poll();
        open.live.poll();
        let ends: Vec<String> = told.locked().iter().filter_map(|event| if let Event::Ended { why, .. } = event { Some(format!("{why:?}")) } else { None }).collect();
        assert_eq!(ends, [ended_as], "{standing:?}: told once, as what it was");
        assert!(lease_of(&open).is_none(), "{standing:?}");
        assert!(open.machine.said().iter().any(|line| line == "call stop"), "{standing:?}: the platform was told to drop what it had queued: {:?}", open.machine.said());
    }
}

/// What the controller says of the lease, in order: what the strip is told by.
fn heard(open: &Opened) -> Arc<Mutex<Vec<Event>>> {
    let told = Arc::new(Mutex::new(Vec::<Event>::new()));
    let into = told.clone();
    open.live.controller().subscribe(move |event| into.locked().push(event.clone()));
    told
}

fn held_back_in(told: &Mutex<Vec<Event>>) -> usize {
    told.locked().iter().filter(|event| matches!(event, Event::Held { .. })).count()
}

#[test]
fn the_controllers_own_pause_is_held_once_and_what_the_platform_says_of_it_is_no_news() {
    let open = lent();
    let told = heard(&open);
    open.live.hold(THREAD);
    open.machine.stands(Standing::Paused(PausedBy::Asked));
    for _ in 0..3 {
        open.live.poll();
    }
    assert_eq!(held(&open), Some(Pause::Person));
    assert_eq!(held_back_in(&told), 1, "{:?}", told.locked());
    let said = open.machine.said();
    assert_eq!(said.iter().filter(|line| line.as_str() == "call pause").count(), 1, "the platform is asked to pause once: {said:?}");
}

#[test]
fn a_pause_that_comes_to_the_platform_after_the_lease_was_made_is_held_by_the_controller_when_it_is_seen_and_one_go_on_lets_both_go() {
    let open = lent();
    let told = heard(&open);
    // The pause was asked of the lease that this one took the place of; the platform holds the new lease for it, and the controller lets its own run until it is told.
    open.machine.stands(Standing::Paused(PausedBy::Asked));
    assert_eq!(held(&open), None);
    open.live.poll();
    assert_eq!(held(&open), Some(Pause::Person));
    open.live.poll();
    assert_eq!(held_back_in(&told), 1, "it is told as held back once: {:?}", told.locked());

    // Nothing goes on by itself: the platform's word that it runs does not let the controller's lease go, and only the person's go on does.
    open.machine.stands(Standing::Running);
    open.live.poll();
    assert_eq!(held(&open), Some(Pause::Person), "a platform that runs does not let the controller's hold go");
    open.machine.stands(Standing::Paused(PausedBy::Asked));
    open.live.go_on(THREAD).expect("the person's go on");
    assert_eq!(held(&open), None);
    let said = open.machine.said();
    let allowed = said.iter().position(|line| line == "allow_resume").expect("the platform was let go on");
    let resumed = said.iter().position(|line| line == "call resume").expect("the platform was asked to resume");
    assert!(allowed < resumed, "{said:?}");
    assert!(!told.locked().iter().any(|event| matches!(event, Event::Ended { .. })), "{:?}", told.locked());
    assert!(matches!(told.locked().last(), Some(Event::Resumed { .. })), "{:?}", told.locked());

    // A platform that let go with the person's go on is not taken for one that holds: the controller looks first,
    // and the person's go on is not undone by what is seen of the platform after it.
    open.machine.stands(Standing::Running);
    open.live.poll();
    assert_eq!(held(&open), None);
    assert_eq!(held_back_in(&told), 1, "{:?}", told.locked());
}

#[test]
fn a_pause_that_the_platform_holds_for_a_lease_that_is_over_or_for_nothing_lent_is_nobodys() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    open.machine.stands(Standing::Paused(PausedBy::Asked));
    open.live.poll();
    assert!(open.machine.said().iter().all(|line| line != "call pause"), "nothing was lent: {:?}", open.machine.said());

    open.machine.stands(Standing::Running);
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("lent");
    open.live.take_back();
    open.machine.stands(Standing::Paused(PausedBy::Asked));
    open.live.poll();
    assert_eq!(lease_of(&open), None, "a pause does not make a lease");
    assert!(open.machine.said().iter().all(|line| line != "call pause"), "the lease was over: {:?}", open.machine.said());
}

#[test]
fn a_pause_that_came_to_the_platform_while_a_yes_was_being_made_holds_the_new_lease_in_the_controller_from_the_start() {
    let open = lent();
    let told = heard(&open);
    let machine = Arc::downgrade(&open.machine);
    // The pause came between the pick and the platform being armed, and was asked of the lease that the new one takes the place of:
    // the platform holds the lease that it arms for it from the start.
    *open.machine.during_arm.locked() = Some(Arc::new(move || {
        if let Some(machine) = machine.upgrade() {
            machine.stands(Standing::Paused(PausedBy::Asked));
        }
    }));
    let grant = open.live.share(THREAD, 9, Authority::Do, 60_000).expect("lent again");
    assert_eq!(lease_of(&open), Some(grant.lease));
    assert_eq!(held(&open), Some(Pause::Person), "the new lease is held back from the start, as the platform holds it");
    let words: Vec<String> = told.locked().iter().map(|event| format!("{event:?}")).collect();
    let kinds: Vec<&str> = words.iter().map(|word| word.split([' ', '{']).next().unwrap_or("")).collect();
    assert_eq!(kinds, ["Ended", "Lent", "Held"], "the strip is told of the lease, and then of its being held back: {words:?}");
    assert!(open.machine.said().iter().any(|line| line == "call pause"), "the platform is told too: {:?}", open.machine.said());

    // One go on lets it go, through the platform first, and the controller's lease works again.
    *open.machine.during_arm.locked() = None;
    open.live.go_on(THREAD).expect("the person's go on");
    assert_eq!(held(&open), None);
}

#[test]
fn a_yes_whose_platform_runs_is_not_held_back_by_being_made_and_a_second_yes_is_not_held_for_the_first_ones_pause() {
    let open = lent();
    open.live.hold(THREAD);
    assert_eq!(held(&open), Some(Pause::Person));
    // The pause was the first lease's, before the pick. The platform lets the new lease run, and so does the controller.
    open.machine.stands(Standing::Running);
    open.live.share(THREAD, 9, Authority::Do, 60_000).expect("lent again");
    assert_eq!(held(&open), None, "a new yes is a lease that goes");
    open.live.poll();
    assert_eq!(held(&open), None);
}

#[test]
fn a_look_at_the_platform_while_a_yes_is_being_made_does_not_end_the_lease_that_is_not_armed_yet() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    open.machine.stands(Standing::Idle);
    let live = Arc::downgrade(&open.live);
    *open.machine.during_arm.locked() = Some(Arc::new(move || {
        if let Some(live) = live.upgrade() {
            live.poll();
        }
    }));
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("lent");
    assert!(lease_of(&open).is_some(), "the platform was not armed yet, which is not the same as having let go");
}

#[test]
fn going_on_lets_one_resume_through_the_platform_before_the_controller_asks_for_it() {
    let open = lent();
    assert!(open.live.controller().signal(Signal::ManualInput));
    assert_eq!(held(&open), Some(Pause::Manual));
    open.live.go_on(THREAD).expect("the lease goes on");
    assert_eq!(held(&open), None);
    let said = open.machine.said();
    let allowed = said.iter().position(|line| line == "allow_resume").expect("allowed");
    let resumed = said.iter().position(|line| line == "call resume").expect("resumed");
    assert!(allowed < resumed, "{said:?}");
}

#[test]
fn a_go_on_for_a_lease_that_is_not_held_back_lets_the_platform_allow_nothing() {
    let open = lent();
    let _ = open.live.go_on(THREAD);
    assert!(open.machine.said().iter().all(|line| line != "allow_resume"), "{:?}", open.machine.said());
    assert_eq!(held(&open), None);
}

#[test]
fn taking_back_lets_the_platform_go_at_once_and_ends_the_lease() {
    let open = lent();
    open.live.take_back();
    assert!(lease_of(&open).is_none());
    let said = open.machine.said();
    let revoked = said.iter().position(|line| line == "revoke").expect("revoked");
    let stopped = said.iter().position(|line| line == "call stop").expect("told to stop");
    assert!(revoked < stopped, "{said:?}");
}

#[test]
fn a_thread_that_ends_while_it_holds_the_lease_takes_the_platform_with_it_and_another_threads_stays() {
    let open = lent();
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("bound");
    open.live.thread_ended("thread-2");
    assert!(lease_of(&open).is_some(), "a Thread that held nothing does not end another's lease");
    assert!(open.machine.said().iter().all(|line| line != "disarm"));

    open.live.thread_ended(THREAD);
    assert!(lease_of(&open).is_none());
    assert!(open.machine.said().iter().any(|line| line == "disarm"));
}

#[test]
fn a_call_of_the_tool_is_given_the_leases_own_facts_and_a_thread_with_no_lease_is_told_so() {
    let open = opened();
    open.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    assert_eq!(open.live.tool(THREAD).expect("offered")["name"], "screen_attended");
    assert!(open.live.tool("thread-9").is_none(), "a Thread that was not bound is not shown the tool");

    let said = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!(said["isError"], true, "{said}");
    assert!(said["content"][0]["text"].as_str().is_some_and(|text| text.contains("no_lease")), "{said}");
    assert!(open.port.handed.locked().is_empty(), "the adapter was not asked for a Thread that holds no window");

    let grant = open.live.share(THREAD, 7, Authority::Do, 60_000).expect("lent");
    open.live.call(THREAD, &json!({ "op": "preview" }));
    let handed = Handed { thread: THREAD.to_string(), lease: grant.lease, window: Some("w1".to_string()), generation: "g1".to_string() };
    assert_eq!(open.port.handed.locked().clone(), [handed]);

    let unbound = open.live.call("thread-9", &json!({ "op": "preview" }));
    assert_eq!(unbound["isError"], true, "{unbound}");
    assert_eq!(open.port.handed.locked().len(), 1, "a Thread that was not bound is not offered the tool");
}

#[test]
fn an_agent_looks_and_presses_through_the_tool_down_to_the_platform_and_back() {
    let open = lent();
    let looked = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!(looked["isError"], false, "{looked}");
    let tree: Value = serde_json::from_str(looked["content"][0]["text"].as_str().expect("text")).expect("the answer is JSON");
    assert_eq!(tree["tree"]["root"]["children"][0]["name"], "Save");
    let frame = tree["tree"]["frame"].clone();

    let pressed = open.live.call(THREAD, &json!({ "op": "act", "frame": frame, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert_eq!(pressed["isError"], false, "{pressed}");
    let asked = open.machine.asked.locked().clone();
    let act = asked.iter().rev().find(|request| request["op"] == "act").expect("the platform was asked to press");
    assert_eq!((act["selector"].clone(), act["action"].clone()), (json!({ "ref": 2 }), json!("press")));

    // The person takes it back: the agent that asks again is told the window is not its any more.
    open.live.take_back();
    let after = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!(after["isError"], true, "{after}");
}

#[test]
fn the_persons_pause_holds_the_lease_as_theirs_and_the_agents_own_is_another_word() {
    let open = lent();
    open.live.hold(THREAD);
    assert_eq!(held(&open), Some(Pause::Person));
    assert!(open.machine.asked.locked().iter().any(|request| request["op"] == "pause"), "the platform was told to hold");

    open.live.go_on(THREAD).expect("the person lets it go on");
    assert_eq!(held(&open), None);

    // An agent that holds itself back is held as the agent's own, and does not let itself go on.
    let said = open.live.call(THREAD, &json!({ "op": "pause" }));
    assert_eq!(said["isError"], false, "{said}");
    assert_eq!(held(&open), Some(Pause::Agent));
}

#[test]
fn turning_the_switch_off_takes_back_what_was_lent_lets_every_thread_go_and_closes_every_door() {
    let open = lent();
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("a second Thread is bound");
    open.live.close();

    assert!(lease_of(&open).is_none(), "nothing is lent");
    assert!(!open.live.offers(THREAD) && !open.live.offers("thread-2"), "no Thread is offered the tool");
    assert!(open.live.tool(THREAD).is_none());
    assert!(live().is_none() && shared().is_none(), "nothing of it stands in the process");
    let said = open.machine.said();
    assert!(said.iter().any(|line| line == "revoke") && said.iter().any(|line| line == "disarm"), "{said:?}");

    // What was kept by the assembly that was closed lends and binds nothing, and the door of the process is shut.
    let refusal = open.live.share(THREAD, 7, Authority::View, 60_000).expect_err("a closed assembly lends nothing");
    assert_eq!(refusal.code, Code::NotConnected);
    assert!(open.live.thread_began(THREAD, "claude-code", &json!({}), true).is_err());
    assert!(open.live.go_on(THREAD).is_err());
    let asker = super::Asker::new(THREAD, super::Caller::Agent);
    let door = super::door(&asker, &json!({ "v": 1, "op": "preview" }));
    assert_eq!(door["ok"], false, "{door}");
    open.live.close();
}

#[test]
fn a_switch_that_is_turned_on_again_makes_a_new_assembly_that_lends_again() {
    let open = lent();
    open.live.close();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    let again = Live::open(Consent::when(true), Some(policy()), machine, port).expect("it opens again");
    again.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
    again.share(THREAD, 7, Authority::View, 60_000).expect("lent again");
    assert!(again.controller().lease_of(THREAD).is_some());
    assert!(!again.is_closed() && open.live.is_closed());
}
