//! What a refusal says of the ring when the screen it is about is not the one the ring was drawn for.
//!
//! The ring of a point is drawn for the screen the point named. A request that names an older screen than that, and is refused for it, says that screen is old and says nothing of a ring drawn
//! after it: the request came late. A refusal of the screen the ring was drawn for, or of any screen once the controller holds another than the ring's, is about the ring, and it goes. What the
//! person's own hands do to a window that moves is told to the controller as the pause it is, and the ring goes with that; a target that moves with no hand and no request has no word to
//! tell it by. The layers are those of `marks_tests`: events by hand, in the order a late word can come in; the real controller over a fake window, joined to a strip; the whole bridge; and the
//! Mac's own adapter over a made-up window, in `real_mac`. There is no window, input, capture or permission of this Mac in any of them.

use super::*;

/// Where the fake window draws an element that was told no other place, and a place that it was told.
const HERE: (f64, f64, f64, f64) = (10.0, 20.0, 80.0, 24.0);
const THERE: (f64, f64, f64, f64) = (300.0, 400.0, 80.0, 24.0);

/// The refusals that say a screen is old, or that the element is not there as it was named.
const SAYS_OLD: [Code; 4] = [Code::Stale, Code::WindowGone, Code::NotFound, Code::Ambiguous];

fn at(spot: (f64, f64, f64, f64)) -> attended::Rect {
    place(spot.0, spot.1, spot.2, spot.3)
}

/// A point at `target` that named the screen `frame`.
fn pointed_in(thread: &str, target: &attended::Target, frame: &str) -> attended::Event {
    attended::Event::Pointed { thread: thread.to_string(), target: target.clone(), frame: Some(frame.to_string()) }
}

/// A request that named the screen `frame` (or none) and was refused with `code`.
fn refused_on(thread: &str, code: Code, frame: Option<&str>) -> attended::Event {
    attended::Event::Refused { thread: thread.to_string(), op: attended::Op::Show, code, reason: "stand-in words".to_string(), frame: frame.map(str::to_string) }
}

// ---- the rule of `tell`, on events made by hand, in the order a late word can come in -----------------------------------------------

#[test]
fn a_refusal_of_an_older_screen_that_comes_after_a_newer_point_leaves_the_ring_of_the_newer_point() {
    let (save, cancel) = (button("Save", Some(at(HERE))), button("Cancel", Some(at(THERE))));
    for code in SAYS_OLD {
        let mut told = Told::going(THREAD);
        told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));
        // The element is somewhere else on the next screen, and the agent points at it there. The controller holds that screen from then on.
        told.hear_held(&pointed_in(THREAD, &cancel, "f2"), Some("f2"));
        assert_eq!(told.ring(), Some(ring(THERE, "Cancel")), "{code:?}");

        // The refusal of a request that was made on the screen before comes after it, however late, and however many times.
        for _ in 0..2 {
            told.hear_held(&refused_on(THREAD, code, Some("f1")), Some("f2"));
            assert_eq!(told.ring(), Some(ring(THERE, "Cancel")), "{code:?}");
        }
        assert!(matches!(told.strip.step(), ui::Step::Live(_)) && told.paused().is_none(), "{code:?}: the share goes on as it was");
    }
}

#[test]
fn a_refusal_of_the_screen_the_ring_was_drawn_for_takes_it_off_and_so_does_one_once_the_controller_holds_another() {
    let save = button("Save", Some(at(HERE)));
    for code in SAYS_OLD {
        // The screen of the ring is the one that was refused: the element was seen there, and it is not as it was.
        let mut told = Told::going(THREAD);
        told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));
        told.hear_held(&refused_on(THREAD, code, Some("f1")), Some("f1"));
        assert_eq!(told.ring(), None, "{code:?}");

        // The controller has seen the screen again since the ring was drawn, and holds f2: the ring is of a screen that is gone, whichever screen the refusal is of.
        for named in [Some("f1"), Some("f2"), Some("f0"), None] {
            let mut told = Told::going(THREAD);
            told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));
            told.hear_held(&refused_on(THREAD, code, named), Some("f2"));
            assert_eq!(told.ring(), None, "{code:?} naming {named:?}");
        }
    }
}

