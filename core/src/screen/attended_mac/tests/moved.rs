//! What the adapter finds of the mark of a point when its window is seen at another place or size than it stood at when the point was made: the element is not under the mark any more, so the mark is
//! taken off and the lease it was made for is told where it was (`mark_left_behind`), which is how the host takes off the ring that it drew from it with no word from the agent. What was read at
//! the tick is all that is used: the list of windows is read once, as it is at every tick, and nothing is captured. A window that stays where it was keeps its mark, and what cannot prove that
//! the window moved (a window that is off the screen for a moment, one that has a twin, a place that is not a number, a lease that was paused or ended) leaves it as it is. Every window, mark and
//! person in these tests is made up: nothing here reads a real window, captures anything, starts an agent or touches the network.

use super::*;

/// Where the mark of a point at the Save button of the made-up window is, as the point tells it: the window stands at 100, 80, and the button 20 points in and 160 down.
const SAVE: (f64, f64, f64, f64) = (120.0, 240.0, 80.0, 28.0);
/// The same, with the window 30 points to the right.
const SAVE_MOVED: (f64, f64, f64, f64) = (150.0, 240.0, 80.0, 28.0);
/// The lease of the made-up window (`grant`).
const LEASE: &str = "lease-1";

/// The agent points at the Save button, as it may on a lease for looking.
fn point_at_save(rig: &mut Rig) -> Value {
    let reply = rig.show(json!({ "role": "AXButton", "label": "Save" }));
    assert_eq!(reply["ok"], true, "{reply}");
    reply
}

/// Where the host would draw the mark now, if it draws one.
fn drawn(rig: &Rig) -> Option<(f64, f64, f64, f64)> {
    highlight_in(&rig.session, &rig.fixture).map(|mark| mark.at)
}

/// One tick of the host's poll, as it asks whether the window of the lease is still the approved one: how often the list of windows was read for it, and what it said.
fn tick(rig: &mut Rig) -> (usize, Option<String>) {
    let reads = rig.fixture.windows_read.get();
    let said = window_lost_in(&mut rig.session, &rig.fixture);
    (rig.fixture.windows_read.get() - reads, said)
}

/// What the host is told of the mark that was left behind.
fn left(rig: &Rig) -> Option<(String, (f64, f64, f64, f64))> {
    left_behind_in(&rig.session)
}

#[test]
fn a_mark_whose_window_stays_where_it_was_is_kept_however_often_it_is_looked_at() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    for _ in 0..5 {
        assert_eq!(tick(&mut rig), (1, None), "the list of windows is read once, and the window is the one that was approved");
    }
    assert_eq!(drawn(&rig), Some(SAVE));
    assert_eq!(left(&rig), None);

    // What is no move: a window that is called something else as the work goes on, and a place that differs by less than a look takes for the same place.
    rig.fixture.windows[0].title = "Saved a moment ago".into();
    rig.fixture.windows[0].x += 0.4;
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!(drawn(&rig), Some(SAVE));
    assert_eq!(left(&rig), None);
}

#[test]
fn a_window_seen_at_another_place_or_size_than_where_the_point_was_made_leaves_its_mark_behind_and_the_host_is_told_once() {
    for (what, (dx, dy, wider, taller)) in [
        ("moved to the right", (30.0, 0.0, 0.0, 0.0)),
        ("moved up", (0.0, -12.0, 0.0, 0.0)),
        ("made wider", (0.0, 0.0, 40.0, 0.0)),
        ("made lower", (0.0, 0.0, 0.0, -20.0)),
    ] {
        let mut rig = Rig::armed(false);
        point_at_save(&mut rig);
        let window = &mut rig.fixture.windows[0];
        window.x += dx;
        window.y += dy;
        window.width += wider;
        window.height += taller;

        // Nothing is asked of the window or the agent: the tick that reads the list of windows, as it does at every tick, is what finds it, and it is still the window that was approved.
        assert_eq!(tick(&mut rig), (1, None), "{what}");
        assert_eq!(drawn(&rig), None, "{what}: the mark is not left over the place that the element has left");
        assert!(rig.session.mark().is_none(), "{what}: nothing that was made for the point is kept");
        assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)), "{what}: the host is told where the mark was");

        // It is told until it is taken in, and a tick that finds no mark leaves what was found as it is.
        assert_eq!(tick(&mut rig), (1, None), "{what}");
        assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)), "{what}");
        // What is taken in for another lease is not this lease's, and the call that takes it in is the one that says so.
        assert!(!take_left_in(&mut rig.session, "lease-2"), "{what}");
        assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)), "{what}");
        assert!(take_left_in(&mut rig.session, LEASE), "{what}");
        assert_eq!(left(&rig), None, "{what}");
        assert!(!take_left_in(&mut rig.session, LEASE), "{what}: it is taken in once");
        for _ in 0..2 {
            assert_eq!(tick(&mut rig), (1, None), "{what}");
        }
        assert_eq!(left(&rig), None, "{what}: nothing is told twice");
    }
}

