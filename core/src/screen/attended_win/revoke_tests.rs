//! The person's word beats the agent's: a pause, a stop, a takeover or a minute that has gone by takes back what was shown, and the work only starts again by
//! looking again.

use super::fake_tests::{
    Fake, LEASE, OTHER, Rig, SAVE_AT, WINDOW, code, do_it, is_ok, look, mail_token, mail_tree, pause_of, preview_of, resume_of, stop_of, window_token, with,
};
use super::revoke::{PENDING_FOR_MS, State};
use serde_json::json;

fn state_of(rig: &Rig, lease: &str) -> Option<State> {
    rig.adapter.bindings.get(lease).map(|binding| binding.state)
}

/// The notes window with the lease `l1`, and the mail window with the lease `l3`, which is the one in front. Gives what is needed to work in the mail window.
fn two_windows() -> (Rig, String, String) {
    let mut rig = Rig::new();
    rig.fake().trees.insert(OTHER, Ok(mail_tree()));
    let first = rig.call(&preview_of(LEASE));
    assert!(is_ok(&first), "{first}");
    let mail = rig.call(&look("l3", &mail_token(), "window"));
    assert!(is_ok(&mail), "{mail}");
    let (generation, frame) = Rig::tokens(&mail);
    rig.fake().raise(OTHER);
    (rig, generation, frame)
}

#[test]
fn a_pause_gives_the_work_to_the_person_and_drops_what_was_shown() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().lit, Some(SAVE_AT));

    let answer = rig.call(&pause_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(answer["reason"], json!("paused"));
    assert_eq!(answer["evidence"], json!({ "leases": 1, "dropped": true }));
    assert_eq!(rig.fake().lit, None);
    assert_eq!(state_of(&rig, LEASE), Some(State::Paused("paused")));

    // Whatever the agent asks now: the person has the work.
    let asked = [rig.act(&generation, &frame, 2, "invoke"), rig.show(&generation, &frame, 2, "invoke"), rig.call(&preview_of(LEASE))];
    for answer in asked {
        assert_eq!(code(&answer), "paused", "{answer}");
        assert_eq!(answer["evidence"]["since"], json!("paused"));
    }
    assert!(rig.fake().done.is_empty());

    // Pausing again changes nothing, and a pause that has nothing to drop says so.
    let again = rig.call(&pause_of(LEASE));
    assert_eq!(again["evidence"], json!({ "leases": 0, "dropped": false }));
    assert_eq!(state_of(&rig, LEASE), Some(State::Paused("paused")));
}

#[test]
fn the_pause_or_the_stop_of_one_lease_leaves_the_approval_of_another_alone() {
    let (mut rig, generation, frame) = two_windows();
    let shown = rig.call(&do_it("show", "l3", &mail_token(), &generation, &frame, 2));
    assert!(is_ok(&shown), "{shown}");
    let lit = rig.fake().lit;
    assert!(lit.is_some());

    // The other lease, and a lease that is not there: there is nothing of theirs to drop.
    for request in [pause_of(LEASE), stop_of(LEASE), stop_of("l9"), pause_of("l9")] {
        let answer = rig.call(&request);
        assert!(is_ok(&answer), "{request}: {answer}");
        assert_eq!(answer["evidence"]["dropped"], json!(false), "{request}");
        assert_eq!(rig.fake().lit, lit, "{request}");
    }
    assert_eq!(state_of(&rig, "l3"), Some(State::Active));
    let done = rig.call(&do_it("act", "l3", &mail_token(), &generation, &frame, 2));
    assert!(is_ok(&done), "{done}");
    assert_eq!(rig.fake().done.len(), 1);
    assert_eq!(rig.fake().done[0].0, OTHER);

    // Its own pause drops it.
    let (generation, frame) = Rig::tokens(&rig.call(&look("l3", &mail_token(), "window")));
    assert!(is_ok(&rig.call(&do_it("show", "l3", &mail_token(), &generation, &frame, 2))));
    let answer = rig.call(&pause_of("l3"));
    assert_eq!(answer["evidence"], json!({ "leases": 1, "dropped": true }));
    assert_eq!(rig.fake().lit, None);
}