#[test]
fn a_refusal_that_names_no_screen_leaves_a_ring_of_the_screen_held_and_one_that_cannot_be_weighed_takes_it_off() {
    let save = button("Save", Some(at(HERE)));
    // A request that did not say what it had seen says nothing of the ring.
    let mut told = Told::going(THREAD);
    told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));
    told.hear_held(&refused_on(THREAD, Code::Stale, None), Some("f1"));
    assert_eq!(told.ring(), Some(ring(HERE, "Save")));

    // Where the screen the ring was drawn for, or the one the controller holds, is not known, the two cannot be weighed, and the ring goes as it did before a refusal named a screen.
    for (drawn, held) in [(Some("f1"), None), (None, Some("f1")), (None, None)] {
        let mut told = Told::going(THREAD);
        told.hear_held(&attended::Event::Pointed { thread: THREAD.to_string(), target: save.clone(), frame: drawn.map(str::to_string) }, held);
        assert_eq!(told.ring(), Some(ring(HERE, "Save")), "{drawn:?} {held:?}");
        told.hear_held(&refused_on(THREAD, Code::Stale, Some("f0")), held);
        assert_eq!(told.ring(), None, "{drawn:?} {held:?}");
    }
}

#[test]
fn what_the_ring_was_drawn_for_is_forgotten_with_the_ring_and_a_late_word_after_it_changes_nothing() {
    let (save, cancel) = (button("Save", Some(at(HERE))), button("Cancel", Some(at(THERE))));
    let mut told = Told::going(THREAD);
    told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));

    // Work that is done and a pause each take the ring off. A refusal of the screen it was drawn for, after them, rings nothing and brings nothing back.
    for taken_off in [worked(THREAD, &save), held(THREAD, attended::Pause::Person)] {
        told.hear_held(&taken_off, Some("f1"));
        assert_eq!(told.ring(), None, "{taken_off:?}");
        told.hear_held(&refused_on(THREAD, Code::Stale, Some("f1")), Some("f1"));
        assert_eq!(told.ring(), None, "{taken_off:?}");
        told.hear_held(&resumed(THREAD), Some("f1"));
        told.hear_held(&pointed_in(THREAD, &save, "f1"), Some("f1"));
        assert_eq!(told.ring(), Some(ring(HERE, "Save")), "a point after it is rung again");
    }

    // A point that names no place takes the ring off, and a point that names a place on the screen after it is the one that the refusals are weighed against.
    told.hear_held(&pointed_in(THREAD, &button("Save", None), "f1"), Some("f1"));
    assert_eq!(told.ring(), None);
    told.hear_held(&pointed_in(THREAD, &cancel, "f3"), Some("f3"));
    told.hear_held(&refused_on(THREAD, Code::Ambiguous, Some("f1")), Some("f3"));
    assert_eq!(told.ring(), Some(ring(THERE, "Cancel")));
    told.hear_held(&refused_on(THREAD, Code::Ambiguous, Some("f3")), Some("f3"));
    assert_eq!(told.ring(), None);
}

// ---- the real controller over a fake window, joined to a strip -----------------------------------------------------------------------

/// A new layout puts Save somewhere else, as the screen: another frame.
fn save_moves_to_there(joined: &Joined) {
    joined.rig.fake.without("Save");
    joined.rig.fake.add(Element::new("button", "Save").within("toolbar", "Main").at(THERE.0, THERE.1));
    joined.rig.fake.change();
}

#[test]
fn a_request_made_on_the_look_before_the_element_moved_is_refused_late_and_leaves_the_ring_the_new_look_made() {
    let joined = Joined::new(Authority::Do);
    let old = joined.look();
    assert_eq!(joined.show(&old, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // The element moves and nothing is asked of the window while it does. The agent looks at the new layout and points at Save where it is now: the ring of the new look.
    save_moves_to_there(&joined);
    let fresh = joined.look();
    assert_ne!(fresh, old, "the new layout is another screen");
    assert_eq!(joined.show(&fresh, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));

    // A request that was made on the look before it is refused, late, as one of a screen that is old. That says nothing of the ring that the new look made.
    let late = joined.show(&old, "Save");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "stale"), "{late}");
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
    let late = joined.click(&old, "Save");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "stale"), "{late}");
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
    assert!(joined.rig.fake.clicks().is_empty(), "nothing was pressed");
    let told: Vec<&str> = joined.rig.told().iter().map(word).collect();
    assert_eq!(told, ["lent", "looked", "pointed", "looked", "pointed", "refused", "refused"]);

    // The screen changes again, and the press that names the screen of the ring is refused as the window sees it: that one is about the ring, and it goes.
    joined.rig.fake.change();
    let stale = joined.click(&fresh, "Save");
    assert_eq!((stale["ok"].clone(), code(&stale)), (json!(false), "stale"), "{stale}");
    assert_eq!(joined.ring(), None);
    assert!(joined.rig.fake.clicks().is_empty(), "nothing was pressed");
}