#[test]
fn a_mark_that_outlives_the_few_seconds_the_host_draws_it_for_is_still_left_behind_by_its_window_moving() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.clock += SHOWN_FOR_MS + 1;
    assert_eq!(drawn(&rig), None, "the host draws it no more");
    assert!(rig.session.mark().is_some(), "and what the point was made for is kept, for the ring that the strip keeps of it has no end of its own");
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)));
    assert!(rig.session.mark().is_none());
}

#[test]
fn a_point_made_after_the_window_moved_is_a_fresh_mark_and_a_late_word_of_the_old_one_does_not_take_it_off() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)));

    // The agent points at the element where it is now. What was found of the mark before is of a ring that is rung over again, and is not told after the new one.
    let reply = point_at_save(&mut rig);
    assert_eq!(reply["evidence"]["highlight"]["screen"], json!([150.0, 240.0, 80.0, 28.0]));
    assert_eq!(left(&rig), None);
    assert_eq!(drawn(&rig), Some(SAVE_MOVED));

    // The window is where the new point was made: the mark stays, however often it is looked at, and a late word that the old one was taken in changes nothing of it.
    for _ in 0..3 {
        assert_eq!(tick(&mut rig), (1, None));
    }
    assert!(!take_left_in(&mut rig.session, LEASE), "there is nothing of the old mark to take in, and the host that asks is told so");
    assert_eq!(drawn(&rig), Some(SAVE_MOVED));
    assert_eq!(left(&rig), None);

    // A point made after the window moved and before the tick that would have found it is made for where the window is: that tick finds nothing left behind.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    point_at_save(&mut rig);
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!((drawn(&rig), left(&rig)), (Some(SAVE_MOVED), None));
}

#[test]
fn a_mark_of_a_lease_that_was_paused_taken_back_or_ended_is_not_left_behind_by_a_move_after_it() {
    for end in ["pause", "stop", "revoke"] {
        let mut rig = Rig::armed(true);
        point_at_save(&mut rig);
        if end == "revoke" {
            rig.session.interlock.revoke();
        } else {
            rig.ask(rig.request(end, json!({})));
        }
        rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
        tick(&mut rig);
        assert_eq!(left(&rig), None, "after {end}");
    }

    // What was found is gone with the lease it was found for: a stop leaves nothing to tell.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    assert_eq!(tick(&mut rig), (1, None));
    assert!(left(&rig).is_some());
    stop_in(&mut rig.session, &mut rig.fixture);
    assert_eq!(left(&rig), None);
}

#[test]
fn a_window_that_is_off_the_screen_for_a_moment_keeps_its_mark_and_is_compared_once_it_is_listed_again() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);

    // Away, as when its app is hidden: the grace that a window has is the one that it had, and nothing is known of where it is while it is not listed.
    rig.fixture.windows[0].alpha = 0.0;
    for _ in 0..3 {
        assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), None);
        rig.fixture.clock += OFF_SCREEN_MS / 4;
    }
    assert_eq!(drawn(&rig), Some(SAVE));
    assert_eq!(left(&rig), None);

    // Back where it was: nothing was left behind.
    rig.fixture.windows[0].alpha = 1.0;
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!((drawn(&rig), left(&rig)), (Some(SAVE), None));

    // Away again, and back at another place: it is the same window, and when it is listed again it is seen elsewhere.
    rig.fixture.windows[0].alpha = 0.0;
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), None);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    rig.fixture.clock += OFF_SCREEN_MS / 2;
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), None);
    assert_eq!(left(&rig), None, "nothing is told of a window that is not listed");
    rig.fixture.windows[0].alpha = 1.0;
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)));
}

#[test]
fn a_window_that_was_closed_or_replaced_is_ended_as_it_was_and_leaves_no_word_of_a_mark_behind() {
    // Closed: the grace of a window that is not listed, and then the end that it has.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.windows.clear();
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), None);
    rig.fixture.clock += OFF_SCREEN_MS;
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), Some(Refusal::NoWindow.words()));
    assert_eq!(left(&rig), None);

    // Replaced: the number is another process's, which is told at once.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.windows[0].pid = FIXTURE_PID + 1;
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), Some(REPLACED_WORDS.to_string()));
    assert_eq!(left(&rig), None);

    // Replaced after it was moved: what was found of the mark is not told for a window that is not the approved one, and it is not found for one.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    rig.fixture.windows[0].pid = FIXTURE_PID + 1;
    assert_eq!(window_lost_in(&mut rig.session, &rig.fixture), Some(REPLACED_WORDS.to_string()));
    assert_eq!(left(&rig), None);
}

