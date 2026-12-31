//! What the strip does with the outlines it drew for the window of the share when the window is seen elsewhere than it stood, whoever moved it (`tell_moved`, `Bridge::window_moved`): the ring of a
//! point and the outline of a question that waits for the person go if they were drawn while the window stood at another place, with no request of the agent after the move. What was drawn once the window
//! stood where it stands, what no place was known for, the question itself, a pause of the person's and the strip of another Thread stay. The layers are those of `marks_tests`: events by hand, and the
//! whole bridge over an open assembly with a stand-in platform whose window the test moves and the tick finds. There is no window, input or capture of this Mac in any of them.

use super::*;

/// Where the window of the share stands, `x` points from the left edge, and where the buttons of the fake window are drawn.
fn stood(x: f64) -> attended::Rect {
    place(x, 80.0, 400.0, 300.0)
}

const SAVE_AT: (f64, f64, f64, f64) = (10.0, 20.0, 80.0, 24.0);
const CANCEL_AT: (f64, f64, f64, f64) = (300.0, 20.0, 80.0, 24.0);

fn save() -> attended::Target {
    button("Save", Some(place(SAVE_AT.0, SAVE_AT.1, SAVE_AT.2, SAVE_AT.3)))
}

fn cancel() -> attended::Target {
    button("Cancel", Some(place(CANCEL_AT.0, CANCEL_AT.1, CANCEL_AT.2, CANCEL_AT.3)))
}

/// A strip whose share goes on for `owner`, over which a point and a question were drawn while the window stood at `was`.
fn drawn_at(owner: &str, was: Option<attended::Rect>) -> Told {
    let mut told = Told::going(owner);
    told.asks.window_at = was;
    told.hear(&pointed(owner, &save()));
    told.hear(&approval(owner, "a1", &save()));
    told
}

#[test]
fn a_move_takes_off_the_ring_and_the_outline_of_the_question_drawn_for_the_old_place_and_the_question_stays() {
    let mut told = drawn_at(THREAD, Some(stood(0.0)));
    let question = told.asked().expect("a question stands");
    assert_eq!(told.ring(), Some(ring(SAVE_AT, "Save")));
    assert_eq!(question.target.rect, ui::Rect::new(SAVE_AT.0, SAVE_AT.1, SAVE_AT.2, SAVE_AT.3));

    tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(250.0));
    assert_eq!(told.ring(), None);
    assert_eq!(told.asks.ring, None);
    // The question waits for the person and is answered as it was: only what was drawn over the old place is off, and it is told once.
    let mut kept = question.clone();
    kept.target.rect = ui::Rect::default();
    assert_eq!(told.asked(), Some(kept.clone()));
    assert_eq!(told.asks.ask_at, None);
    tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(250.0));
    assert_eq!(told.asked(), Some(kept));
    assert!(matches!(told.strip.step(), ui::Step::Live(_)) && told.paused().is_none(), "the share goes on as it was");
}

#[test]
fn what_was_drawn_once_the_window_stood_where_it_stands_or_for_no_known_place_is_left_by_the_word_of_a_move() {
    // Drawn while the window stood at the place that the word names: a word that comes late, however often, says nothing of it, and half a point is the platform's rounding.
    let mut told = drawn_at(THREAD, Some(stood(250.0)));
    let (ringing, asking) = (told.ring(), told.asked());
    assert!(ringing.is_some() && asking.is_some());
    for now in [stood(250.0), stood(250.4), stood(250.0)] {
        tell_moved(&mut told.strip, &mut told.asks, THREAD, now);
        assert_eq!((told.ring(), told.asked()), (ringing.clone(), asking.clone()));
    }

    // The platform did not say where the window stood as they were drawn: nothing says they are old.
    let mut unknown = drawn_at(THREAD, None);
    let (ringing, asking) = (unknown.ring(), unknown.asked());
    tell_moved(&mut unknown.strip, &mut unknown.asks, THREAD, stood(250.0));
    assert_eq!((unknown.ring(), unknown.asked()), (ringing, asking));

    // The strip of another Thread is no word's of this one, and a strip that is over keeps how it ended.
    let mut theirs = drawn_at(OTHER, Some(stood(0.0)));
    let (ringing, asking) = (theirs.ring(), theirs.asked());
    tell_moved(&mut theirs.strip, &mut theirs.asks, THREAD, stood(250.0));
    assert_eq!((theirs.ring(), theirs.asked()), (ringing, asking));
    let mut over = drawn_at(THREAD, Some(stood(0.0)));
    over.hear(&ended(THREAD, attended::Ended::Stopped));
    let how = over.strip.step().clone();
    tell_moved(&mut over.strip, &mut over.asks, THREAD, stood(250.0));
    assert_eq!(*over.strip.step(), how);
}

