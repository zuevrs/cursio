//! A yes that takes the place of the one before it, with a hand of the person's landing while it is made: what the old lease, the new one, the host's strip and the door each say,
//! and what must not pass from the old to the new.
//!
//! What the person lends again is a new lease with its own yes. A hold that comes after the window was picked is for the lease that is being made, and holds it from the start: the
//! door counts the holds since the pick and holds the lease it arms, and the host has to hold it as well, since the hold that came between the pick and the lease was told to the
//! old lease, which the new one then replaced. A hold that came before the pick was the old lease's: the yes that follows it is the person's own, and what the old lease was given
//! (a go on that was said and not used, a yes for one press, a look, a frame, the time that was left) goes nowhere. A pause that comes to the door after the new lease was made
//! holds the lease that is armed, for the door refuses no pause; the host holds its lease too, as the person's own, when it next looks at the door.
//! Nothing here goes on by itself: a lease that was held back is let go of by the person's own go on, and by nothing else.
//!
//! What this does not hold is that anything on Windows tells the host of a hand (`attended_win` is test-only: see `pause_tests`).

use super::super::fake_tests::mail_tree;
use super::pause_tests::{
    HANDS, Hand, Walk, adapter_states, asks_before_delete, assert_held_together, done_in_the_world, goes_on_and_works, judge, looks_and_presses, standing_of, the_agent_works,
    the_person_lends_and_the_agent_works, walked, with_the_lease_lent,
};
use super::seams::{Cut, Pass};
use super::*;
use crate::screen::attended::{Event, Signal};

// ---- the replacements -------------------------------------------------------------------------------------------------------------

/// What the agent did with the lease before the person lends again: it looked, and pointed at the Save button.
fn the_agent_has_looked_and_pointed(session: &Session) {
    looked(session);
    assert!(is_ok(&by_ref(session, "show", 2)));
}

/// The lease lent, looked through and pointed through.
fn with_the_lease_looked_through() -> Session {
    let session = lent(Authority::Do);
    the_agent_has_looked_and_pointed(&session);
    session
}

/// The same, and the program of the window is started again: what stands where the window stood is another window, of the same name.
fn with_the_program_started_again() -> Session {
    let session = with_the_lease_looked_through();
    session.world.fake(|fake| fake.program_mut(2000).started += 1);
    session
}

/// Two windows of one name, the first lent, looked through and pointed through.
fn with_two_windows_of_one_name() -> Session {
    let world = World::new();
    world.fake(|fake| {
        fake.window_mut(OTHER).title = "Notes".into();
        fake.trees.insert(OTHER, Ok(mail_tree()));
    });
    let session = opened(world);
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("the person's yes is taken");
    the_agent_has_looked_and_pointed(&session);
    // The person goes to the other window, which is the one that they lend next.
    session.world.fake(|fake| fake.raise(OTHER));
    session
}

fn the_person_lends_the_other_window_and_the_agent_works(session: &Session) {
    let _ = session.live.share(THREAD, OTHER as u32, Authority::Do, 60_000);
    the_agent_works(session);
}

/// The walks of a yes that takes the place of another: the same window, a window that a program started again stands for, another window of the same name.
const REPLACEMENTS: [Walk; 3] = [
    ("lend the same window again and work", with_the_lease_looked_through, the_person_lends_and_the_agent_works),
    ("lend the window of a program started again and work", with_the_program_started_again, the_person_lends_and_the_agent_works),
    ("lend another window of the same name and work", with_two_windows_of_one_name, the_person_lends_the_other_window_and_the_agent_works),
];

/// The hands that hold a lease back (the fourth, the stop, ends it).
const HOLDS: [Hand; 3] = [Hand::Moved, Hand::Paused, Hand::Agent];

/// What the controller said of the lease, in order: what the strip is told by.
fn heard(session: &Session) -> Arc<Mutex<Vec<Event>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let into = told.clone();
    session.live.controller().subscribe(move |event: &Event| into.locked().push(event.clone()));
    told
}

