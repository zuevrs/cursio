//! What a refusal of the controller says of the ring that an earlier point left on the strip.
//!
//! A point or a press that is refused because the window is not as the agent saw it, or because the element it names is not there as it named it, says that the ring of the point before it was
//! drawn for a screen that is gone: it is taken off. A refusal that is about the request (the right to work, the policy, a pause, a budget) says nothing of the place, and the ring stays.
//! The layers are those of `marks_tests`: events by hand, the real controller over a fake window, the whole bridge over a stand-in platform and the app's own wiring. The Mac's adapter has its
//! own test in `real_mac`. There is no window, input, capture or permission of this Mac in any of them.

use super::*;

/// Where the fake window draws an element that it was told no place for, and a place that it was told.
const HERE: (f64, f64, f64, f64) = (10.0, 20.0, 80.0, 24.0);
const THERE: (f64, f64, f64, f64) = (300.0, 400.0, 80.0, 24.0);

/// The refusals that say the screen is not as the agent saw it, or that the element is not there as it was named. Every other one is about the request.
const SAYS_OLD: [Code; 4] = [Code::Stale, Code::WindowGone, Code::NotFound, Code::Ambiguous];

fn at(spot: (f64, f64, f64, f64)) -> attended::Rect {
    place(spot.0, spot.1, spot.2, spot.3)
}

/// What the controller tells of a request of `op` that it did not do.
fn refusal(thread: &str, op: attended::Op, code: Code) -> attended::Event {
    attended::Event::Refused { thread: thread.to_string(), op, code, reason: "stand-in words".to_string(), frame: None }
}

fn looked(thread: &str) -> attended::Event {
    attended::Event::Looked { thread: thread.to_string() }
}

fn withdrawn(thread: &str, id: &str) -> attended::Event {
    attended::Event::Withdrawn { thread: thread.to_string(), id: id.to_string() }
}

// ---- the rule of `tell`, on events made by hand ------------------------------------------------------------------------------------

#[test]
fn a_refusal_takes_the_ring_off_only_when_it_says_the_screen_or_the_element_is_not_as_it_was() {
    let save = button("Save", Some(at(HERE)));
    for op in [attended::Op::Show, attended::Op::Act, attended::Op::Replay] {
        for code in Code::ALL {
            let mut told = Told::going(THREAD);
            told.hear(&pointed(THREAD, &save));
            told.hear(&refusal(THREAD, op, code));
            let standing = (!SAYS_OLD.contains(&code)).then(|| ring(HERE, "Save"));
            assert_eq!(told.ring(), standing, "{op:?} {code:?}");
            assert!(matches!(told.strip.step(), ui::Step::Live(_)) && told.paused().is_none(), "{op:?} {code:?}: the share goes on and nothing holds it back");
        }
    }
}

#[test]
fn a_ring_a_refusal_took_off_is_not_brought_back_and_the_next_point_rings_the_place_the_element_has_now() {
    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &button("Save", Some(at(HERE)))));
    assert_eq!(told.ring(), Some(ring(HERE, "Save")));

    // The element is somewhere else now. The agent that asks again is refused again, and nothing is rung over the place it had.
    for code in SAYS_OLD {
        told.hear(&refusal(THREAD, attended::Op::Show, code));
        assert_eq!(told.ring(), None, "{code:?}");
    }
    // The point that names the element in its new place rings that place. A point that names no place rings nothing, and what is refused after it brings no ring back.
    told.hear(&pointed(THREAD, &button("Save", Some(at(THERE)))));
    assert_eq!(told.ring(), Some(ring(THERE, "Save")));
    told.hear(&pointed(THREAD, &button("Save", None)));
    assert_eq!(told.ring(), None);
    told.hear(&refusal(THREAD, attended::Op::Show, Code::Stale));
    assert_eq!(told.ring(), None);
    // A refusal that came before does not keep the next point from being rung.
    told.hear(&pointed(THREAD, &button("Save", Some(at(HERE)))));
    assert_eq!(told.ring(), Some(ring(HERE, "Save")));
}

