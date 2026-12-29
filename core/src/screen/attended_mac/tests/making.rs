//! What the person does while a yes is being made, from the pick of its window to the arm of its lease. The lease that stood was let go of before the pick and the new one is not armed yet, so a
//! pause, a hand on the mouse or the keyboard, or a take-back finds no lease to act on in these moments: it is kept for the lease that the yes makes, which begins held back for it, or is not armed at
//! all if the person took the control back. It is kept for that lease alone: what came before the window was picked was the lease before's, and a go on is never carried to the next one. A pick
//! that is refused makes no yes. The listening to the person's hands goes on while a lease is replaced, and ends with the lease that the yes does not make. Every window, key and person in these
//! tests is made up: nothing here reads a real window, listens to a real key or starts the real tap.

use super::*;

/// The window of the made-up app is picked, as the first step of a yes.
fn picked(stage: &Stage) -> Bound {
    stage.pick(STAGE_WINDOW).expect("the window of the made-up app is picked")
}

/// The lease that a yes makes, as the host arms it, for work: the first yes makes `lease-1`, and one that takes its place is another.
fn lease(bound: &Bound, name: &str) -> Grant {
    Grant { lease: name.to_string(), ..grant(bound, true) }
}

fn standing(stage: &Stage) -> State {
    stage.state_and_cause().0
}

/// A request of the agent for lease `name`, as the host writes it.
fn asked_for(name: &str, bound: &Bound, op: &str) -> Value {
    let mut request = staged_request(bound, op, json!({}));
    request["lease"] = json!(name);
    request
}

#[test]
fn a_pause_or_a_hand_that_comes_while_a_yes_is_made_begins_its_lease_held_back_and_only_the_persons_go_on_lets_it_work() {
    for (what, why) in [("a pause", Why::Asked), ("a hand", Why::Manual)] {
        let stage = Stage::new();
        let bound = picked(&stage);
        if why == Why::Asked {
            stage.call(&asked_for("lease-1", &bound, "pause"));
        } else {
            stage.the_person(Hands::Click);
        }
        stage.arm(lease(&bound, "lease-1")).expect("the lease is armed all the same, held back");
        assert_eq!(standing(&stage), State::Paused(why), "{what}");

        // Nothing is read or done for it, and the agent cannot go on by itself.
        let read = stage.call(&asked_for("lease-1", &bound, "preview"));
        assert_eq!(code(&read), "paused", "{what}: {read}");
        let on = stage.call(&asked_for("lease-1", &bound, "resume"));
        assert_eq!(code(&on), "paused", "{what}: {on}");
        assert_eq!(standing(&stage), State::Paused(why), "{what}");

        // The person says go on, and the lease works.
        stage.allow_resume();
        let on = stage.call(&asked_for("lease-1", &bound, "resume"));
        assert_eq!(on["ok"], true, "{what}: {on}");
        assert_eq!(standing(&stage), State::Running, "{what}");
        assert_eq!(stage.call(&asked_for("lease-1", &bound, "preview"))["ok"], true, "{what}");
    }
}

#[test]
fn the_first_reason_that_held_a_yes_back_is_the_one_that_stays() {
    let stage = Stage::new();
    let bound = picked(&stage);
    stage.call(&asked_for("lease-1", &bound, "pause"));
    stage.the_person(Hands::Click);
    stage.arm(lease(&bound, "lease-1")).expect("armed, held back");
    assert_eq!(standing(&stage), State::Paused(Why::Asked));
}

#[test]
fn a_take_back_that_comes_while_a_yes_is_made_ends_that_yes_and_only_a_new_yes_arms_a_lease_that_works() {
    for by_escape in [true, false] {
        let stage = Stage::new();
        let bound = picked(&stage);
        if by_escape {
            stage.the_person(Hands::EscapeTwice);
        } else {
            stage.revoke();
        }
        assert!(stage.arm(lease(&bound, "lease-1")).is_err(), "escape {by_escape}: the yes was taken back before its lease was armed, and no lease is made");
        assert_eq!(standing(&stage), State::Idle, "escape {by_escape}: nothing is armed");
        let read = stage.call(&asked_for("lease-1", &bound, "preview"));
        assert_eq!(read["ok"], false, "escape {by_escape}: {read}");
        assert!(stage.interlock.making_since().is_none(), "escape {by_escape}: the yes that was taken back is over");

        // A yes that is said again is a new one: its lease is armed and works, and what the agent held of the lease before is no good for it.
        let again = picked(&stage);
        stage.arm(lease(&again, "lease-2")).expect("a new yes is armed");
        assert_eq!(standing(&stage), State::Running, "escape {by_escape}");
        let old = stage.call(&asked_for("lease-1", &again, "preview"));
        assert_eq!(old["ok"], false, "escape {by_escape}: a request of the lease before is refused: {old}");
        assert_eq!(stage.call(&asked_for("lease-2", &again, "preview"))["ok"], true, "escape {by_escape}");
    }
}