/// Whether a strip that takes the controller's words in the order they came shows the lease as held back: a `Held` holds it, a `Resumed` lets it go, and nothing else does
/// either (a lease that takes the place of another is no `Resumed`).
fn shown_as_held(told: &Mutex<Vec<Event>>) -> bool {
    told.locked().iter().fold(false, |shown, event| match event {
        Event::Held { .. } => true,
        Event::Resumed { .. } => false,
        _ => shown,
    })
}

/// A walk from its start, with what the hand is when it lands between the pick and the lease, and what the controller said.
fn replaced_with_a_hold_between_the_pick_and_the_lease(start: fn() -> Session, walk: fn(&Session), hand: Hand) -> (Session, Arc<Mutex<Vec<Event>>>) {
    let session = start();
    let told = heard(&session);
    session.seams.cut(Cut::Place("relay:pick:after", 0), hand.lands(Arc::downgrade(&session.live)));
    session.seams.begin();
    walk(&session);
    session.seams.end();
    (session, told)
}

#[test]
fn a_replacement_with_no_hand_ends_the_old_lease_works_once_and_never_holds_the_new_one_back() {
    for (name, start, walk) in REPLACEMENTS {
        let (session, trace) = walked(start, walk, None);
        let lines: Vec<String> = trace.iter().map(Pass::said).collect();
        assert!(trace.iter().any(|pass| pass.place == "relay:pick:after"), "{name}: the walk takes the pick of a window: {lines:?}");
        assert_eq!(done_in_the_world(&session), 1, "{name}: the agent presses the button once: {lines:?}");
        assert!(trace.iter().all(|pass| !pass.blocked), "{name}: {lines:?}");
        assert_eq!(held(&session), None, "{name}");
        assert_eq!(session.door.standing(), Standing::Running, "{name}");
        let states = adapter_states(&session);
        assert_eq!(states.iter().filter(|state| state.as_str() == "active").count(), 1, "{name}: only the new lease works: {states:?}");
        assert!(states.iter().all(|state| matches!(state.as_str(), "active" | "revoked")), "{name}: the old lease is stopped in the adapter: {states:?}");
        session.world.fake(|fake| assert!(fake.violations.is_empty(), "{name}"));
    }
}

#[test]
fn a_hand_that_lands_at_any_instant_of_a_replacement_leaves_the_lease_safe_and_the_person_able_to_go_on_or_stop() {
    let mut runs = 0;
    let mut faults = Vec::new();
    for (name, start, walk) in REPLACEMENTS {
        let (dry, trace) = walked(start, walk, None);
        drop(dry);
        for hand in HANDS {
            for at in 0..trace.len() {
                let (session, passed) = walked(start, walk, Some((hand, Cut::At(at))));
                faults.extend(judge(&session, &passed, name, hand, at));
                runs += 1;
            }
        }
    }
    assert!(runs >= 200, "every instant of every replacement is tried: {runs} runs");
    assert!(faults.is_empty(), "{} faults in {runs} runs:\n{}", faults.len(), faults.join("\n"));
}

// ---- a hold between the pick and the lease -----------------------------------------------------------------------------------------

#[test]
fn a_hold_between_the_pick_and_the_lease_of_a_replacement_holds_the_new_lease_in_the_host_the_door_and_the_adapter_and_one_go_on_lets_it_go() {
    for (name, start, walk) in REPLACEMENTS {
        for hand in HOLDS {
            let (session, trace) = walked(start, walk, Some((hand, Cut::Place("relay:pick:after", 0))));
            let spot = format!("{name}: {hand:?} between the pick and the lease");
            let lines: Vec<String> = trace.iter().map(Pass::said).collect();
            assert!(lease_of(&session).is_some(), "{spot}: {lines:?}");
            assert_held_together(&session, &spot);
            session.world.nothing_was_done();
            goes_on_and_works(&session, &spot);
        }
    }
}