#[test]
fn a_ring_drawn_after_the_move_is_a_fresh_mark_and_a_late_word_of_the_move_does_not_take_it_off() {
    let mut told = drawn_at(THREAD, Some(stood(0.0)));
    tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(250.0));
    assert_eq!(told.ring(), None);

    // The agent points at the element where it is now, with the window standing at the place it was moved to: that ring is the one that stands, and the word of the move that came before it is old.
    told.asks.window_at = Some(stood(250.0));
    told.hear(&pointed(THREAD, &cancel()));
    for _ in 0..2 {
        tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(250.0));
        assert_eq!(told.ring(), Some(ring(CANCEL_AT, "Cancel")));
    }
    // A move after it is a move of its own, and takes this ring off as it did the first.
    tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(500.0));
    assert_eq!(told.ring(), None);
}

#[test]
fn a_pause_of_the_persons_stays_a_pause_and_a_move_after_it_draws_and_brings_back_nothing() {
    // The person's hands on the window, and the person's own press of Pause.
    for why in [attended::Pause::Manual, attended::Pause::Person] {
        let mut told = drawn_at(THREAD, Some(stood(0.0)));
        told.hear(&held(THREAD, why));
        let paused = told.paused();
        assert!(paused.is_some() && told.ring().is_none() && told.asked().is_none(), "{why:?}: the hold drops what stood");

        tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(250.0));
        assert_eq!(told.paused(), paused, "{why:?}");
        assert!(told.ring().is_none() && told.asked().is_none(), "{why:?}");

        // What the agent points at while the share is held is not drawn, and a move does not let it go: going on is the person's own press.
        told.asks.window_at = Some(stood(250.0));
        told.hear(&pointed(THREAD, &cancel()));
        tell_moved(&mut told.strip, &mut told.asks, THREAD, stood(500.0));
        assert_eq!((told.paused(), told.ring()), (paused, None), "{why:?}");
        // Moving the window cannot stand in for the person's Resume.
        told.intend_resume();
        told.hear(&resumed(THREAD));
        assert_eq!(told.paused(), None, "{why:?}");
    }
}

#[test]
fn a_window_that_something_else_moves_takes_its_ring_and_outline_off_at_the_next_tick_and_nothing_is_asked_of_the_agent() {
    let scene = scene();
    *scene.open.machine.place.locked() = Some(stood(0.0));
    scene.bridge.request(scene.share());
    scene.bridge.heard(&pointed(THREAD, &save()));
    scene.bridge.heard(&approval(THREAD, "a1", &save()));
    let question = scene.strip.live().asking.expect("a question stands");
    assert_eq!(scene.marking(), Some(ring(SAVE_AT, "Save")));
    assert_eq!(question.target.rect, ui::Rect::new(SAVE_AT.0, SAVE_AT.1, SAVE_AT.2, SAVE_AT.3));
    let lease = scene.open.live.controller().lease_of(THREAD);
    let asked = scene.open.machine.asked.locked().len();

    // The window stands where it stood: the tick leaves what is drawn as it is.
    scene.open.live.poll();
    scene.open.live.poll();
    assert_eq!(scene.marking(), Some(ring(SAVE_AT, "Save")));
    assert_eq!(scene.strip.live().asking, Some(question.clone()));

    // Something else moves the window: the agent asked for nothing and the person's hands were not on it, and the tick finds that it is elsewhere.
    *scene.open.machine.place.locked() = Some(stood(250.0));
    scene.open.live.poll();
    assert_eq!(scene.marking(), None, "the ring over the old place is off");
    let mut kept = question.clone();
    kept.target.rect = ui::Rect::default();
    assert_eq!(scene.strip.live().asking, Some(kept), "the question waits for the person, and its outline is off");
    assert_eq!(scene.strip.live().paused, None);
    assert_eq!(scene.open.live.controller().lease_of(THREAD), lease, "the lease goes on");
    assert_eq!(scene.open.machine.asked.locked().len(), asked, "the platform's adapter was asked for nothing");

    // The agent points at the element where it is now: a fresh mark, and neither the ticks after it nor a late word of the move take it off.
    scene.bridge.heard(&pointed(THREAD, &cancel()));
    scene.open.live.poll();
    scene.open.live.poll();
    scene.bridge.window_moved(THREAD, stood(250.0));
    assert_eq!(scene.marking(), Some(ring(CANCEL_AT, "Cancel")));
}