#[test]
fn what_comes_late_neither_brings_back_a_ring_that_was_taken_off_nor_takes_off_a_newer_one() {
    let (save, cancel) = (button("Save", Some(at(HERE))), button("Cancel", Some(at(THERE))));
    // Every kind of word that can come after a point and says nothing of where the ring stands.
    let late = |thread: &str| {
        vec![
            looked(thread),
            resumed(thread),
            ended(thread, attended::Ended::Replaced),
            refusal(thread, attended::Op::Act, Code::ViewOnly),
            refusal(thread, attended::Op::Act, Code::Denied),
            refusal(thread, attended::Op::Act, Code::Protected),
            refusal(thread, attended::Op::Act, Code::Budget),
            refusal(thread, attended::Op::Show, Code::WrongWindow),
            refusal(thread, attended::Op::Show, Code::Failed),
            attended::Event::Approved { thread: thread.to_string(), id: "gone".to_string() },
            attended::Event::Declined { thread: thread.to_string(), id: "gone".to_string() },
            withdrawn(thread, "gone"),
        ]
    };

    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &save));
    told.hear(&refusal(THREAD, attended::Op::Show, Code::Stale));
    assert_eq!(told.ring(), None);
    for event in late(THREAD) {
        told.hear(&event);
        assert_eq!(told.ring(), None, "{event:?}");
    }

    // The point that came after is the newer ring. None of the same words takes it off, and nor does what is told of another Thread, of the kinds that would.
    told.hear(&pointed(THREAD, &cancel));
    assert_eq!(told.ring(), Some(ring(THERE, "Cancel")));
    let of_another = SAYS_OLD.map(|code| refusal(OTHER, attended::Op::Show, code));
    for event in late(THREAD).into_iter().chain(late(OTHER)).chain(of_another) {
        told.hear(&event);
        assert_eq!(told.ring(), Some(ring(THERE, "Cancel")), "{event:?}");
    }
}

#[test]
fn a_refusal_that_takes_the_ring_off_leaves_the_question_that_waits_for_the_person() {
    let (save, delete) = (button("Save", Some(at(HERE))), button("Delete", Some(at(THERE))));
    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &save));
    told.hear(&approval(THREAD, "ask-1", &delete));
    let asked = told.asked().map(|ask| (ask.id, ask.target.label));
    assert!(asked.is_some(), "the person is asked");

    told.hear(&refusal(THREAD, attended::Op::Act, Code::Stale));
    assert_eq!(told.ring(), None);
    assert_eq!(told.asked().map(|ask| (ask.id, ask.target.label)), asked, "a question is the controller's to take back, and it says so");
    told.hear(&withdrawn(THREAD, "ask-1"));
    assert!(told.asked().is_none(), "the bridge still knew the question by the controller's id");
}

#[test]
fn a_refusal_changes_nothing_on_a_strip_that_is_held_back_or_is_over_or_shares_nothing() {
    let save = button("Save", Some(at(HERE)));
    // Held back: the ring went with the pause, and what is refused after it neither rings nor lets the share go on.
    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &save));
    told.hear(&held(THREAD, attended::Pause::Person));
    for code in SAYS_OLD.into_iter().chain([Code::Paused]) {
        told.hear(&refusal(THREAD, attended::Op::Show, code));
        assert_eq!((told.ring(), told.paused()), (None, Some(ui::PauseWhy::Person)), "{code:?}");
    }
    // Over: a late word of a share that was stopped changes nothing.
    told.hear(&ended(THREAD, attended::Ended::Stopped));
    let over = shape(told.strip.step());
    for code in SAYS_OLD {
        told.hear(&refusal(THREAD, attended::Op::Show, code));
        assert_eq!(shape(told.strip.step()), over, "{code:?}");
    }
    // A strip that shares nothing is not the strip of the Thread that was refused.
    let mut idle = Told { strip: ui::Ui::new(), asks: Asks::default() };
    idle.hear(&refusal(THREAD, attended::Op::Show, Code::Stale));
    assert_eq!(shape(idle.strip.step()), "not shared");
}