#[test]
fn the_strip_stands_with_the_controller_after_a_hold_between_the_pick_and_the_lease_and_the_persons_go_on_clears_both() {
    for (name, start, walk) in REPLACEMENTS {
        for hand in HOLDS {
            let (session, told) = replaced_with_a_hold_between_the_pick_and_the_lease(start, walk, hand);
            let spot = format!("{name}: {hand:?}");
            let words: Vec<String> = told.locked().iter().map(|event| format!("{event:?}")).collect();
            assert_eq!(shown_as_held(&told), held(&session).is_some(), "{spot}: the strip and the controller do not say one thing: {words:?}; {}", standing_of(&session));
            assert!(held(&session).is_some(), "{spot}: {words:?}; {}", standing_of(&session));
            // The strip shows a lease that is held back with a Resume, and the person's press of it is one go on.
            session.live.go_on(THREAD).unwrap_or_else(|why| panic!("{spot}: one go on is not enough: {}: {}", why.reason, standing_of(&session)));
            assert!(!shown_as_held(&told), "{spot}: the strip still shows the lease held back");
            assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{spot}");
            assert_eq!(looks_and_presses(&session), Ok(()), "{spot}: {}", standing_of(&session));
        }
    }
}

#[test]
fn what_a_replacement_comes_to_is_one_hold_of_the_new_lease_told_once_and_nothing_goes_on_by_itself() {
    for hand in HOLDS {
        let (session, told) = replaced_with_a_hold_between_the_pick_and_the_lease(with_the_lease_lent, the_person_lends_and_the_agent_works, hand);
        // The old lease was replaced, the new one was lent, and the hold that is the new lease's was told after it.
        let words: Vec<String> = told.locked().iter().map(|event| format!("{event:?}")).collect();
        let lent_at = words.iter().rposition(|word| word.starts_with("Lent")).unwrap_or_else(|| panic!("{hand:?}: no lease was lent: {words:?}"));
        assert!(words.iter().any(|word| word.starts_with("Ended") && word.contains("Replaced")), "{hand:?}: {words:?}");
        assert_eq!(words[lent_at + 1..].iter().filter(|word| word.starts_with("Held")).count(), 1, "{hand:?}: the new lease is told as held back once: {words:?}");
        assert!(words.iter().all(|word| !word.starts_with("Resumed")), "{hand:?}: nothing went on: {words:?}");
        // Nothing the agent asked since was let through, and asking again changes nothing: the agent cannot let go of a hold, whoever held.
        let before = (session.world.ops(), done_in_the_world(&session));
        for _ in 0..3 {
            assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))), "{hand:?}");
            assert!(!is_ok(&said(&session, &json!({ "op": "resume" }))), "{hand:?}");
        }
        assert_eq!((session.world.ops(), done_in_the_world(&session)), before, "{hand:?}: nothing crossed to the adapter");
        assert_held_together(&session, &format!("{hand:?}"));
    }
}

#[test]
fn a_hold_before_the_pick_is_the_old_leases_and_the_yes_that_follows_it_is_the_persons_own() {
    // The hold lands in the work of the door to let go of the old lease, before the window is picked. The person's yes comes after it:
    // the new lease is lent, as the host, the door and the adapter all say. (A strip that still shows the person's Pause when the yes
    // is made holds the new lease back: `attended_host::bridge::keep_the_pause`, which has no strip in this test.)
    for hand in HOLDS {
        let (session, _) = walked(with_the_lease_lent, the_person_lends_and_the_agent_works, Some((hand, Cut::Place("gate:stop:after", 0))));
        let spot = format!("{hand:?} before the pick");
        assert!(lease_of(&session).is_some(), "{spot}");
        assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{spot}: {}", standing_of(&session));
        assert_eq!(done_in_the_world(&session), 1, "{spot}: the agent works the lease that was lent: {}", standing_of(&session));
    }
}

// ---- what is not carried from the old lease to the new -----------------------------------------------------------------------------