#[test]
fn a_window_that_moves_before_the_first_tick_of_a_share_takes_its_ring_and_outline_off_at_that_tick_where_the_platform_says_where_it_stands_only_once_armed() {
    let scene = scene();
    // The platform says nothing of a window that is only picked, and says where it stands once it is armed for the share: that is the place that the share began at, and no tick has come yet.
    let machine = Arc::downgrade(&scene.open.machine);
    *scene.open.machine.during_arm.locked() = Some(Arc::new(move || {
        if let Some(machine) = machine.upgrade() {
            *machine.place.locked() = Some(stood(0.0));
        }
    }));
    scene.bridge.request(scene.share());
    scene.bridge.heard(&pointed(THREAD, &save()));
    scene.bridge.heard(&approval(THREAD, "a1", &save()));
    let question = scene.strip.live().asking.expect("a question stands");
    assert_eq!(scene.marking(), Some(ring(SAVE_AT, "Save")));

    // Something moves the window as soon as the share is made and before any tick has come: the first tick finds it, takes off what was drawn for the place it had, and the question waits as it was.
    *scene.open.machine.place.locked() = Some(stood(250.0));
    scene.open.live.poll();
    assert_eq!(scene.marking(), None, "the ring over the old place is off at the first tick");
    let mut kept = question.clone();
    kept.target.rect = ui::Rect::default();
    assert_eq!(scene.strip.live().asking, Some(kept), "the question waits for the person, and its outline is off");
    assert!(scene.open.live.controller().lease_of(THREAD).is_some(), "the lease goes on");
}

#[test]
fn the_persons_hands_on_a_window_that_moves_hold_the_share_and_the_move_in_the_same_tick_changes_nothing_else() {
    let scene = scene();
    *scene.open.machine.place.locked() = Some(stood(0.0));
    scene.bridge.request(scene.share());
    scene.bridge.heard(&pointed(THREAD, &save()));
    scene.bridge.heard(&approval(THREAD, "a1", &save()));
    assert!(scene.marking().is_some() && scene.strip.live().asking.is_some());

    // The person's hand drags the window: one tick finds the hold and the move together.
    scene.open.machine.stands(Standing::Paused(PausedBy::Manual));
    *scene.open.machine.place.locked() = Some(stood(250.0));
    scene.open.live.poll();
    let live = scene.strip.live();
    assert_eq!((live.paused, live.marking, live.asking), (Some(ui::PauseWhy::Typing), None, None));

    // The window goes on moving under the hand: it stays held, the lease goes on, and what the agent points at while it is held is not drawn.
    *scene.open.machine.place.locked() = Some(stood(400.0));
    scene.open.live.poll();
    scene.bridge.heard(&pointed(THREAD, &cancel()));
    let live = scene.strip.live();
    assert_eq!((live.paused, live.marking), (Some(ui::PauseWhy::Typing), None));
    assert!(scene.open.live.controller().lease_of(THREAD).is_some(), "the lease goes on, held");
}