// ---- the real controller over a fake window, joined to a strip ---------------------------------------------------------------------

#[test]
fn a_point_for_a_screen_whose_element_moved_leaves_no_ring_over_the_place_it_had_and_the_point_after_a_look_rings_the_place_it_has() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // A new layout puts Save somewhere else, and the agent, which holds the look from before it, points at it again.
    joined.rig.fake.without("Save");
    joined.rig.fake.add(Element::new("button", "Save").within("toolbar", "Main").at(THERE.0, THERE.1));
    joined.rig.fake.change();
    let stale = joined.show(&frame, "Save");
    assert_eq!((stale["ok"].clone(), code(&stale)), (json!(false), "stale"), "{stale}");
    assert_eq!(joined.ring(), None, "the ring of the point before is not left over the place that Save had");
    assert_eq!(joined.rig.fake.shown(), vec!["Save".to_string()], "the window was asked to point only the once");

    // A look rings nothing, and the point after it rings where Save is now.
    let frame = joined.look();
    assert_eq!(joined.ring(), None);
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
    let told: Vec<&str> = joined.rig.told().iter().map(word).collect();
    assert_eq!(told, ["lent", "looked", "pointed", "refused", "looked", "pointed"]);
}

#[test]
fn an_element_that_is_gone_or_is_there_twice_is_refused_and_leaves_no_ring_and_one_that_is_back_is_rung_where_it_is() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // A fresh build has no Save any more: the agent is told there is none, and the ring is not left over what is there in its place.
    joined.rig.fake.without("Save");
    joined.rig.fake.change();
    let gone = joined.show(&frame, "Save");
    assert_eq!((gone["ok"].clone(), code(&gone)), (json!(false), "not_found"), "{gone}");
    assert_eq!(joined.ring(), None);
    joined.look();
    assert_eq!(joined.ring(), None, "a look does not bring a ring back");

    // It is back under the same name in another place, and it is rung there.
    joined.rig.fake.add(Element::new("button", "Save").within("toolbar", "Main").at(THERE.0, THERE.1));
    joined.rig.fake.change();
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));

    // A second one with the same name comes: which is meant is not known, and the ring of the first is not left standing as if it were.
    joined.rig.fake.add(Element::new("button", "Save").within("toolbar", "Main").at(500.0, 400.0));
    joined.rig.fake.change();
    let frame = joined.look();
    let twice = joined.show(&frame, "Save");
    assert_eq!((twice["ok"].clone(), code(&twice)), (json!(false), "ambiguous"), "{twice}");
    assert_eq!(joined.ring(), None);
    assert_eq!(joined.rig.fake.shown(), vec!["Save".to_string(), "Save".to_string()], "the window was asked to point only at what was one element");
}

#[test]
fn a_refusal_that_says_nothing_of_the_screen_leaves_the_ring_where_it_is() {
    // A lease for looking: a press is refused for that, and the ring of the point that was made stays. So does the question for the right to work.
    let joined = Joined::new(Authority::View);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    let pressed = joined.click(&frame, "Save");
    assert_eq!(code(&pressed), "view_only", "{pressed}");
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));
    assert_eq!(joined.asked().map(|ask| ask.kind), Some(ui::AskKind::Work));
    // Pointing at the same element again is the same ring.
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // The policy says no to a press, and a password is typed by the person: neither says that the screen is another one.
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    *joined.rig.verdict.locked() = Response::no(Code::Denied, "the policy does not allow this");
    let denied = joined.click(&frame, "Delete");
    assert_eq!(code(&denied), "denied", "{denied}");
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));
    *joined.rig.verdict.locked() = Response::yes("allowed");
    let typed = joined.rig.act(THREAD, &joined.grant, &frame, json!({ "role": "textfield", "name": "Password" }), json!({ "kind": "type", "text": "x" }));
    assert_eq!(code(&typed), "protected", "{typed}");
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));
    assert!(joined.rig.fake.typed().is_empty() && joined.rig.fake.clicks().is_empty(), "nothing was done in the window");
}