#[test]
fn the_persons_yes_for_one_press_is_not_the_new_leases_and_the_person_is_asked_again() {
    let session = opened_with(World::new(), asks_before_delete());
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("the person's yes is taken");
    looked(&session);
    assert_eq!(code_of(&by_ref(&session, "act", 5)), "needs_approval");
    let asked = session.live.controller().state(THREAD).asking.expect("the person is asked").id;
    session.live.controller().approve(THREAD, &asked).expect("the person says yes to this press");
    // The yes is the old lease's. The person lends the window again, and nothing is done with it that the new lease was not asked for.
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("the person's new yes is taken");
    looked(&session);
    let again = by_ref(&session, "act", 5);
    assert_eq!(code_of(&again), "needs_approval", "{again}");
    session.world.nothing_was_done();
    let asked = session.live.controller().state(THREAD).asking.expect("the person is asked again").id;
    session.live.controller().approve(THREAD, &asked).expect("the person says yes again");
    assert!(is_ok(&by_ref(&session, "act", 5)));
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 5], Do::Invoke)]);
}

#[test]
fn a_go_on_that_was_said_and_not_used_is_not_the_new_leases() {
    for (name, start, walk) in REPLACEMENTS {
        let session = start();
        // The old lease is held back and the person's go on is said to the door, and the host does not use it. The person then lends the window again.
        session.live.hold(THREAD);
        session.door.allow_resume();
        session.seams.begin();
        walk(&session);
        session.seams.end();
        assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{name}: the person's yes is a lease that goes: {}", standing_of(&session));
        // Asked of the door in the words of the new lease, the old go on hands nothing back, and the adapter is not asked.
        let before = session.world.ops();
        let handed = session.door.call(&relay(&session, "resume", json!({})));
        assert!(!is_ok(&handed), "{name}: an old go on was used by the new lease: {handed}");
        assert_eq!(session.world.ops(), before, "{name}");
        assert_eq!(looks_and_presses(&session), Ok(()), "{name}");
    }
}

#[test]
fn what_is_asked_of_the_door_in_the_words_of_the_old_lease_does_nothing_to_the_new_one() {
    for (name, start, walk) in REPLACEMENTS {
        let session = start();
        // What the old lease would ask of the door, each with its own words: a look, a pointing, a press and a go on.
        let frame = frame_of(&session).expect("the old lease was looked through");
        let old: Vec<Value> = vec![
            relay(&session, "preview", json!({})),
            relay(&session, "show", json!({ "frame": frame, "selector": { "ref": 2 } })),
            relay(&session, "act", json!({ "frame": frame, "selector": { "ref": 2 }, "action": "press" })),
            relay(&session, "resume", json!({})),
        ];
        let old_lease = lease_of(&session).expect("lent");
        session.seams.cut(Cut::Place("relay:pick:after", 0), Hand::Paused.lands(Arc::downgrade(&session.live)));
        session.seams.begin();
        walk(&session);
        session.seams.end();
        assert_ne!(lease_of(&session), Some(old_lease), "{name}: the person's yes is a lease of its own");
        goes_on_and_works(&session, name);
        let (ops, done, standing) = (session.world.ops(), done_in_the_world(&session), standing_of(&session));
        // Each of them is asked again, as it was asked: none is answered, done, or let through to the adapter.
        for request in &old {
            let again = session.door.call(request);
            assert!(!is_ok(&again), "{name}: an old request was answered: {request} -> {again}");
        }
        assert_eq!((session.world.ops(), done_in_the_world(&session), standing_of(&session)), (ops, done, standing), "{name}: the old words changed the world");
        // And the new lease, which they did not touch, still works.
        assert_eq!(looks_and_presses(&session), Ok(()), "{name}: {}", standing_of(&session));
    }
}

