//! What the strip is told for the Voice screen of what the controller says: a ring is bound to the frame that the point named, a step that the platform confirmed is told with what it was done to,
//! one that was refused is no result, and a lease that takes the place of another takes away what the old one showed.

use super::*;
use crate::screen::attended_host::tests::THREAD;
use std::sync::Arc;

const OTHER: &str = "thread-2";

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

fn save(at: Option<attended::Rect>) -> attended::Target {
    attended::Target { role: "AXButton".to_string(), name: "Save".to_string(), secure: false, rect: at }
}

/// Where the Save button is: a quarter of the way in and down a window that stands at 100,100 and is 400 by 200 points.
fn on_save() -> Option<attended::Rect> {
    Some(attended::Rect { x: 200.0, y: 150.0, w: 100.0, h: 50.0 })
}

/// The picture that the agent was handed of that window, as the frame `id`.
fn picture(id: &str) -> ui::Frame {
    ui::Frame { id: id.to_string(), width: 800, height: 400, png: Arc::new(vec![1, 2, 3]), at: Some(ui::Rect::new(100.0, 100.0, 400.0, 200.0)) }
}

fn pointed_in(thread: &str, frame: Option<&str>, target: &attended::Target) -> attended::Event {
    attended::Event::Pointed { thread: thread.to_string(), target: target.clone(), frame: frame.map(str::to_string) }
}

fn worked(thread: &str) -> attended::Event {
    attended::Event::Worked { thread: thread.to_string(), target: save(on_save()), kind: "click", came: None }
}

fn lent(thread: &str, authority: Authority) -> attended::Event {
    attended::Event::Lent { thread: thread.to_string(), app: "Notes".to_string(), scope: attended::Scope::Window, authority, expires_ms: 60_000 }
}

/// A strip whose share of a window goes on for `owner`, and the numbers of the questions on it.
struct Told {
    strip: ui::Ui,
    asks: Asks,
    owner: String,
}