#[test]
fn the_ring_of_an_element_the_person_said_no_to_stays_while_the_screen_is_as_it_was_and_goes_when_it_is_not() {
    let (joined, _) = Joined::guarded(Fake::new("Fixture"), Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Delete")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Delete")));

    // The press is put to the person, who says no: the ring of the element stays, and asking again is refused for that answer.
    let waits = joined.click(&frame, "Delete");
    assert_eq!(code(&waits), "needs_approval", "{waits}");
    joined.answers(false);
    assert!(joined.asked().is_none());
    assert_eq!(joined.ring(), Some(ring(HERE, "Delete")));
    let again = joined.click(&frame, "Delete");
    assert_eq!(code(&again), "denied", "{again}");
    assert_eq!(joined.ring(), Some(ring(HERE, "Delete")));

    // The screen is another one: the no does not stand, and the ring does not either.
    joined.rig.fake.change();
    let old = joined.click(&frame, "Delete");
    assert_eq!(code(&old), "stale", "{old}");
    assert_eq!(joined.ring(), None);
    assert!(joined.rig.fake.clicks().is_empty(), "nothing was pressed");
}

#[test]
fn a_share_that_ran_out_leaves_no_ring_and_what_is_told_after_its_end_changes_nothing() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    joined.rig.wait(60_001);
    let late = joined.show(&frame, "Save");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "expired"), "{late}");
    assert!(matches!(joined.step(), ui::Step::Ended(_)), "{:?}", joined.step());
    assert_eq!(joined.ring(), None);
    let told: Vec<&str> = joined.rig.told().iter().map(word).collect();
    assert_eq!(told, ["lent", "looked", "pointed", "ended", "refused"]);

    // A point that was on its way when it ran out is not rung on a share that is over, and neither is one that follows a refusal.
    joined.told.locked().hear(&pointed(THREAD, &button("Save", Some(at(HERE)))));
    joined.told.locked().hear(&refusal(THREAD, attended::Op::Show, Code::Stale));
    assert_eq!(joined.ring(), None);
    assert!(matches!(joined.step(), ui::Step::Ended(_)));
}

#[test]
fn after_a_pause_and_a_go_on_the_old_look_is_refused_and_rings_nothing_and_the_ring_that_follows_is_left_by_what_says_nothing_of_the_screen() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);

    // The person pauses: the ring goes, and the agent's point is refused for the pause.
    joined.rig.ask(&Asker::new(THREAD, Caller::Person), json!({ "v": 1, "op": "pause" }));
    assert_eq!((joined.ring(), joined.paused()), (None, Some(ui::PauseWhy::Person)));
    let held = joined.show(&frame, "Save");
    assert_eq!(code(&held), "paused", "{held}");
    assert_eq!((joined.ring(), joined.paused()), (None, Some(ui::PauseWhy::Person)));

    // The share goes on bare: the look from before the pause is refused as old and rings nothing.
    joined.rig.controller.resume(THREAD).expect("goes on");
    let old = joined.show(&frame, "Save");
    assert_eq!(code(&old), "stale", "{old}");
    assert_eq!((joined.ring(), joined.paused()), (None, None));

    // A look and a point after it ring, and a refusal that is about the request leaves that ring where it is.
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));
    *joined.rig.verdict.locked() = Response::no(Code::Denied, "the policy does not allow this");
    let denied = joined.click(&frame, "Delete");
    assert_eq!(code(&denied), "denied", "{denied}");
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // Work that is done takes it off, and the press that is made again with the look from before it is refused as old and rings nothing.
    *joined.rig.verdict.locked() = Response::yes("allowed");
    assert_eq!(joined.click(&frame, "Delete")["ok"], true);
    assert_eq!(joined.ring(), None);
    let again = joined.click(&frame, "Delete");
    assert_eq!(code(&again), "stale", "{again}");
    assert_eq!(joined.ring(), None);
}