#[test]
fn what_cannot_prove_that_the_window_moved_is_not_taken_for_a_move() {
    // A window of the same app with the same title that stands within two points of the approved one cannot be told from it, so nothing is compared.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    let twin = Window { id: FIXTURE_WINDOW + 1, ..rig.fixture.windows[0].clone() };
    rig.fixture.windows.push(twin);
    rig.fixture.windows[0].x += 1.0;
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!((drawn(&rig), left(&rig)), (Some(SAVE), None));

    // A place that is not a number says nothing either way.
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.windows[0].x = f64::NAN;
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!((drawn(&rig), left(&rig)), (Some(SAVE), None));
    let was = Window { x: 100.0, ..rig.fixture.windows[0].clone() };
    for unknown in [Window { x: f64::NAN, ..was.clone() }, Window { y: f64::INFINITY, ..was.clone() }, Window { width: f64::NAN, ..was.clone() }] {
        assert!(!has_moved(&was, &unknown) && !has_moved(&unknown, &was), "{unknown:?}");
    }
    assert!(!has_moved(&was, &was.clone()));
    assert!(has_moved(&was, &Window { x: 101.0, ..was.clone() }));

    // A lease of a screen has no window to move, and no lease has no mark: nothing is found for either.
    let mut rig = Rig::on_screen();
    assert_eq!((tick(&mut rig).1, left(&rig)), (None, None));
    let mut session = Session::new(Arc::new(Interlock::new()));
    assert_eq!((window_lost_in(&mut session, &Fixture::new()), left_behind_in(&session)), (None, None));
}

#[test]
fn a_new_lease_starts_with_nothing_found_for_an_earlier_one() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.move_window(FIXTURE_WINDOW, 30.0);
    assert_eq!(tick(&mut rig), (1, None));
    assert!(left(&rig).is_some());

    // The earlier lease ends where the session is not told, and another is armed for the window where it stands now: what was found of the mark of the first is not told for the second.
    rig.session.interlock.stop();
    let bound = bind_in(&mut rig.session, &rig.fixture, FIXTURE_WINDOW).expect("the window is there");
    arm_in(&mut rig.session, &mut rig.fixture, Grant { lease: "lease-2".into(), ..grant(&bound, false) }).expect("armed");
    assert_eq!(left(&rig), None);
    assert_eq!(tick(&mut rig), (1, None));
    assert_eq!(left(&rig), None);
}

#[test]
fn the_host_asks_for_a_mark_that_was_left_behind_without_waiting_for_a_request_that_is_being_served() {
    let stage = Arc::new(Stage::new());
    let bound = stage.pick(STAGE_WINDOW).expect("the made-up window is picked");
    stage.arm(grant(&bound, false)).expect("armed");
    let request = |op: &str, rest: Value| {
        let mut request = json!({ "v": 1, "op": op, "thread": "thread-1", "lease": LEASE, "window": bound.window, "generation": bound.generation });
        if let (Some(into), Some(from)) = (request.as_object_mut(), rest.as_object()) {
            into.extend(from.clone());
        }
        request
    };
    let looked = stage.call(&request("preview", json!({})));
    let shown = stage.call(&request("show", json!({ "frame": looked["evidence"]["frame"], "selector": { "role": "AXButton", "label": "Save" } })));
    assert_eq!(shown["ok"], true, "{shown}");
    stage.move_window(30.0);
    assert_eq!(stage.window_lost(), None);
    assert_eq!(stage.mark_left_behind(), Some((LEASE.to_string(), SAVE)));

    // A request is being served: it holds the session, and the host is told nothing, and does not wait, for either word. It is asked again at the next tick.
    let serving = stage.run();
    let (sender, receiver) = std::sync::mpsc::channel();
    let asking = {
        let stage = stage.clone();
        std::thread::spawn(move || {
            let told = stage.mark_left_behind();
            let taken = stage.mark_left_taken(LEASE);
            let _ = sender.send((told, taken));
        })
    };
    let told = receiver.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10)));
    drop(serving);
    asking.join().expect("the host's question was asked");
    assert_eq!(told, Ok((None, false)), "the host does not wait for the request that is being served");

    // What was not taken in is still there at the next tick, and a word of another lease is not this one's to take in.
    assert_eq!(stage.mark_left_behind(), Some((LEASE.to_string(), SAVE)));
    assert!(!stage.mark_left_taken("lease-2"));
    assert_eq!(stage.mark_left_behind(), Some((LEASE.to_string(), SAVE)));
    assert!(stage.mark_left_taken(LEASE));
    assert_eq!(stage.mark_left_behind(), None);
}

#[test]
fn the_mark_cannot_outlive_a_short_remaining_grant() {
    let mut rig = Rig::armed(false);
    let remaining = SHOWN_FOR_MS / 3;
    rig.fixture.clock = rig.session.armed.as_ref().unwrap().ends_at - remaining;
    let reply = point_at_save(&mut rig);
    assert_eq!(reply["evidence"]["highlight"]["for_ms"], remaining);
    rig.fixture.clock += remaining;
    assert!(drawn(&rig).is_none());
}

#[test]
fn a_new_cover_retires_the_ring_until_a_fresh_show() {
    let mut rig = Rig::armed(false);
    point_at_save(&mut rig);
    rig.fixture.put_in_front(93, (134.0, 241.0, 6.0, 26.0), 1.0);
    assert_eq!(tick(&mut rig), (1, None));
    assert!(drawn(&rig).is_none());
    assert_eq!(left(&rig), Some((LEASE.to_string(), SAVE)));
    rig.fixture.windows.remove(0);
    tick(&mut rig);
    assert!(drawn(&rig).is_none());
    point_at_save(&mut rig);
    assert_eq!(drawn(&rig), Some(SAVE));
    assert!(rig.fixture.pressed.is_empty());
}