impl Told {
    fn going(owner: &str) -> Told {
        let mut strip = ui::Ui::new();
        strip.choose(owner, ui::Recipient { agent: "Claude".to_string(), computer: None }, window(), ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks");
        strip.apply(ui::Event::Granted { frame: None });
        Told { strip, asks: Asks::default(), owner: owner.to_string() }
    }

    fn hear(&mut self, event: &attended::Event) {
        tell(&mut self.strip, &mut self.asks, event);
    }

    fn voice(&self) -> ui::Voice {
        self.strip.voice(&self.owner).expect("the Thread holds a share")
    }
}

#[test]
fn a_ring_is_bound_to_the_frame_that_the_point_named_and_is_drawn_only_over_the_picture_of_it() {
    let mut told = Told::going(THREAD);
    told.strip.apply(ui::Event::Seen(picture("f1")));
    told.hear(&pointed_in(THREAD, Some("f1"), &save(on_save())));
    assert_eq!(told.voice().ring.map(|ring| (ring.place, ring.label, ring.doing)), Some((ui::Rect::new(0.25, 0.25, 0.25, 0.25), "Save".to_string(), false)));

    // A point that names another frame than the picture that is shown, or none, rings nothing over it.
    told.hear(&pointed_in(THREAD, Some("f2"), &save(on_save())));
    assert_eq!(told.voice().ring, None, "the picture shown is of f1");
    told.hear(&pointed_in(THREAD, None, &save(on_save())));
    assert_eq!(told.voice().ring, None, "no frame, no ring");
    // The agent's next look is handed over and is the frame that the point named.
    told.hear(&pointed_in(THREAD, Some("f2"), &save(on_save())));
    told.strip.apply(ui::Event::Seen(picture("f2")));
    assert!(told.voice().ring.is_some());
}

#[test]
fn a_point_that_names_no_place_takes_the_ring_off_the_picture() {
    let mut told = Told::going(THREAD);
    told.strip.apply(ui::Event::Seen(picture("f1")));
    told.hear(&pointed_in(THREAD, Some("f1"), &save(on_save())));
    assert!(told.voice().ring.is_some());
    told.hear(&pointed_in(THREAD, Some("f1"), &save(None)));
    assert_eq!(told.voice().ring, None, "the window named no place for it, and the ring that stood was over another element");
}

#[test]
fn a_step_the_platform_confirmed_is_told_with_what_it_was_done_to_and_its_ring_stays_as_the_record() {
    let mut told = Told::going(THREAD);
    told.strip.apply(ui::Event::Seen(picture("f1")));
    told.hear(&pointed_in(THREAD, Some("f1"), &save(on_save())));
    told.hear(&worked(THREAD));
    let shown = told.voice();
    assert_eq!(shown.done, Some(ui::Done { label: "Save".to_string(), action: "click".to_string(), came: None }));
    assert_eq!(shown.ring.map(|ring| (ring.place, ring.doing)), Some((ui::Rect::new(0.25, 0.25, 0.25, 0.25), false)), "the element that was worked stays rung on the picture");
    assert!(told.strip.live().is_some_and(|live| live.marking.is_none()), "the panels over the screen ring nothing: the step was taken");
    assert!(shown.frame.is_some(), "what the agent saw is still what it saw");
}

/// A step that was carried out and a step that did something are told apart to the person: what the window came to after the step goes along with it, as the controller said it.
#[test]
fn what_the_window_came_to_after_a_step_goes_along_with_it_to_the_strip() {
    let came = [
        (attended::Came::Changed, ui::Came::Changed),
        (attended::Came::Unchanged, ui::Came::Unchanged),
        (attended::Came::Gone, ui::Came::Gone),
        (attended::Came::Unseen, ui::Came::Unseen),
    ];
    for (said, shown) in came {
        let mut told = Told::going(THREAD);
        told.hear(&attended::Event::Worked { thread: THREAD.to_string(), target: save(on_save()), kind: "click", came: Some(said) });
        assert_eq!(told.voice().done, Some(ui::Done { label: "Save".to_string(), action: "click".to_string(), came: Some(shown) }), "{said:?}");
    }
}

#[test]
fn a_step_taken_on_another_element_than_the_one_rung_takes_the_ring_off() {
    let mut told = Told::going(THREAD);
    told.strip.apply(ui::Event::Seen(picture("f1")));
    told.hear(&pointed_in(THREAD, Some("f1"), &save(on_save())));
    let cancel = attended::Target { role: "AXButton".to_string(), name: "Cancel".to_string(), secure: false, rect: Some(attended::Rect { x: 300.0, y: 150.0, w: 100.0, h: 50.0 }) };
    told.hear(&attended::Event::Worked { thread: THREAD.to_string(), target: cancel, kind: "click", came: None });
    let shown = told.voice();
    assert_eq!(shown.done, Some(ui::Done { label: "Cancel".to_string(), action: "click".to_string(), came: None }));
    assert_eq!(shown.ring, None, "the window changed under the ring: it points at what is not the step");
}

#[test]
fn a_step_that_was_refused_is_no_result_and_another_threads_step_is_none_of_this_ones() {
    let mut told = Told::going(THREAD);
    let refused = attended::Event::Refused { thread: THREAD.to_string(), op: attended::Op::Show, code: Code::Stale, reason: "look again".to_string(), frame: None };
    told.hear(&refused);
    assert_eq!(told.voice().done, None, "a step that was not taken did not come to anything");

    let mut theirs = Told::going(OTHER);
    theirs.hear(&worked(THREAD));
    assert_eq!(theirs.voice().done, None, "a step of one Thread is none of another Thread's strip");
}

#[test]
fn a_lease_that_takes_the_place_of_another_takes_away_what_the_old_one_showed() {
    let mut told = Told::going(THREAD);
    told.strip.apply(ui::Event::Seen(picture("f1")));
    told.hear(&pointed_in(THREAD, Some("f1"), &save(on_save())));
    told.hear(&worked(THREAD));
    told.hear(&lent(THREAD, Authority::Do));
    let shown = told.voice();
    assert_eq!((shown.access, shown.frame, shown.ring, shown.done), (ui::Reach::Work, None, None, None), "the right to work is a new lease, and the agent looks again");

    told.strip.apply(ui::Event::Seen(picture("f3")));
    told.hear(&worked(THREAD));
    told.hear(&lent(THREAD, Authority::View));
    let narrowed = told.voice();
    assert_eq!((narrowed.access, narrowed.frame, narrowed.done), (ui::Reach::Look, None, None), "so is the right taken back to a look");
}