// ---- the whole bridge, and the app's own wiring ------------------------------------------------------------------------------------

#[test]
fn the_bridge_takes_the_ring_off_for_the_stale_refusal_it_hears_from_the_controller_and_keeps_it_for_a_press_a_lease_for_looking_cannot_make() {
    let scene = scene();
    scene.bridge.request(scene.share());
    let lent = scene.open.live.controller().lease_facts(THREAD).expect("the window is lent to this Thread");
    let agent = |request: Value| scene.open.live.controller().handle(&Asker::new(THREAD, Caller::Agent), &request);
    let show = |frame: &str| {
        json!({
            "v": 1, "op": "show", "thread": THREAD, "lease": lent.id, "window": lent.window, "generation": lent.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" },
        })
    };
    let press = |frame: &str| {
        json!({
            "v": 1, "op": "act", "thread": THREAD, "lease": lent.id, "window": lent.window, "generation": lent.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" }, "action": { "kind": "click" },
        })
    };

    scene.bridge.heard(&pointed(THREAD, &button("Save", Some(at(HERE)))));
    assert_eq!(scene.marking(), Some(ring(HERE, "Save")));

    // The lease is for looking: the press is refused for that, which is nothing about the screen.
    let pressed = agent(press("f1.0"));
    assert_eq!((pressed["ok"].clone(), code(&pressed)), (json!(false), "view_only"), "{pressed}");
    assert_eq!(scene.marking(), Some(ring(HERE, "Save")));

    // The agent has not looked since the lease began, so the look that it names is not the one it was given: the point is refused as old, and the ring goes.
    let old = agent(show("f1.0"));
    assert_eq!((old["ok"].clone(), code(&old)), (json!(false), "stale"), "{old}");
    assert_eq!(scene.marking(), None);

    // The same word again, with nothing rung, changes nothing, and the point that follows is rung.
    scene.bridge.heard(&refusal(THREAD, attended::Op::Show, Code::Stale));
    assert_eq!(scene.marking(), None);
    scene.bridge.heard(&pointed(THREAD, &button("Save", Some(at(THERE)))));
    assert_eq!(scene.marking(), Some(ring(THERE, "Save")));
}

#[test]
fn a_ring_is_gone_when_the_person_turns_to_another_thread_and_it_stays_gone_when_they_come_back() {
    let wired = wired();
    ui::with(|strip| strip.choose(THREAD, recipient(), window(), ui::Asked::Person)).expect("a window may be chosen");
    assert!(wired.press(ui::Intent::Share));
    // The stand-in platform names no place for a point, so the ring is put on as the bridge puts it on.
    ui::with(|strip| strip.apply(ui::Event::Marked(ring(HERE, "Save"))));
    assert_eq!(wired.live().marking, Some(ring(HERE, "Save")));

    // The person turns to another Thread: the station holds the share still, and the ring of the agent's point goes with it.
    wired.station.select(Some(OTHER));
    run_all(&wired.queue);
    let live = wired.live();
    assert_eq!((live.marking, live.paused), (None, Some(ui::PauseWhy::Person)));

    // The agent is refused while it is held. Coming back does not let it go on, and nothing is rung: going on is the person's to say.
    let (held, _) = wired.call(json!({ "op": "preview" }));
    assert_eq!(held["ok"], false, "{held}");
    wired.station.select(Some(THREAD));
    run_all(&wired.queue);
    let live = wired.live();
    assert_eq!((live.marking, live.paused), (None, Some(ui::PauseWhy::Person)));
    assert!(wired.press(ui::Intent::Resume));
    let live = wired.live();
    assert_eq!((live.marking, live.paused), (None, None));
}