#[test]
fn what_was_done_before_the_window_was_picked_is_the_lease_befores_and_so_is_a_go_on_that_was_said_to_it() {
    let stage = Stage::new();
    let first = picked(&stage);
    stage.arm(lease(&first, "lease-1")).expect("the first lease is armed");
    stage.the_person(Hands::Click);
    assert_eq!(standing(&stage), State::Paused(Why::Manual));
    stage.allow_resume();

    // The person says yes to the window again: the lease that stood is let go of. A pause, a hand and a stop that come now find no yes being made, and are of no lease.
    stage.disarm_to_replace();
    stage.call(&asked_for("lease-1", &first, "pause"));
    stage.the_person(Hands::Click);
    stage.revoke();
    stage.the_person(Hands::EscapeTwice);
    assert!(stage.interlock.making_since().is_none(), "no yes is being made until the window is picked");
    let second = picked(&stage);
    assert!(stage.interlock.making_since().is_some(), "the yes is being made from the pick");
    stage.arm(lease(&second, "lease-2")).expect("the lease that the yes makes is armed");
    assert!(stage.interlock.making_since().is_none(), "and it is over when its lease is armed");
    assert_eq!(standing(&stage), State::Running, "none of what came before the pick is carried to it");

    // The go on was said to the lease that was held back, and it is not the person's word to this one: it is held back by a hand, and waits for a go on of its own.
    stage.the_person(Hands::Click);
    assert_eq!(standing(&stage), State::Paused(Why::Manual));
    let on = stage.call(&asked_for("lease-2", &second, "resume"));
    assert_eq!(code(&on), "paused", "{on}");
}

#[test]
fn a_pick_that_is_refused_makes_no_yes_and_what_the_person_does_meanwhile_is_nothing_to_the_one_that_follows() {
    let stage = Stage::new();
    assert!(stage.pick(STAGE_WINDOW + 100).is_err(), "no window has that number");
    assert!(stage.interlock.making_since().is_none(), "a yes that was refused on the way is not being made");
    stage.the_person(Hands::Click);
    stage.the_person(Hands::EscapeTwice);

    let bound = picked(&stage);
    stage.arm(lease(&bound, "lease-1")).expect("the retry is a yes of its own");
    assert_eq!(standing(&stage), State::Running, "nothing that came while the first was tried is in it");
}

#[test]
fn the_first_moments_of_a_yes_are_no_take_over_and_what_comes_after_them_is() {
    let interlock = Interlock::new();
    let mut takeover = Takeover::new(i64::from(FIXTURE_PID));
    interlock.picked(1_000);
    // The yes may have been a click or a key that is still letting go.
    assert_eq!(takeover.hear(heard(Kind::Press), 1_000 + GRACE_MS - 1, &interlock), Heard::Nothing);
    assert_eq!(takeover.hear(heard(Kind::Release), 1_000 + GRACE_MS, &interlock), Heard::Nothing, "a button coming up is the end of something that began before");
    assert_eq!(takeover.hear(heard(Kind::Press), 1_000 + GRACE_MS, &interlock), Heard::Took);
    interlock.arm(2_000).expect("the lease is armed");
    assert_eq!(interlock.read().0, State::Paused(Why::Manual));

    // Hands that are Cursio's own are never the person's.
    let interlock = Interlock::new();
    interlock.picked(1_000);
    let own = Input { from_pid: i64::from(FIXTURE_PID), mark: OWN_INPUT_MARK, ..heard(Kind::Press) };
    assert_eq!(takeover.hear(own, 5_000, &interlock), Heard::Own);
    interlock.arm(6_000).expect("the lease is armed");
    assert_eq!(interlock.read().0, State::Running);
}

#[test]
fn the_listening_goes_on_while_a_lease_is_replaced_and_ends_with_the_lease_that_the_yes_does_not_make() {
    let stage = Stage::new();
    let first = picked(&stage);
    stage.arm(lease(&first, "lease-1")).expect("armed");
    assert!(stage.listening().0, "a lease that works is listened for");
    let ended = stage.listening().2;

    stage.disarm_to_replace();
    assert_eq!(standing(&stage), State::Idle);
    assert_eq!((stage.listening().0, stage.listening().2), (true, ended), "the person's hands are still heard while the yes that takes its place is made, and the listening was not ended");

    let second = picked(&stage);
    stage.arm(lease(&second, "lease-2")).expect("armed");
    assert!(stage.listening().0, "the lease that the yes makes is listened for");

    // A yes that does not come to be: the lease that stood is let go of, and the controller's stop that follows ends the listening with it.
    stage.disarm_to_replace();
    assert!(stage.listening().0);
    stage.call(&asked_for("lease-2", &second, "stop"));
    assert!(!stage.listening().0, "nothing is listened for with no lease");
}

#[test]
fn a_yes_to_look_only_never_keeps_the_listening_that_the_lease_before_it_had() {
    let stage = Stage::new();
    let first = picked(&stage);
    stage.arm(lease(&first, "lease-1")).expect("armed to work");
    assert!(stage.listening().0);

    stage.disarm_to_replace();
    let looking = picked(&stage);
    stage.arm(Grant { acts: false, ..lease(&looking, "lease-2") }).expect("armed to look");
    assert!(!stage.listening().0, "to look is to act on nothing, and nothing is listened for it");
}