// ---- time ------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_lease_that_is_made_late_has_the_time_of_its_own_yes_from_the_moment_it_is_armed_and_not_what_was_left_of_the_old_one() {
    for hand in HOLDS {
        let session = lent(Authority::Do);
        looked(&session);
        // Half a minute goes by between the pick and the lease, and the hand comes in it. The old lease had a minute, and the new yes is for ten seconds.
        let (world, hand_lands) = (session.world.clone(), hand.lands(Arc::downgrade(&session.live)));
        session.seams.cut(
            Cut::Place("relay:pick:after", 0),
            Box::new(move || {
                world.fake(|fake| fake.now += 30_000);
                hand_lands();
            }),
        );
        session.seams.begin();
        session.live.share(THREAD, WINDOW as u32, Authority::Do, 10_000).expect("the person's new yes is taken");
        session.seams.end();
        let spot = format!("{hand:?} after half a minute");
        assert_held_together(&session, &spot);
        session.world.nothing_was_done();
        goes_on_and_works(&session, &spot);
        // Ten seconds from the moment it was armed, the new lease is over; the thirty seconds that the old one had left are not its own.
        session.world.fake(|fake| fake.now += 11_000);
        let late = said(&session, &json!({ "op": "preview" }));
        assert_eq!(code_of(&late), "expired", "{spot}: {late}");
        assert!(adapter_states(&session).iter().all(|state| state == "revoked"), "{spot}: {}", standing_of(&session));
        assert_eq!(done_in_the_world(&session), 1, "{spot}");
    }
}

// ---- who is lent the window, a stop, and a stop again -----------------------------------------------------------------------------

#[test]
fn another_thread_cannot_take_the_screen_from_a_lease_that_is_held_back_and_nothing_of_the_door_is_disturbed() {
    let session = lent(Authority::Do);
    looked(&session);
    session.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("a second Thread is bound");
    session.live.hold(THREAD);
    let (before, asked) = (session.world.ops(), session.wire.asked.locked().len());
    let refusal = session.live.share("thread-2", OTHER as u32, Authority::Do, 60_000).expect_err("the screen is the first Thread's");
    assert_eq!(refusal.code, Code::Busy, "{}", refusal.reason);
    assert_eq!((session.world.ops(), session.wire.asked.locked().len()), (before, asked), "the door and the adapter were not asked");
    assert_held_together(&session, "another Thread asked");
    goes_on_and_works(&session, "the first Thread");
}

#[test]
fn a_stop_between_the_pick_and_the_lease_of_a_replacement_leaves_nothing_lent_held_or_armed_and_a_stop_again_is_nothing() {
    for (name, start, walk) in REPLACEMENTS {
        let (session, _) = walked(start, walk, Some((Hand::Stopped, Cut::Place("relay:pick:after", 0))));
        assert_eq!(lease_of(&session), None, "{name}");
        assert!(matches!(session.door.standing(), Standing::Idle | Standing::Revoked), "{name}: {}", standing_of(&session));
        assert!(adapter_states(&session).iter().all(|state| state == "revoked"), "{name}: {}", standing_of(&session));
        session.world.nothing_was_done();
        for _ in 0..3 {
            session.live.take_back();
            session.live.hold(THREAD);
            assert!(session.live.go_on(THREAD).is_err(), "{name}: there is nothing to go on from");
            assert_eq!(lease_of(&session), None, "{name}");
            assert!(matches!(session.door.standing(), Standing::Idle | Standing::Revoked), "{name}: {}", standing_of(&session));
            assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))), "{name}");
        }
        // A hold of the lease that went is not the next lease's: a new yes is a lease that goes.
        session.world.fake(|fake| fake.raise(WINDOW));
        session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
        assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{name}");
        assert_eq!(looks_and_presses(&session), Ok(()), "{name}");
    }
}