#[test]
fn a_stop_ends_a_lease_for_good_and_a_stop_of_everything_takes_every_frame_off() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    let answer = rig.call(&stop_of(LEASE));
    assert_eq!(answer["reason"], json!("stopped"));
    assert_eq!(answer["evidence"], json!({ "leases": 1, "dropped": true }));
    assert_eq!(rig.fake().lit, None);
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")));
    let asked = [
        rig.act(&generation, &frame, 2, "invoke"),
        rig.show(&generation, &frame, 2, "invoke"),
        rig.call(&preview_of(LEASE)),
        rig.call(&resume_of(&generation)),
    ];
    for answer in asked {
        assert_eq!(code(&answer), "revoked", "{answer}");
        assert_eq!(answer["evidence"]["since"], json!("stopped"));
    }
    // The second Esc of a double Esc finds nothing more to do.
    let again = rig.call(&stop_of(LEASE));
    assert!(is_ok(&again) && again["evidence"] == json!({ "leases": 0, "dropped": false }), "{again}");
    assert!(rig.fake().done.is_empty());

    // A paused lease is ended by a stop, and so is a lease that has nothing shown.
    let mut rig = Rig::new();
    rig.open();
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    let answer = rig.call(&stop_of(LEASE));
    assert_eq!(answer["evidence"], json!({ "leases": 1, "dropped": false }));
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")));

    // Everything: every lease, and the frame, whoever it was for.
    let (mut rig, generation, frame) = two_windows();
    assert!(is_ok(&rig.call(&do_it("show", "l3", &mail_token(), &generation, &frame, 2))));
    assert!(rig.fake().lit.is_some());
    let answer = rig.call(&json!({ "v": 1, "op": "stop" }));
    assert_eq!(answer["evidence"], json!({ "leases": 2, "dropped": true }));
    assert_eq!(rig.fake().lit, None);
    assert_eq!(rig.fake().lights.last(), Some(&None));
    assert_eq!((state_of(&rig, LEASE), state_of(&rig, "l3")), (Some(State::Revoked("stopped")), Some(State::Revoked("stopped"))));
}

#[test]
fn a_pause_or_a_stop_cannot_be_refused_and_is_not_asked_who_asks() {
    let malformed = [
        json!({ "op": "stop" }),
        json!({ "v": 2, "op": "stop" }),
        json!({ "v": "1", "op": "stop", "lease": 5 }),
        json!({ "v": 1, "op": "stop", "lease": "" }),
        json!({ "v": 1, "op": "stop", "lease": "l\u{0}1" }),
        json!({ "v": 1, "op": "stop", "lease": "x".repeat(201) }),
        json!({ "v": 1, "op": "stop", "lease": ["l1"] }),
        json!({ "v": 1, "op": "stop", "lease": null }),
        json!({ "op": "stop", "approved": true, "agent": "root" }),
    ];
    for request in malformed {
        let (mut rig, generation, frame) = two_windows();
        assert!(is_ok(&rig.call(&do_it("show", "l3", &mail_token(), &generation, &frame, 2))));
        let answer = rig.call(&request);
        assert!(is_ok(&answer), "{request}: {answer}");
        // A stop that cannot be read names no lease that it could be told from, so it ends them all.
        assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")), "{request}");
        assert_eq!(state_of(&rig, "l3"), Some(State::Revoked("stopped")), "{request}");
        assert_eq!(rig.fake().lit, None, "{request}");
    }
    let (mut rig, _, _) = two_windows();
    assert!(is_ok(&rig.call(&json!({ "v": 1, "op": "pause", "lease": 5 }))));
    assert_eq!((state_of(&rig, LEASE), state_of(&rig, "l3")), (Some(State::Paused("paused")), Some(State::Paused("paused"))));

    // A stop that names a lease is for that lease, whoever says it and whatever else it says.
    let (mut rig, _, _) = two_windows();
    let answer = rig.call(&json!({ "v": 1, "op": "stop", "lease": LEASE, "thread": "t9", "approved": true, "window": "anything" }));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!((state_of(&rig, LEASE), state_of(&rig, "l3")), (Some(State::Revoked("stopped")), Some(State::Active)));

    // What is not a pause or a stop is not read as one.
    let (mut rig, _, _) = two_windows();
    for request in [json!([]), json!("stop"), json!(null), json!({ "op": "STOP" }), json!({ "op": ["stop"] }), json!({ "v": 1, "op": "halt" }), json!({ "v": 1, "op": "stopp" })] {
        let answer = rig.call(&request);
        assert!(!is_ok(&answer), "{request}: {answer}");
    }
    assert_eq!((state_of(&rig, LEASE), state_of(&rig, "l3")), (Some(State::Active), Some(State::Active)));
}