#[test]
fn a_point_after_the_element_moved_replaces_the_ring_and_what_was_refused_before_it_does_not_take_the_new_one_off() {
    let joined = Joined::new(Authority::Do);
    let old = joined.look();
    assert_eq!(joined.show(&old, "Save")["ok"], true);

    // The agent presses with the look it has, after the layout changed: it is refused as the window sees it, which is about the ring of the point before, and that goes.
    save_moves_to_there(&joined);
    let refused = joined.click(&old, "Save");
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "stale"), "{refused}");
    assert_eq!(joined.ring(), None);

    // The look after it and the point after the look ring the place the element has now, once, and a repeat of what was refused changes nothing of it.
    let fresh = joined.look();
    assert_eq!(joined.show(&fresh, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
    for _ in 0..2 {
        let again = joined.click(&old, "Save");
        assert_eq!(code(&again), "stale", "{again}");
        assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
    }
    // Pointing at it again, on the same screen, is the same ring.
    assert_eq!(joined.show(&fresh, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
}

#[test]
fn a_window_the_person_moves_with_their_hands_loses_the_ring_with_the_hold_and_the_point_after_going_on_rings_where_the_element_is() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));

    // The window is dragged: the element is at another place and the screen is the one that was seen, for a window's own place is not in what it says of itself. No request is made.
    joined.rig.fake.without("Save");
    joined.rig.fake.add(Element::new("button", "Save").within("toolbar", "Main").at(THERE.0, THERE.1));
    // The edge of what is known: no word of the platform tells the controller that a window moved, so with no hand and no request the ring stands where it was drawn. When one does, this
    // line is the one to mend to no ring.
    assert_eq!(joined.ring(), Some(ring(HERE, "Save")));
    // What tells the controller is the person's hand, and the hold takes the ring with it.
    assert!(joined.rig.controller.signal(Signal::ManualInput), "the hand holds the lease back");
    assert_eq!((joined.ring(), joined.paused()), (None, Some(ui::PauseWhy::Typing)));

    // Going on is the person's. Nothing is rung for the place the element had, or for the one it has, until the agent points; and what is refused after the hold is not a ring.
    joined.rig.controller.resume(THREAD).expect("goes on");
    assert_eq!((joined.ring(), joined.paused()), (None, None));
    let old = joined.show(&frame, "Save");
    assert_eq!(code(&old), "stale", "{old}");
    assert_eq!(joined.ring(), None);
    let frame = joined.look();
    assert_eq!(joined.ring(), None);
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring(THERE, "Save")));
}

// ---- the whole bridge ------------------------------------------------------------------------------------------------------------

#[test]
fn the_bridge_weighs_a_refusal_of_an_old_screen_against_the_screen_the_controller_holds_when_it_hears_it() {
    let scene = scene();
    scene.bridge.request(scene.share());
    let (frame, _) = scene.look("Save");
    let frame = frame.as_str().expect("a frame is a word").to_string();
    let lent = scene.open.live.controller().lease_facts(THREAD).expect("the window is lent to this Thread");
    assert_eq!(lent.frame.as_deref(), Some(frame.as_str()), "the controller holds the screen the agent was given");
    let agent = |request: Value| scene.open.live.controller().handle(&Asker::new(THREAD, Caller::Agent), &request);
    let show = |frame: &str| {
        json!({
            "v": 1, "op": "show", "thread": THREAD, "lease": lent.id, "window": lent.window, "generation": lent.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" },
        })
    };

    // The stand-in platform names no place for a point, so the ring of a point on the screen that is held is put on as the controller would tell it.
    let save = button("Save", Some(at(HERE)));
    scene.bridge.heard(&pointed_in(THREAD, &save, &frame));
    assert_eq!(scene.marking(), Some(ring(HERE, "Save")));

    // A request made on a look before it is refused by the controller itself, as one of a screen that is old, and the bridge hears that: the ring is of the screen the controller holds.
    let late = agent(show("f0.0"));
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "stale"), "{late}");
    assert!(scene.told.locked().iter().any(|(word, _)| *word == "refused"), "the controller told of the refusal: {:?}", scene.told.locked());
    assert_eq!(scene.marking(), Some(ring(HERE, "Save")));
    for _ in 0..2 {
        scene.bridge.heard(&refused_on(THREAD, Code::Stale, Some("f0.0")));
        assert_eq!(scene.marking(), Some(ring(HERE, "Save")));
    }

    // The same word about the screen the ring was drawn for takes it off, and then nothing of an older screen puts anything back.
    scene.bridge.heard(&refused_on(THREAD, Code::Stale, Some(frame.as_str())));
    assert_eq!(scene.marking(), None);
    scene.bridge.heard(&refused_on(THREAD, Code::Stale, Some("f0.0")));
    assert_eq!(scene.marking(), None);

    // A refusal that is none of the screen's is none of the ring's, whatever it names.
    scene.bridge.heard(&pointed_in(THREAD, &save, &frame));
    scene.bridge.heard(&refused_on(THREAD, Code::Denied, Some(frame.as_str())));
    assert_eq!(scene.marking(), Some(ring(HERE, "Save")));
}