#[test]
fn a_stop_that_follows_a_hold_between_the_pick_and_the_lease_ends_the_new_lease_and_nothing_is_left_held() {
    for (name, start, walk) in REPLACEMENTS {
        for hand in HOLDS {
            let (session, _) = walked(start, walk, Some((hand, Cut::Place("relay:pick:after", 0))));
            let spot = format!("{name}: {hand:?}");
            session.live.take_back();
            assert_eq!(lease_of(&session), None, "{spot}");
            assert_eq!((held(&session), session.door.standing()), (None, Standing::Revoked), "{spot}");
            assert!(adapter_states(&session).iter().all(|state| state == "revoked"), "{spot}: {}", standing_of(&session));
            session.live.take_back();
            session.world.fake(|fake| fake.raise(WINDOW));
            session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
            assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{spot}: a hold of the lease that went is not the next lease's");
            assert_eq!(looks_and_presses(&session), Ok(()), "{spot}");
        }
    }
}

// ---- a reply that is not true, a hold that is late ---------------------------------------------------------------------------------

#[test]
fn a_replacement_whose_first_look_is_answered_for_another_window_comes_to_nothing_and_the_hold_is_not_the_next_leases() {
    let session = lent(Authority::Do);
    looked(&session);
    *session.world.lie.locked() = Some(|_, mut reply| {
        if reply["evidence"]["generation"].is_string() {
            reply["evidence"]["generation"] = json!("g9");
        }
        reply
    });
    session.seams.cut(Cut::Place("relay:pick:after", 0), Hand::Moved.lands(Arc::downgrade(&session.live)));
    session.seams.begin();
    let refusal = session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect_err("the pick and the adapter do not meet");
    session.seams.end();
    assert_eq!(refusal.code, Code::Failed, "{}", refusal.reason);
    assert_eq!(lease_of(&session), None, "{}", standing_of(&session));
    assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))));
    session.world.nothing_was_done();
    // The adapter tells the truth again, and the person's next yes is a lease that goes: the hold that came in the one that failed is not in it.
    *session.world.lie.locked() = None;
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
    assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "{}", standing_of(&session));
    assert_eq!(looks_and_presses(&session), Ok(()));
}

#[test]
fn a_pause_that_is_on_its_way_to_the_door_while_the_lease_is_replaced_in_full_is_held_by_the_host_when_it_looks_and_one_go_on_lets_it_go() {
    let session = lent(Authority::Do);
    looked(&session);
    let told = heard(&session);
    // The hand holds the old lease (the host has it held) and its pause is on its way to the door; the person's yes replaces the lease in full before the door hears it.
    let live = Arc::downgrade(&session.live);
    session.seams.late(
        "relay:pause:before",
        Box::new(move || {
            if let Some(live) = live.upgrade() {
                let _ = live.share(THREAD, WINDOW as u32, Authority::Do, 60_000);
            }
        }),
    );
    session.seams.begin();
    let hand = session.live.clone();
    session.seams.as_a_hand(move || {
        hand.controller().signal(Signal::ManualInput);
    });
    session.seams.end();
    let stands = standing_of(&session);
    assert!(lease_of(&session).is_some(), "the person's yes made a lease: {stands}");
    session.world.nothing_was_done();
    // The door does not refuse a pause: it holds the lease that is armed, whichever lease the pause was for. The host's lease is the new one's and runs until the host looks at the door.
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Asked), "the door holds what is armed: {stands}");
    assert_eq!(held(&session), None, "the old lease's hold went with the old lease: {stands}");
    let refused = looks_and_presses(&session).expect_err("nothing is looked at or done while the door holds");
    assert!(refused.contains("paused"), "{refused}: {stands}");
    session.world.nothing_was_done();
    // When it looks, the host holds its lease as the door holds it, and tells the strip once; one go on is enough, and nothing goes on by itself.
    session.live.poll();
    session.live.poll();
    assert_eq!(held(&session), Some(Pause::Person), "{}", standing_of(&session));
    assert!(shown_as_held(&told), "{:?}", told.locked());
    assert_held_together(&session, "after a late pause");
    session.world.nothing_was_done();
    goes_on_and_works(&session, "after a late pause");
    assert!(!shown_as_held(&told), "{:?}", told.locked());
    session.live.poll();
    assert_eq!((held(&session), session.door.standing()), (None, Standing::Running), "a look at a door that went on holds nothing: {}", standing_of(&session));
}