#[test]
fn the_work_is_handed_back_by_looking_again_and_then_starts_over() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert_eq!(code(&rig.call(&resume_of(&generation))), "not_paused");
    assert!(is_ok(&rig.call(&pause_of(LEASE))));

    // Handed back by the lease that it is, in the generation that it is at, to the thread that has it.
    assert_eq!(code(&rig.call(&resume_of("g7"))), "stale_generation");
    assert_eq!(code(&rig.call(&with(resume_of(&generation), "thread", json!("t2")))), "lease_other_thread");
    assert_eq!(code(&rig.call(&with(resume_of(&generation), "window", json!(mail_token())))), "lease_other_window");
    assert_eq!(code(&rig.call(&with(resume_of(&generation), "frame", json!("f1")))), "bad_request");

    // Handed back while the window is still not where the person is: it stays paused, for the first reason.
    rig.fake().front = Some(OTHER);
    assert_eq!(code(&rig.call(&resume_of(&generation))), "not_foreground");
    assert_eq!(state_of(&rig, LEASE), Some(State::Paused("paused")));
    rig.fake().front = Some(WINDOW);

    let resumed = rig.call(&resume_of(&generation));
    assert!(is_ok(&resumed), "{resumed}");
    assert_eq!(resumed["evidence"], json!({ "generation": "g2", "next": "preview" }));
    assert_eq!(state_of(&rig, LEASE), Some(State::Active));

    // What was told and shown before is not what the lease is at now.
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_generation");
    assert_eq!(code(&rig.act("g2", &frame, 2, "invoke")), "stale_frame");
    let (second, tree) = Rig::tokens(&rig.call(&preview_of(LEASE)));
    assert_eq!(second, "g2");
    assert_eq!(code(&rig.act(&second, &tree, 2, "invoke")), "not_shown", "a yes that was dropped is asked for again");
    assert!(rig.fake().done.is_empty());
    assert!(is_ok(&rig.show(&second, &tree, 2, "invoke")));
    assert!(is_ok(&rig.act(&second, &tree, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);

    // A window that is gone when the work is handed back ends the lease; a window that is not where it was is looked at, not trusted.
    let mut rig = Rig::new();
    let (generation, _) = rig.open();
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    rig.fake().windows.retain(|window| window.hwnd != WINDOW);
    assert_eq!(code(&rig.call(&resume_of(&generation))), "window_gone");
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("window_gone")));

    let mut rig = Rig::new();
    let (generation, _) = rig.open();
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    rig.fake().window_mut(WINDOW).minimized = true;
    assert_eq!(code(&rig.call(&resume_of(&generation))), "minimized");
    rig.fake().window_mut(WINDOW).minimized = false;
    rig.fake().calm = false;
    assert_eq!(code(&rig.call(&resume_of(&generation))), "locked");
    rig.fake().calm = true;
    assert!(is_ok(&rig.call(&resume_of(&generation))));
}

#[test]
fn a_yes_is_good_for_a_minute_and_is_used_once() {
    // To the last millisecond of the minute.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().now += PENDING_FOR_MS;
    let done = rig.act(&generation, &frame, 2, "invoke");
    assert!(is_ok(&done), "{done}");

    // One more is too late, and a late yes is a spent yes.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().now += PENDING_FOR_MS + 1;
    let late = rig.act(&generation, &frame, 2, "invoke");
    assert_eq!(code(&late), "expired", "{late}");
    assert!(rig.fake().done.is_empty());
    assert_eq!(rig.fake().lit, None);
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "not_shown");
    assert_eq!(state_of(&rig, LEASE), Some(State::Active), "a late yes is not a fault of the window");
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")), "it is shown again, and the person is asked again");

    // A clock that went back is not a minute that has passed.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().now = 10;
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));

    // A yes that was used is used.
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_frame");
    assert_eq!(rig.fake().done.len(), 1);

    // The next request of any kind takes a late frame off the screen; the call for it is still told that it was late.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.fake().now += PENDING_FOR_MS;
    assert!(is_ok(&rig.call(&look("l2", "d1:1", "display"))));
    assert!(rig.fake().lit.is_some(), "a frame that is not late stays");
    rig.fake().now += 1;
    assert!(is_ok(&rig.call(&look("l2", "d1:1", "display"))));
    assert_eq!(rig.fake().lit, None, "a frame that is late goes");
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn a_stop_that_comes_while_a_request_is_under_way_is_not_run_over() {
    // While the tree is read for a call: the person said stop after the look at the screen began.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.halt_after_read(3);
    let answer = rig.act(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "halted", "{answer}");
    assert!(rig.fake().done.is_empty(), "nothing was called");
    assert_eq!(rig.fake().lit, None);
    assert!(rig.halts.waiting(), "the stop is still waiting for its turn");
    assert!(is_ok(&rig.call(&stop_of(LEASE))));
    assert!(!rig.halts.waiting());
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")));

    // While the tree is read for a frame: nothing is framed for a person who has said stop.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.halt_after_read(2);
    let answer = rig.show(&generation, &frame, 2, "invoke");
    assert_eq!(code(&answer), "halted", "{answer}");
    assert!(rig.fake().lights.iter().all(Option::is_none), "no frame was ever drawn");
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    assert!(!rig.halts.waiting());

    // The same for the call of a replay.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    rig.halt_after_read(3);
    let replay = rig.call(&do_it("replay", LEASE, &window_token(), &generation, &frame, 2));
    assert_eq!(code(&replay), "halted", "{replay}");
    assert!(rig.fake().done.is_empty());
}

#[test]
fn a_stop_that_is_waiting_for_its_turn_holds_back_what_begins() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));

    // The stop has been said and waits for the adapter, as it does behind a call that is under way.
    rig.halts.ask();
    let asked = [rig.show(&generation, &frame, 2, "invoke"), rig.act(&generation, &frame, 2, "invoke")];
    for answer in asked {
        assert_eq!(code(&answer), "halted", "{answer}");
    }
    assert!(rig.fake().done.is_empty());
    assert!(rig.fake().lit.is_some(), "what the stop is for is dropped by the stop, in its turn");

    // Its turn: what was shown goes, and what begins after it is as it is.
    let answer = rig.call(&pause_of(LEASE));
    assert_eq!(answer["evidence"], json!({ "leases": 1, "dropped": true }));
    assert!(!rig.halts.waiting());
    assert_eq!(rig.fake().lit, None);
    let resumed = rig.call(&resume_of(&generation));
    assert!(is_ok(&resumed), "{resumed}");
    let (generation, frame) = Rig::tokens(&rig.call(&preview_of(LEASE)));
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);

    // A word that was said before a request began, and has been done, holds nothing back; neither does a stop of a lease that is not there.
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    rig.halts.ask();
    assert!(is_ok(&rig.call(&stop_of("l9"))));
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
}

#[test]
fn a_takeover_is_a_pause_and_what_the_agent_does_after_it_is_nothing_until_it_looks_again() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));

    // The person takes the keyboard, and the host says so; the agent goes on as if nothing happened.
    assert!(is_ok(&rig.call(&pause_of(LEASE))));
    for _ in 0..3 {
        assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "paused");
    }
    // The person hands it back; the agent's old yes is not a yes any more.
    let resumed = rig.call(&resume_of(&generation));
    assert!(is_ok(&resumed), "{resumed}");
    assert_eq!(code(&rig.act(&generation, &frame, 2, "invoke")), "stale_generation");
    assert_eq!(code(&rig.act("g2", &frame, 2, "invoke")), "stale_frame");
    let (second, tree) = Rig::tokens(&rig.call(&preview_of(LEASE)));
    assert_eq!(code(&rig.act(&second, &tree, 2, "invoke")), "not_shown");
    assert!(rig.fake().done.is_empty(), "nothing was done at any point of it");

    // Focus lost and not noticed by the host: the adapter's own look is the backstop, and it pauses.
    assert!(is_ok(&rig.show(&second, &tree, 2, "invoke")));
    rig.fake().front = Some(OTHER);
    let answer = rig.act(&second, &tree, 2, "invoke");
    assert_eq!(code(&answer), "not_foreground", "{answer}");
    assert_eq!(state_of(&rig, LEASE), Some(State::Paused("not_foreground")));
    assert!(rig.fake().done.is_empty());
}

#[test]
fn a_hostile_window_or_clock_does_not_keep_a_stop_from_working() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    // Nothing about the window, the program, the monitors or the clock is asked when a lease is stopped.
    let broken: Fake = {
        let mut fake = Fake::new();
        fake.windows.clear();
        fake.programs.clear();
        fake.monitors.clear();
        fake.calm = false;
        fake.aware = false;
        fake.now = 0;
        fake.wired = false;
        fake
    };
    *rig.fake() = broken;
    let answer = rig.call(&stop_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(state_of(&rig, LEASE), Some(State::Revoked("stopped")));
    assert_eq!(rig.fake().reads, 0);
}
