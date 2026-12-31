//! What the strip rings of what the controller points at: the element of the request that is going on now, on the strip of the Thread that made it, and nothing else.
//!
//! Five layers, each over the one before. First `tell` on events made by hand, for every rule of it. Then the real controller over a fake window, joined to a strip the way the bridge
//! joins it, so that the places and the order of the events are the controller's own. Then the whole bridge over an open assembly with a stand-in platform. Then the app's own wiring: the
//! strip of the program, the press that the screen button makes, the station that takes it and the bridge that the station opens. Last the Mac's own adapter, over a made-up window, under
//! the same bridge (`real_mac`): the place that is rung for a point and the word for how a share ended are the adapter's own there, and the places in the layers before it are a stand-in's.
//! There is no window, no input and no capture of this Mac in any of them.

use super::*;
use crate::screen::attended::fake::{Element, Fake};
use crate::screen::attended::rig::{ALONE, Rig};
use crate::screen::attended::stand_in::{Machine, Port};
use crate::screen::attended::{Adapter, Asker, Caller, DOUBLE_ESC_MS, PausedBy, Response, Signal, Standing, uninstall};
use crate::screen::attended_host::policy::{GuardPolicy, Sight};
use crate::screen::attended_host::station::{Station, ThreadFacts};
use crate::screen::attended_host::tests::{Opened, THREAD, initialize, opened, opened_with, said};
use crate::screen::attended_ui::Controller as _;
use serde_json::{Value, json};
use std::sync::MutexGuard;
use std::sync::atomic::AtomicBool;

// What the strip does with a ring that an earlier point left, when the controller refuses the request that follows it.
mod stale;
mod covered;
// What a refusal of a screen that is not the ring's does to the ring, in the order that a late word can come in.
mod moved;
// What the strip draws for the window, and takes off, when the window is seen elsewhere than it stood, whoever moved it.
mod placed;

/// Another Thread than the one that holds the strip.
const OTHER: &str = "thread-2";

fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

fn recipient() -> ui::Recipient {
    ui::Recipient { agent: "Claude".to_string(), computer: None }
}

fn place(x: f64, y: f64, w: f64, h: f64) -> attended::Rect {
    attended::Rect { x, y, w, h }
}

fn button(name: &str, at: Option<attended::Rect>) -> attended::Target {
    attended::Target { role: "AXButton".to_string(), name: name.to_string(), secure: false, rect: at }
}

/// What the strip is told to ring for a point at an element called `label` at `at`.
fn ring(at: (f64, f64, f64, f64), label: &str) -> ui::Highlight {
    ui::Highlight { rect: ui::Rect::new(at.0, at.1, at.2, at.3), label: label.to_string(), says: String::new(), doing: false }
}

fn pointed(thread: &str, target: &attended::Target) -> attended::Event {
    attended::Event::Pointed { thread: thread.to_string(), target: target.clone(), frame: None }
}

fn worked(thread: &str, target: &attended::Target) -> attended::Event {
    attended::Event::Worked { thread: thread.to_string(), target: target.clone(), kind: "click", came: None }
}

fn held(thread: &str, why: attended::Pause) -> attended::Event {
    attended::Event::Held { thread: thread.to_string(), why }
}

fn resumed(thread: &str) -> attended::Event {
    attended::Event::Resumed { thread: thread.to_string() }
}

fn ended(thread: &str, why: attended::Ended) -> attended::Event {
    attended::Event::Ended { thread: thread.to_string(), why }
}

fn approval(thread: &str, id: &str, target: &attended::Target) -> attended::Event {
    attended::Event::Approval { thread: thread.to_string(), id: id.to_string(), target: target.clone(), kind: "click", why: "it is hard to undo".to_string() }
}

/// An event of the controller by its kind alone.
fn word(event: &attended::Event) -> &'static str {
    match event {
        attended::Event::Lent { .. } => "lent",
        attended::Event::Looked { .. } => "looked",
        attended::Event::Pointed { .. } => "pointed",
        attended::Event::Worked { .. } => "worked",
        attended::Event::Held { .. } => "held",
        attended::Event::Resumed { .. } => "resumed",
        attended::Event::Ended { .. } => "ended",
        attended::Event::Refused { .. } => "refused",
        attended::Event::Approval { .. } => "approval",
        attended::Event::Approved { .. } => "approved",
        attended::Event::Declined { .. } => "declined",
        attended::Event::Withdrawn { .. } => "withdrawn",
    }
}

/// What the bridge keeps between one event and the next: the strip and the numbers of the questions on it.
struct Told {
    strip: ui::Ui,
    asks: Asks,
}

impl Told {
    /// A strip whose share of a window goes on for `owner`, with nothing rung and nothing asked.
    fn going(owner: &str) -> Told {
        let mut told = Told { strip: ui::Ui::new(), asks: Asks::default() };
        told.share(owner);
        told
    }

    /// The person shares the window and the controller says yes.
    fn share(&mut self, owner: &str) {
        self.strip.choose(owner, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
        self.strip.intend(ui::Intent::Share).expect("the share asks");
        self.strip.apply(ui::Event::Granted { frame: None });
    }

    fn intend_resume(&mut self) {
        // Only a local Resume press authorizes its acknowledgment to clear the current pause.
        assert_eq!(self.strip.intend(ui::Intent::Resume), Some(ui::Request::Resume));
    }

    fn hear(&mut self, event: &attended::Event) {
        tell(&mut self.strip, &mut self.asks, event);
    }

    /// The same, with the screen that the controller holds for the lease at the moment the word is heard, which is what a refusal that says a screen is old is weighed against.
    fn hear_held(&mut self, event: &attended::Event, held: Option<&str>) {
        tell_of(&mut self.strip, &mut self.asks, event, None, held);
    }

    fn ring(&self) -> Option<ui::Highlight> {
        self.strip.live().and_then(|live| live.marking.clone())
    }

    fn asked(&self) -> Option<ui::Ask> {
        self.strip.live().and_then(|live| live.asking.clone())
    }

    fn paused(&self) -> Option<ui::PauseWhy> {
        self.strip.live().and_then(|live| live.paused)
    }
}

// ---- the rules of `tell` ---------------------------------------------------------------------------------------------------------

#[test]
fn a_point_rings_exactly_the_place_it_names_and_only_on_the_strip_of_the_thread_that_pointed() {
    let (mut mine, mut theirs) = (Told::going(THREAD), Told::going(OTHER));
    let save = button("Save", Some(place(10.0, 20.0, 80.0, 24.0)));

    mine.hear(&pointed(THREAD, &save));
    theirs.hear(&pointed(THREAD, &save));

    assert_eq!(mine.ring(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));
    assert_eq!(theirs.ring(), None, "a point of one Thread is none of another Thread's strip");
}

#[test]
fn an_element_with_no_name_is_rung_by_what_it_is_and_a_long_name_is_cut() {
    let mut told = Told::going(THREAD);
    let at = Some(place(1.0, 2.0, 3.0, 4.0));

    told.hear(&pointed(THREAD, &attended::Target { name: "  ".to_string(), ..button("", at) }));
    assert_eq!(told.ring().map(|rung| rung.label), Some("AXButton".to_string()));

    told.hear(&pointed(THREAD, &button(&"n".repeat(MOST_LABEL * 2), at)));
    assert_eq!(told.ring().map(|rung| rung.label.chars().count()), Some(MOST_LABEL));
}

#[test]
fn a_second_point_takes_the_ring_to_the_new_element_and_leaves_none_on_the_old_one() {
    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &button("Save", Some(place(10.0, 20.0, 80.0, 24.0)))));
    told.hear(&pointed(THREAD, &button("Cancel", Some(place(100.0, 200.0, 60.0, 20.0)))));

    assert_eq!(told.ring(), Some(ring((100.0, 200.0, 60.0, 20.0), "Cancel")));
}

#[test]
fn a_point_with_no_place_takes_the_old_ring_off_and_rings_nothing() {
    let mut told = Told::going(THREAD);
    told.hear(&pointed(THREAD, &button("Save", Some(place(10.0, 20.0, 80.0, 24.0)))));
    assert!(told.ring().is_some());

    told.hear(&pointed(THREAD, &button("Cancel", None)));
    assert_eq!(told.ring(), None, "the agent points at the Cancel now, and the ring that is left would stand over the Save");
    assert!(told.strip.live().is_some_and(|live| live.paused.is_none()), "the share goes on as it was");

    // Nothing to take off and nothing to ring is no ring and no harm.
    told.hear(&pointed(THREAD, &button("Cancel", None)));
    assert_eq!(told.ring(), None);
}

#[test]
fn what_is_told_of_another_thread_neither_rings_nor_clears_the_ring_of_this_strip() {
    let mut told = Told::going(THREAD);
    let save = button("Save", Some(place(10.0, 20.0, 80.0, 24.0)));
    told.hear(&pointed(THREAD, &save));
    told.hear(&approval(OTHER, "approval-9", &save));
    let standing = told.ring();
    assert!(standing.is_some());

    let refused = attended::Event::Refused { thread: OTHER.to_string(), op: attended::Op::Show, code: Code::Stale, reason: "look again".to_string(), frame: None };
    for event in [
        pointed(OTHER, &button("Cancel", Some(place(1.0, 2.0, 3.0, 4.0)))),
        pointed(OTHER, &button("Cancel", None)),
        worked(OTHER, &save),
        held(OTHER, attended::Pause::Manual),
        resumed(OTHER),
        refused,
        ended(OTHER, attended::Ended::Stopped),
    ] {
        told.hear(&event);
        assert_eq!(told.ring(), standing, "{event:?}");
        assert_eq!(told.paused(), None, "{event:?}");
    }
    assert!(told.asked().is_none() && told.asks.open.is_empty(), "no question of another Thread stands on this strip or is kept for it");
}

#[test]
fn a_late_point_of_a_share_that_is_over_rings_nothing_on_the_share_that_came_after_it() {
    let mut told = Told::going(THREAD);
    let save = button("Save", Some(place(10.0, 20.0, 80.0, 24.0)));
    told.hear(&pointed(THREAD, &save));
    told.hear(&ended(THREAD, attended::Ended::Stopped));
    told.hear(&pointed(THREAD, &save));
    assert!(matches!(told.strip.step(), ui::Step::Ended(_)), "a share that is over takes nothing but its end");
    assert_eq!(told.ring(), None);

    // The next share is another Thread's, and an answer of the first that comes late is none of its business.
    told.strip.dismiss();
    told.share(OTHER);
    told.hear(&pointed(THREAD, &button("Delete", Some(place(30.0, 40.0, 50.0, 20.0)))));
    assert_eq!(told.ring(), None);
    told.hear(&pointed(OTHER, &save));
    assert_eq!(told.ring(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));
}

#[test]
fn a_finished_action_takes_the_ring_off_whatever_it_was_on() {
    let mut told = Told::going(THREAD);
    let (save, cancel) = (button("Save", Some(place(10.0, 20.0, 80.0, 24.0))), button("Cancel", Some(place(100.0, 20.0, 80.0, 24.0))));

    told.hear(&pointed(THREAD, &save));
    told.hear(&worked(THREAD, &save));
    assert_eq!(told.ring(), None);

    // The window has changed under a ring by then, whichever element was worked.
    told.hear(&pointed(THREAD, &save));
    told.hear(&worked(THREAD, &cancel));
    assert_eq!(told.ring(), None);
}

#[test]
fn the_strip_follows_the_element_that_takes_the_place_of_the_one_an_action_waits_on() {
    let mut told = Told::going(THREAD);
    let (save, cancel) = (button("Save", Some(place(10.0, 20.0, 80.0, 24.0))), button("Cancel", Some(place(100.0, 20.0, 80.0, 24.0))));

    // The action on the Save waits for the person's yes, and the agent has rung it.
    told.hear(&pointed(THREAD, &save));
    told.hear(&approval(THREAD, "approval-1", &save));
    let first = told.asked().expect("the person is asked about the Save");

    // The agent turns to the Cancel: it points, and the controller takes the first question back and puts the second, in that order.
    told.hear(&pointed(THREAD, &cancel));
    told.hear(&attended::Event::Withdrawn { thread: THREAD.to_string(), id: "approval-1".to_string() });
    told.hear(&approval(THREAD, "approval-2", &cancel));

    assert_eq!(told.ring(), Some(ring((100.0, 20.0, 80.0, 24.0), "Cancel")));
    let second = told.asked().expect("the person is asked about the Cancel");
    assert_eq!(second.target.label, "Cancel");
    assert_ne!(second.id, first.id);
    assert_eq!(told.asks.take(first.id), None, "the number of the first question answers nothing any more");
    assert_eq!(told.asks.take(second.id), Some((THREAD.to_string(), "approval-2".to_string())));
}

#[test]
fn a_pause_drops_the_ring_and_nothing_rung_while_it_holds_comes_back_when_it_ends_or_when_the_share_does() {
    let mut told = Told::going(THREAD);
    let (save, cancel) = (button("Save", Some(place(10.0, 20.0, 80.0, 24.0))), button("Cancel", Some(place(100.0, 20.0, 80.0, 24.0))));
    told.hear(&pointed(THREAD, &save));

    told.hear(&held(THREAD, attended::Pause::Manual));
    assert_eq!((told.ring(), told.paused()), (None, Some(ui::PauseWhy::Typing)));
    // A point that was on its way when the person's hands came back is not rung.
    told.hear(&pointed(THREAD, &cancel));
    assert_eq!(told.ring(), None);
    // A late acknowledgment alone must leave the new hold in place.
    told.hear(&resumed(THREAD));
    assert_eq!((told.ring(), told.paused()), (None, Some(ui::PauseWhy::Typing)));
    // Going on rings nothing: the agent looks again before it points.
    told.intend_resume();
    told.hear(&resumed(THREAD));
    assert_eq!((told.ring(), told.paused()), (None, None));
    told.hear(&pointed(THREAD, &cancel));
    assert_eq!(told.ring(), Some(ring((100.0, 20.0, 80.0, 24.0), "Cancel")));

    // The person holds it back again, and then takes the window back: nothing that comes after the end puts a ring up or lets the share go on.
    told.hear(&held(THREAD, attended::Pause::Person));
    told.hear(&ended(THREAD, attended::Ended::Stopped));
    for late in [pointed(THREAD, &save), resumed(THREAD), worked(THREAD, &save), held(THREAD, attended::Pause::Agent)] {
        told.hear(&late);
        assert!(told.strip.live().is_none() && told.ring().is_none(), "{late:?}");
    }
    assert!(matches!(told.strip.step(), ui::Step::Ended(over) if over.why == ui::EndWhy::Person));

    // The next share of the same Thread starts bare.
    told.strip.dismiss();
    told.share(THREAD);
    assert_eq!((told.ring(), told.paused(), told.asked()), (None, None, None));
    told.hear(&resumed(THREAD));
    assert_eq!(told.ring(), None, "a go-on of the old share does not give the new one a ring");
}

// ---- the real controller over a fake window, joined to a strip ----------------------------------------------------------------------

/// The person's window and the strip of `THREAD`, joined as the bridge joins them: what the controller tells goes through `tell`, in the order it tells it.
struct Joined {
    rig: Rig,
    told: Arc<Mutex<Told>>,
    grant: attended::Grant,
}

impl Joined {
    fn new(authority: Authority) -> Joined {
        Joined::over(Rig::new(), authority)
    }

    fn over(rig: Rig, authority: Authority) -> Joined {
        let told = Arc::new(Mutex::new(Told { strip: ui::Ui::new(), asks: Asks::default() }));
        {
            // The person chose the window and pressed Show; the controller has not said yes yet.
            let mut told = told.locked();
            told.strip.choose(THREAD, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
            told.strip.intend(ui::Intent::Share).expect("the share asks");
        }
        rig.controller.subscribe({
            let (told, controller) = (told.clone(), Arc::downgrade(&rig.controller));
            // As the bridge hears it: what the controller holds is read first, and then the strip is told.
            move |event| {
                let held = controller.upgrade().and_then(|controller| held_by(&controller, event));
                told.locked().hear_held(event, held.as_deref());
            }
        });
        let grant = rig.grant(THREAD, authority);
        Joined { rig, told, grant }
    }

    /// The same, over a window of `fake`'s, with the guard of the host behind the controller as it is in the app and a person who has this Thread open and in front.
    fn guarded(fake: Fake, authority: Authority) -> (Joined, Arc<Eyes>) {
        let rig = Rig::over(fake);
        let eyes = Arc::new(Eyes { thread: Mutex::new(Some(THREAD.to_string())), front: AtomicBool::new(true) });
        let guard = GuardPolicy::new(eyes.clone());
        guard.attach(&rig.controller);
        *rig.policy.locked() = Some(Arc::new(move |request: &Value| Response::of(&guard.handle(request))));
        (Joined::over(rig, authority), eyes)
    }

    fn ring(&self) -> Option<ui::Highlight> {
        self.told.locked().ring()
    }

    fn asked(&self) -> Option<ui::Ask> {
        self.told.locked().asked()
    }

    fn step(&self) -> ui::Step {
        self.told.locked().strip.step().clone()
    }

    fn ask(&self, request: Value) -> Value {
        self.rig.ask(&Rig::agent(THREAD), request)
    }

    /// The agent looks at the window, and what it is given to act on: the frame.
    fn look(&self) -> Value {
        let seen = self.rig.look(THREAD, &self.grant);
        assert_eq!(seen["ok"], true, "{seen}");
        seen["frame"].clone()
    }

    /// The agent points at the button called `name`, in `frame`.
    fn show(&self, frame: &Value, name: &str) -> Value {
        let grant = &self.grant;
        self.ask(json!({
            "v": 1, "op": "show", "thread": THREAD, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "button", "name": name },
        }))
    }

    /// The agent presses the button called `name`, in `frame`.
    fn click(&self, frame: &Value, name: &str) -> Value {
        self.rig.click(THREAD, &self.grant, frame, name)
    }

    /// The person answers the question the strip asks, as a press and the bridge's answer to it go: the strip takes the answer where it stands, and the yes goes to the controller under the
    /// controller's own id for the question.
    fn answers(&self, allow: bool) {
        let ask = self.asked().expect("a question stands");
        let (thread, id) = {
            let mut told = self.told.locked();
            let press = if allow { ui::Intent::Allow(ask.id) } else { ui::Intent::Refuse(ask.id) };
            let Some(ui::Request::Answer { ask: number, .. }) = told.strip.intend(press) else { panic!("an answer asks") };
            told.asks.take(number).expect("the bridge knows the question")
        };
        let said = if allow { self.rig.controller.approve(&thread, &id) } else { self.rig.controller.decline(&thread, &id) };
        said.expect("the answer is taken");
    }

    fn resume(&self) {
        // Release the strip lock before the controller calls its subscriber.
        self.told.locked().intend_resume();
        self.rig.controller.resume(THREAD).expect("the person goes on");
    }

    fn paused(&self) -> Option<ui::PauseWhy> {
        self.told.locked().paused()
    }
}

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or_default()
}

/// What the person has open and in front of them, as the tests turn it.
struct Eyes {
    thread: Mutex<Option<String>>,
    front: AtomicBool,
}

impl Sight for Eyes {
    fn selected(&self) -> Option<String> {
        self.thread.locked().clone()
    }

    fn foreground(&self) -> bool {
        self.front.load(Ordering::SeqCst)
    }
}

#[test]
fn the_place_the_window_names_for_the_element_the_agent_points_at_is_rung_as_it_was_named_and_nothing_is_pressed() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.ring(), None, "a look rings nothing");

    let shown = joined.show(&frame, "Save");
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(joined.ring(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));
    assert!(
        joined.rig.told().iter().any(|event| matches!(event, attended::Event::Pointed { thread, target, .. } if thread == THREAD && target.rect == Some(place(10.0, 20.0, 80.0, 24.0)))),
        "the ring is what the controller told: {:?}",
        joined.rig.told()
    );
    // Show only: the window was pointed at and nothing was pressed or typed in it.
    assert_eq!(joined.rig.fake.shown(), vec!["Save".to_string()]);
    assert!(joined.rig.fake.clicks().is_empty() && joined.rig.fake.typed().is_empty());
    assert!(!joined.rig.fake.ops().iter().any(|op| op == "act"), "{:?}", joined.rig.fake.ops());
}

#[test]
fn a_point_for_a_screen_that_changed_since_it_was_seen_rings_nothing_and_the_point_after_a_look_does() {
    let joined = Joined::new(Authority::Do);
    let old = joined.look();
    joined.rig.fake.change();

    let refused = joined.show(&old, "Save");
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "stale"), "{refused}");
    assert_eq!(joined.ring(), None);
    assert!(joined.rig.fake.shown().is_empty(), "the window was not asked to point");
    assert!(joined.rig.told().iter().all(|event| !matches!(event, attended::Event::Pointed { .. })));

    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));
}

#[test]
fn a_window_made_again_ends_the_share_and_the_place_it_had_is_never_rung_again() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert!(joined.ring().is_some());

    joined.rig.fake.recreate();
    let gone = joined.show(&frame, "Delete");
    assert_eq!(gone["ok"], false, "{gone}");
    assert!(matches!(joined.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::WindowGone), "{:?}", joined.step());
    assert_eq!(joined.ring(), None);

    // What the agent says after that is refused, and the strip that shows how the share ended is not touched by it.
    let after = joined.show(&frame, "Save");
    assert_eq!(after["ok"], false, "{after}");
    assert!(matches!(joined.step(), ui::Step::Ended(_)) && joined.ring().is_none());
    assert_eq!(joined.rig.fake.shown(), vec!["Save".to_string()]);
}

#[test]
fn a_press_takes_the_ring_off_and_the_next_point_rings_in_the_frame_the_press_made() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert!(joined.ring().is_some());

    let done = joined.click(&frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(joined.rig.fake.clicks(), vec!["Save".to_string()]);
    assert_eq!(joined.ring(), None, "the press changed the window, and a ring over it is of the window before");

    // The old frame is old; the press gave the new one.
    let old = joined.show(&frame, "Delete");
    assert_eq!((old["ok"].clone(), code(&old)), (json!(false), "stale"), "{old}");
    assert_eq!(joined.ring(), None);
    let new = done["frame"].clone();
    let shown = joined.show(&new, "Delete");
    assert_eq!(shown["ok"], true, "{shown} in the frame {new}");
    assert_eq!(joined.ring().map(|rung| rung.label), Some("Delete".to_string()));
}

#[test]
fn the_ring_and_the_question_follow_the_element_the_agent_turns_to_while_the_first_waits_for_a_yes() {
    let (joined, _) = Joined::guarded(Fake::new("Fixture").with_element(Element::new("button", "Send")), Authority::Do);
    let frame = joined.look();

    let waits = joined.click(&frame, "Delete");
    assert_eq!(code(&waits), "needs_approval", "{waits}");
    let first = joined.asked().expect("the person is asked about the Delete");
    assert_eq!((first.kind, first.target.label.as_str()), (ui::AskKind::Risky(ui::Risk::Delete), "Delete"));

    // The agent turns to the Send, points at it and asks to press it: the Delete was never pressed, and the strip is about the Send now.
    assert_eq!(joined.show(&frame, "Send")["ok"], true);
    let waits = joined.click(&frame, "Send");
    assert_eq!(code(&waits), "needs_approval", "{waits}");
    assert_eq!(joined.ring().map(|rung| rung.label), Some("Send".to_string()));
    let second = joined.asked().expect("the person is asked about the Send");
    assert_eq!((second.kind, second.target.label.as_str()), (ui::AskKind::Risky(ui::Risk::Send), "Send"));
    assert_ne!(second.id, first.id);
    assert_eq!(joined.told.locked().asks.take(first.id), None, "the question of the Delete answers nothing now");
    assert!(joined.rig.fake.clicks().is_empty());

    // The person says yes to the Send; the agent presses it, and the strip has nothing left of either element.
    joined.answers(true);
    assert_eq!(joined.click(&frame, "Send")["ok"], true);
    assert_eq!(joined.rig.fake.clicks(), vec!["Send".to_string()]);
    assert_eq!((joined.ring(), joined.asked()), (None, None));
}

#[test]
fn a_pause_drops_the_ring_and_neither_a_late_point_nor_going_on_brings_it_back_and_a_stop_ends_it_for_good() {
    let joined = Joined::new(Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert!(joined.ring().is_some());

    let paused = joined.rig.ask(&Asker::new(THREAD, Caller::Person), json!({ "v": 1, "op": "pause" }));
    assert_eq!(paused["ok"], true, "{paused}");
    assert_eq!(joined.paused(), Some(ui::PauseWhy::Person));
    assert_eq!(joined.ring(), None);
    let late = joined.show(&frame, "Delete");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "paused"), "{late}");
    assert_eq!(joined.ring(), None);

    joined.resume();
    assert_eq!((joined.paused(), joined.ring()), (None, None));
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Delete")["ok"], true);
    assert_eq!(joined.ring().map(|rung| rung.label), Some("Delete".to_string()));
    assert_eq!(joined.rig.fake.shown(), vec!["Save".to_string(), "Delete".to_string()], "what was refused while it was held back was not pointed at");

    // The person takes the window back: the ring goes, and what the agent says after it is refused and rings nothing.
    assert!(joined.rig.controller.signal(Signal::Stop));
    assert!(matches!(joined.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::Person), "{:?}", joined.step());
    assert_eq!(joined.ring(), None);
    let after = joined.show(&frame, "Save");
    assert_eq!(after["ok"], false, "{after}");
    assert!(matches!(joined.step(), ui::Step::Ended(_)) && joined.ring().is_none());
    assert_eq!(joined.rig.fake.shown().len(), 2);
}

#[test]
fn a_lease_for_looking_points_and_rings_but_never_presses_and_asks_the_person_once_for_the_right_to_work() {
    let joined = Joined::new(Authority::View);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Save")["ok"], true);
    assert_eq!(joined.ring().map(|rung| rung.label), Some("Save".to_string()));

    let refused = joined.click(&frame, "Save");
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "view_only"), "{refused}");
    assert!(joined.rig.fake.clicks().is_empty() && joined.rig.fake.typed().is_empty());
    assert!(!joined.rig.fake.ops().iter().any(|op| op == "act"), "the window was never asked to act: {:?}", joined.rig.fake.ops());
    assert_eq!(joined.asked().map(|asked| asked.kind), Some(ui::AskKind::Work), "the right to work is asked of the person, not taken");
}

#[test]
fn a_press_the_person_said_yes_to_still_goes_through_the_guard_and_is_done_once() {
    let (mut joined, eyes) = Joined::guarded(Fake::new("Fixture"), Authority::Do);
    let frame = joined.look();

    // What cannot be taken back is asked about, and nothing is pressed until it is answered.
    let waits = joined.click(&frame, "Delete");
    assert_eq!(code(&waits), "needs_approval", "{waits}");
    let asked = joined.asked().expect("the person is asked");
    assert_eq!((asked.kind, asked.target.label.as_str()), (ui::AskKind::Risky(ui::Risk::Delete), "Delete"));
    joined.answers(true);
    assert!(joined.rig.fake.clicks().is_empty(), "a yes is no press: the agent asks again");

    // The person turns to another Thread before the agent asks again: the yes is no leave to get past the guard.
    *eyes.thread.locked() = Some(OTHER.to_string());
    let denied = joined.click(&frame, "Delete");
    assert_eq!((denied["ok"].clone(), code(&denied)), (json!(false), "denied"), "{denied}");
    assert!(joined.rig.fake.clicks().is_empty());

    // Acting while another Thread is selected revokes the grant and ends its lease (`window_gone`). Returning cannot restore its approval.
    *eyes.thread.locked() = Some(THREAD.to_string());
    let retired = joined.click(&frame, "Delete");
    assert_eq!((retired["ok"].clone(), code(&retired)), (json!(false), "window_gone"), "{retired}");
    assert!(joined.rig.fake.clicks().is_empty());

    // A new grant and look require the person to share again and approve separately before exactly one Delete.
    let old = joined.grant.lease.clone();
    {
        let mut told = joined.told.locked();
        told.strip.choose(THREAD, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
        told.strip.intend(ui::Intent::Share).expect("the share asks");
    }
    joined.grant = joined.rig.grant(THREAD, Authority::Do);
    assert_ne!(joined.grant.lease, old);
    let frame = joined.look();
    let waits = joined.click(&frame, "Delete");
    assert_eq!(code(&waits), "needs_approval", "{waits}");
    let fresh = joined.asked().expect("a new Delete question");
    assert_ne!(fresh.id, asked.id);
    assert_eq!((fresh.kind, fresh.target.label.as_str()), (ui::AskKind::Risky(ui::Risk::Delete), "Delete"));
    joined.answers(true);
    assert!(joined.rig.fake.clicks().is_empty());
    assert_eq!(joined.click(&frame, "Delete")["ok"], true);
    assert_eq!(joined.rig.fake.clicks(), vec!["Delete".to_string()]);
    assert_eq!((joined.ring(), joined.asked()), (None, None));
    let frame = joined.look();
    let again = joined.click(&frame, "Delete");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert_eq!(joined.rig.fake.clicks().len(), 1);
    assert_eq!(joined.asked().map(|asked| asked.target.label), Some("Delete".to_string()));
}

#[test]
fn a_share_from_its_yes_to_its_stop_rings_and_clears_in_the_order_the_controller_told_it() {
    let (joined, _) = Joined::guarded(Fake::new("Fixture"), Authority::Do);
    // What the strip shows after each step: the label of what is rung, whether it is rung at the place the window named, what is asked, and whether it is held back.
    type Shown = (&'static str, Option<(String, bool)>, Option<String>, bool);
    let mut steps: Vec<Shown> = Vec::new();
    let mut note = |what: &'static str, joined: &Joined| {
        let told = joined.told.locked();
        let ringing = told.ring().map(|rung| (rung.label, rung.rect == ui::Rect::new(10.0, 20.0, 80.0, 24.0)));
        steps.push((what, ringing, told.asked().map(|asked| asked.target.label), told.paused().is_some()));
    };
    let delete = || Some(("Delete".to_string(), true));

    let frame = joined.look();
    joined.show(&frame, "Delete");
    note("point", &joined);
    joined.click(&frame, "Delete");
    note("press asks", &joined);
    joined.answers(true);
    note("yes", &joined);
    joined.click(&frame, "Delete");
    note("press done", &joined);
    joined.rig.ask(&Asker::new(THREAD, Caller::Person), json!({ "v": 1, "op": "pause" }));
    note("pause", &joined);
    joined.resume();
    note("go on", &joined);
    joined.rig.controller.signal(Signal::Stop);
    note("stop", &joined);

    assert_eq!(
        steps,
        vec![
            ("point", delete(), None, false),
            ("press asks", delete(), Some("Delete".to_string()), false),
            ("yes", delete(), None, false),
            ("press done", None, None, false),
            ("pause", None, None, true),
            ("go on", None, None, false),
            ("stop", None, None, false),
        ]
    );
    let told: Vec<&str> = joined.rig.told().iter().map(word).collect();
    assert_eq!(told, ["lent", "looked", "pointed", "approval", "approved", "worked", "held", "resumed", "ended"]);
}

// ---- the whole bridge over an open assembly -----------------------------------------------------------------------------------------

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

impl Own {
    fn step(&self) -> ui::Step {
        self.0.locked().step().clone()
    }

    fn live(&self) -> ui::Live {
        self.0.locked().live().cloned().expect("a share goes on")
    }

    fn press(&self, intent: ui::Intent) -> Option<ui::Request> {
        self.0.locked().intend(intent)
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

fn inline() -> Runner {
    Arc::new(|job| job())
}

/// A runner that keeps what it is given until the test says go: the person is quicker than the platform.
fn kept() -> (Runner, Queue) {
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let runner: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    (runner, queue)
}

fn run_all(queue: &Queue) {
    loop {
        let jobs: Vec<_> = std::mem::take(&mut *queue.locked());
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            job();
        }
    }
}

/// Where a strip stands, in words: how far it reaches, what holds it back, what it asks, and how it ended.
fn shape(step: &ui::Step) -> String {
    match step {
        ui::Step::Live(live) => {
            let mut said = format!("live {}", live.reach.as_str());
            if let Some(why) = live.paused {
                said.push_str(&format!(" held {why:?}"));
            }
            if let Some(ask) = &live.asking {
                said.push_str(&format!(" asking {:?}", ask.kind));
                if !ask.target.label.is_empty() {
                    said.push_str(&format!(" {}", ask.target.label));
                }
            }
            said
        }
        ui::Step::Ended(over) => format!("ended {:?}", over.why),
        _ => "not shared".to_string(),
    }
}

/// A look of the agent through `call`, one call of its tool: the frame it was given, and the handle of the button called `name`.
fn looked_through(call: &dyn Fn(Value) -> (Value, bool), name: &str) -> (Value, Value) {
    let (looked, was_error) = call(json!({ "op": "preview" }));
    assert!(!was_error, "{looked}");
    let nodes = looked["tree"]["root"]["children"].as_array().expect("the tree has elements");
    let button = nodes.iter().find(|node| node["name"] == name).expect("the button is in the tree");
    (looked["tree"]["frame"].clone(), button["id"].clone())
}

fn pointed_through(call: &dyn Fn(Value) -> (Value, bool), name: &str) -> (Value, bool) {
    let (frame, id) = looked_through(call, name);
    call(json!({ "op": "show", "frame": frame, "selector": { "id": id } }))
}

fn pressed_through(call: &dyn Fn(Value) -> (Value, bool), name: &str) -> (Value, bool) {
    let (frame, id) = looked_through(call, name);
    call(json!({ "op": "act", "frame": frame, "selector": { "id": id }, "action": { "kind": "press" } }))
}

/// An open assembly with a stand-in platform, its bridge to a strip of the test's own, and what the controller told, each event with the strip as it stood once the bridge had it.
struct Scene {
    open: Opened,
    strip: Arc<Own>,
    bridge: Arc<Bridge>,
    told: Arc<Mutex<Vec<(&'static str, String)>>>,
}

fn scene_with(open: Opened, run: Runner) -> Scene {
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    open.live.thread_began(OTHER, "claude", &initialize(), true).expect("a second Thread is bound");
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let bridge = Bridge::new(open.live.clone(), strip.clone(), run);
    let told = Arc::new(Mutex::new(Vec::new()));
    open.live.controller().subscribe({
        let (strip, told) = (strip.clone(), told.clone());
        move |event| told.locked().push((word(event), shape(&strip.step())))
    });
    Scene { open, strip, bridge, told }
}

fn scene() -> Scene {
    scene_with(opened(), inline())
}

/// The guard of the host, as the app has it, behind a policy that asks for the person's own yes before the button called `Save` is pressed.
fn guarded() -> Scene {
    let eyes = Arc::new(Eyes { thread: Mutex::new(Some(THREAD.to_string())), front: AtomicBool::new(true) });
    let guard = GuardPolicy::new(eyes);
    let policy: Arc<dyn Adapter> = {
        let guard = guard.clone();
        Arc::new(move |request: &Value| {
            let named = request["host"]["target"]["name"].as_str() == Some("Save");
            if named && request["op"] == "act" && request["host"]["approval"].is_null() {
                Response::no(Code::NeedsApproval, "this is hard to undo").to_value()
            } else {
                guard.handle(request)
            }
        })
    };
    let scene = scene_with(opened_with(policy), inline());
    guard.attach(scene.open.live.controller());
    scene
}

impl Scene {
    /// The person chooses the window and presses Show: what the strip asks of the controller.
    fn share(&self) -> ui::Request {
        let mut strip = self.strip.0.locked();
        strip.choose(THREAD, recipient(), window(), ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks")
    }

    fn marking(&self) -> Option<ui::Highlight> {
        self.strip.live().marking
    }

    /// One call of the agent's tool.
    fn call(&self, arguments: Value) -> (Value, bool) {
        said(&self.open.live.call(THREAD, &arguments))
    }

    /// The agent looks at the window: the frame it was given, and the handle of the button called `name`.
    fn look(&self, name: &str) -> (Value, Value) {
        looked_through(&|arguments| self.call(arguments), name)
    }

    /// The agent looks and points at the button called `name`.
    fn point(&self, name: &str) -> (Value, bool) {
        pointed_through(&|arguments| self.call(arguments), name)
    }

    /// The agent looks and presses the button called `name`.
    fn press(&self, name: &str) -> (Value, bool) {
        pressed_through(&|arguments| self.call(arguments), name)
    }

    /// How many requests of the kind `op` the platform was given.
    fn given(&self, op: &str) -> usize {
        self.open.machine.asked.locked().iter().filter(|request| request["op"] == op).count()
    }

    /// The person answers the question that stands on the strip.
    fn answers(&self, allow: bool) {
        let ask = self.strip.live().asking.expect("a question stands");
        let press = if allow { ui::Intent::Allow(ask.id) } else { ui::Intent::Refuse(ask.id) };
        let request = self.strip.press(press).expect("an answer asks");
        self.bridge.request(request);
    }
}

#[test]
fn the_bridge_rings_what_the_controller_told_on_its_own_strip_and_what_is_told_of_another_thread_changes_nothing() {
    let scene = scene();
    scene.bridge.request(scene.share());
    let (save, delete) = (button("Save", Some(place(10.0, 20.0, 80.0, 24.0))), button("Delete", Some(place(100.0, 20.0, 80.0, 24.0))));

    // What the controller tells reaches the bridge through its subscription, which is `heard`.
    scene.bridge.heard(&pointed(THREAD, &save));
    assert_eq!(scene.marking(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));

    // Another Thread asks of the screen that is lent to this one: the controller refuses it and tells that it did, and none of it is this strip's.
    let lent = scene.open.live.controller().lease_facts(THREAD).expect("the window is lent to this Thread");
    let refused = scene.open.live.controller().handle(
        &Asker::new(OTHER, Caller::Agent),
        &json!({
            "v": 1, "op": "show", "thread": OTHER, "lease": lent.id, "window": lent.window, "generation": lent.generation, "frame": "f1",
            "selector": { "role": "button", "name": "Save" },
        }),
    );
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(scene.told.locked().iter().any(|(word, _)| *word == "refused"), "the controller told of the refusal: {refused} {:?}", scene.told.locked());
    // And what is told of that Thread after that, a point, a press done and an end, is no more this strip's.
    scene.bridge.heard(&pointed(OTHER, &delete));
    scene.bridge.heard(&worked(OTHER, &save));
    scene.bridge.heard(&ended(OTHER, attended::Ended::Stopped));
    assert_eq!(scene.marking(), Some(ring((10.0, 20.0, 80.0, 24.0), "Save")));
    assert!(matches!(scene.strip.step(), ui::Step::Live(_)));
}

#[test]
fn a_point_is_asked_of_the_platform_as_a_point_and_a_press_only_once_the_guard_and_the_person_have_said_yes() {
    let scene = guarded();
    // The next press can ask again only after a complete observation of the previous one.
    scene.open.live.look_after_steps();
    scene.bridge.request(scene.share());

    // A lease for looking points, and is refused a press before the platform is asked for it.
    let (pointed, was_error) = scene.point("Save");
    assert!(!was_error, "{pointed}");
    assert_eq!((scene.given("show"), scene.given("act")), (1, 0));
    let (refused, _) = scene.press("Save");
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(scene.given("act"), 0);

    // The person gives the right to work, and a point is still only a point.
    assert_eq!(scene.strip.live().asking.map(|asked| asked.kind), Some(ui::AskKind::Work));
    scene.answers(true);
    assert_eq!(scene.strip.live().reach, ui::Reach::Work);
    let (pointed, was_error) = scene.point("Save");
    assert!(!was_error, "{pointed}");
    assert_eq!((scene.given("show"), scene.given("act")), (2, 0));

    // A press that the policy asks the person about is not asked of the platform until they have said yes, and a yes is no press.
    let (waits, _) = scene.press("Save");
    assert_eq!(waits["ok"], false, "{waits}");
    let asked = scene.strip.live().asking.expect("the person is asked");
    assert_eq!((asked.kind, asked.target.label.as_str()), (ui::AskKind::Target, "Save"));
    assert_eq!(scene.given("act"), 0);
    scene.answers(true);
    assert_eq!(scene.given("act"), 0);

    // The press is asked of the platform when the agent asks again, once the guard has let it through: and the next one is asked about again.
    let (done, was_error) = scene.press("Save");
    // A readable, unchanged Save allows checking the goal without claiming a change.
    assert!(!was_error, "{done}");
    assert_eq!(done["evidence"]["next"], "check_goal", "{done}");
    assert_eq!(done["effect"], "unchanged", "{done}");
    assert_eq!(scene.given("act"), 1);
    let (again, _) = scene.press("Save");
    assert_eq!(again["ok"], false, "{again}");
    assert_eq!(scene.given("act"), 1);
    assert!(scene.strip.live().asking.is_some());
}

#[test]
fn a_pause_and_a_stop_pressed_while_the_platform_is_slow_leave_no_ring_and_the_late_word_brings_none_back() {
    let (run, queue) = kept();
    let scene = scene_with(opened(), run);
    let (save, delete) = (button("Save", Some(place(10.0, 20.0, 80.0, 24.0))), button("Delete", Some(place(100.0, 20.0, 80.0, 24.0))));
    scene.bridge.request(scene.share());
    run_all(&queue);
    scene.bridge.heard(&pointed(THREAD, &save));
    assert!(scene.marking().is_some());

    // Pause: the strip drops the ring at once, before the platform has been asked to hold.
    let pause = scene.strip.press(ui::Intent::Pause).expect("a pause asks");
    scene.bridge.request(pause);
    assert_eq!((scene.marking(), scene.strip.live().paused), (None, Some(ui::PauseWhy::Person)));
    assert!(scene.open.live.controller().state(THREAD).lent.is_some_and(|lent| lent.held.is_none()), "the controller has not been asked yet");
    // A point that was on its way lands now, and is not rung while the share is held back.
    scene.bridge.heard(&pointed(THREAD, &delete));
    assert_eq!(scene.marking(), None);

    // Stop, before the platform has caught up with the pause: the strip ends at once, and then the platform catches up.
    let stop = scene.strip.press(ui::Intent::Stop).expect("a stop asks");
    scene.bridge.request(stop);
    assert!(matches!(scene.strip.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::Person));
    run_all(&queue);
    assert!(scene.open.live.controller().lease_of(THREAD).is_none(), "the window is taken back");
    for late in [pointed(THREAD, &save), resumed(THREAD), worked(THREAD, &save), held(THREAD, attended::Pause::Manual)] {
        scene.bridge.heard(&late);
        assert!(matches!(scene.strip.step(), ui::Step::Ended(_)), "{late:?}");
    }

    // The next share of the same Thread starts bare, and a go-on that belongs to the old one rings nothing on it.
    scene.strip.0.locked().dismiss();
    scene.bridge.request(scene.share());
    run_all(&queue);
    let live = scene.strip.live();
    assert_eq!((live.marking, live.paused, live.asking), (None, None, None));
    scene.bridge.heard(&resumed(THREAD));
    assert_eq!(scene.marking(), None);
}

#[test]
fn a_share_from_its_yes_to_its_stop_is_told_to_the_strip_in_the_order_the_controller_told_it() {
    let scene = guarded();
    scene.bridge.request(scene.share());
    scene.point("Save");
    // The stand-in platform names no place for a point, so nothing is rung in this chain: where a real Mac's mark is rung is `real_mac`, below.
    assert_eq!(scene.marking(), None);
    scene.press("Save");
    scene.answers(true);
    scene.press("Save");
    scene.answers(true);
    scene.press("Save");
    let pause = scene.strip.press(ui::Intent::Pause).expect("a pause asks");
    scene.bridge.request(pause);
    let resume = scene.strip.press(ui::Intent::Resume).expect("a go-on asks");
    scene.bridge.request(resume);
    let stop = scene.strip.press(ui::Intent::Stop).expect("a stop asks");
    scene.bridge.request(stop);

    // What the controller told, each event with the strip as it stood once the bridge had it.
    let told: Vec<String> = scene.told.locked().iter().map(|(word, shape)| format!("{word}: {shape}")).collect();
    assert_eq!(
        told,
        [
            "lent: live look",
            "looked: live look",
            "pointed: live look",
            "looked: live look",
            // The agent tried to work a window that was lent for looking: the person is asked, once, for the right to.
            "refused: live look asking Work",
            // Their yes replaces the lease. The end of the one that was replaced is not the end of the share.
            "ended: live look",
            "lent: live work",
            "looked: live work",
            "approval: live work asking Target Save",
            "approved: live work",
            "looked: live work",
            "worked: live work",
            "held: live work held Person",
            "resumed: live work",
            "ended: ended Person",
        ]
    );
}

// ---- the person's hands, over the controller's own signals and the platform's word ---------------------------------------------------

#[test]
fn what_holds_the_share_back_is_told_to_the_strip_in_its_own_words_and_takes_the_ring_and_the_question_with_it() {
    for (signal, why) in [
        (Signal::ManualInput, ui::PauseWhy::Typing),
        (Signal::FocusLost, ui::PauseWhy::Away),
        (Signal::Question { thread: THREAD.to_string() }, ui::PauseWhy::Speaking),
    ] {
        let (joined, _) = Joined::guarded(Fake::new("Fixture").with_element(Element::new("button", "Send")), Authority::Do);
        let frame = joined.look();
        assert_eq!(joined.show(&frame, "Send")["ok"], true);
        assert_eq!(code(&joined.click(&frame, "Send")), "needs_approval");
        assert!(joined.ring().is_some() && joined.asked().is_some(), "{signal:?}");

        assert!(joined.rig.controller.signal(signal.clone()), "{signal:?}");
        assert_eq!((joined.paused(), joined.ring(), joined.asked()), (Some(why), None, None), "{signal:?}");
        // The yes that was waited for is not waited for any more, and what the agent asks while it is held back is not done.
        let refused = joined.click(&frame, "Send");
        assert_eq!(code(&refused), "paused", "{signal:?}: {refused}");
        assert!(joined.rig.fake.clicks().is_empty(), "{signal:?}");
        assert_eq!(joined.ring(), None, "{signal:?}");
    }
}

#[test]
fn one_escape_is_the_apps_own_and_two_in_quick_succession_end_the_share_with_nothing_left_on_the_strip() {
    let (joined, _) = Joined::guarded(Fake::new("Fixture").with_element(Element::new("button", "Send")), Authority::Do);
    let frame = joined.look();
    assert_eq!(joined.show(&frame, "Send")["ok"], true);
    assert_eq!(code(&joined.click(&frame, "Send")), "needs_approval");

    assert!(!joined.rig.controller.signal(Signal::Escape));
    assert!(matches!(joined.step(), ui::Step::Live(_)) && joined.ring().is_some() && joined.asked().is_some(), "a first Escape is nobody's but the app's");
    joined.rig.wait(DOUBLE_ESC_MS + 1);
    assert!(!joined.rig.controller.signal(Signal::Escape), "too late to be the second");
    assert!(matches!(joined.step(), ui::Step::Live(_)));

    joined.rig.wait(DOUBLE_ESC_MS);
    assert!(joined.rig.controller.signal(Signal::Escape));
    assert!(matches!(joined.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::DoubleEscape), "{:?}", joined.step());
    assert_eq!((joined.ring(), joined.asked()), (None, None));
    assert!(joined.rig.fake.clicks().is_empty());
    let after = joined.show(&frame, "Send");
    assert_eq!((after["ok"].clone(), code(&after)), (json!(false), "revoked"), "{after}");
    assert!(matches!(joined.step(), ui::Step::Ended(_)) && joined.ring().is_none());
}

#[test]
fn the_persons_hands_on_the_window_hold_the_share_and_drop_what_stood_and_going_on_is_theirs_to_say() {
    let scene = guarded();
    scene.bridge.request(scene.share());
    // The agent may work: it asked, and the person said yes.
    scene.press("Save");
    scene.answers(true);
    // It asks to press the Save, which the person is asked about, and the ring is on it.
    let (frame, id) = scene.look("Save");
    let act = json!({ "op": "act", "frame": frame, "selector": { "id": id }, "action": { "kind": "press" } });
    let (waits, _) = scene.call(act.clone());
    assert_eq!(waits["ok"], false, "{waits}");
    scene.bridge.heard(&pointed(THREAD, &button("Save", Some(place(10.0, 20.0, 80.0, 24.0)))));
    assert!(scene.strip.live().asking.is_some() && scene.marking().is_some());

    // The platform says that the person used the window, and the poll of the app takes that in.
    scene.open.machine.stands(Standing::Paused(PausedBy::Manual));
    scene.open.live.poll();
    let live = scene.strip.live();
    assert_eq!((live.paused, live.marking, live.asking), (Some(ui::PauseWhy::Typing), None, None));
    assert!(scene.bridge.asks.locked().open.is_empty(), "no question is kept for a yes that nobody waits for");

    // What the agent asks while it is held back is not asked of the platform.
    let (held, _) = scene.call(act.clone());
    assert_eq!(held["ok"], false, "{held}");
    assert_eq!(scene.given("act"), 0);

    // Going on is the person's press. What was asked before the hands came is old, and the person is asked again.
    scene.open.machine.stands(Standing::Running);
    let resume = scene.strip.press(ui::Intent::Resume).expect("a go-on asks");
    scene.bridge.request(resume);
    assert!(scene.open.machine.said().contains(&"allow_resume".to_string()), "{:?}", scene.open.machine.said());
    assert_eq!(scene.strip.live().paused, None);
    let (old, _) = scene.call(act);
    assert_eq!(old["ok"], false, "{old}");
    let (again, _) = scene.press("Save");
    assert_eq!(again["ok"], false, "{again}");
    assert_eq!(scene.strip.live().asking.map(|asked| asked.target.label), Some("Save".to_string()));
    assert_eq!(scene.given("act"), 0);
}

// A share that the platform let go of used to come to the strip as the person's stop whichever way it was taken back: `Standing` had no word for Escape twice. It has now, so the
// two are told apart: a lease the platform says Escape took back is worded as that (`EndWhy::DoubleEscape`), and one it let go of any other way is still the person's stop.
#[test]
fn a_lease_the_platform_lets_go_of_comes_to_the_strip_as_the_persons_stop_and_one_that_escape_twice_took_back_as_that() {
    for (standing, why) in [(Standing::Revoked, ui::EndWhy::Person), (Standing::Escaped, ui::EndWhy::DoubleEscape)] {
        let scene = guarded();
        scene.bridge.request(scene.share());
        scene.press("Save");
        scene.answers(true);
        scene.press("Save");
        scene.bridge.heard(&pointed(THREAD, &button("Save", Some(place(10.0, 20.0, 80.0, 24.0)))));
        assert!(scene.strip.live().asking.is_some() && scene.marking().is_some(), "{standing:?}");

        scene.open.machine.stands(standing);
        scene.open.live.poll();
        assert!(matches!(scene.strip.step(), ui::Step::Ended(ref over) if over.why == why), "{standing:?}: {:?}", scene.strip.step());
        assert!(scene.open.live.controller().lease_of(THREAD).is_none(), "{standing:?}");
        assert!(scene.bridge.asks.locked().open.is_empty(), "{standing:?}");
        assert_eq!(scene.given("act"), 0, "{standing:?}");
        // What waited for the person is taken back first, and the end is told once, whichever way it was.
        let told = scene.told.locked().clone();
        let last_two: Vec<&str> = told.iter().rev().take(2).map(|(word, _)| *word).collect();
        assert_eq!(last_two, ["ended", "withdrawn"], "{standing:?}: {told:?}");
        let ends = told.iter().filter(|(_, shape)| shape.starts_with("ended ")).count();
        assert_eq!(ends, 1, "{standing:?}: {told:?}");
    }
}

/// What brings a share to one of the states that a stop is pressed in.
type Setup = fn(&Scene);

#[test]
fn the_stop_on_the_strip_ends_the_share_in_every_state_it_stands_in_and_what_waited_is_never_done() {
    let states: [(&str, Setup); 5] = [
        ("going", |_| {}),
        ("asked for the right to work", |scene| {
            scene.press("Save");
        }),
        ("asked about a press", |scene| {
            scene.press("Save");
            scene.answers(true);
            scene.press("Save");
        }),
        ("held back by the person", |scene| {
            let pause = scene.strip.press(ui::Intent::Pause).expect("a pause asks");
            scene.bridge.request(pause);
        }),
        ("held back by their hands", |scene| {
            scene.open.machine.stands(Standing::Paused(PausedBy::Manual));
            scene.open.live.poll();
        }),
    ];
    for (state, reach) in states {
        let scene = guarded();
        scene.bridge.request(scene.share());
        reach(&scene);

        let stop = scene.strip.press(ui::Intent::Stop).unwrap_or_else(|| panic!("a stop asks while it is {state}"));
        scene.bridge.request(stop);
        assert!(matches!(scene.strip.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::Person), "{state}: {:?}", scene.strip.step());
        assert!(scene.open.live.controller().lease_of(THREAD).is_none(), "{state}");
        assert!(scene.open.machine.said().contains(&"revoke".to_string()), "{state}: {:?}", scene.open.machine.said());
        assert_eq!(scene.given("act"), 0, "{state}");
        assert!(scene.bridge.asks.locked().open.is_empty(), "{state}");
        // Nothing of what stood is left to press: no answer, no go-on, no second stop.
        for late in [ui::Intent::Allow(FIRST_ASK), ui::Intent::Refuse(1), ui::Intent::Resume, ui::Intent::Pause, ui::Intent::Stop] {
            assert_eq!(scene.strip.press(late), None, "{state}: {late:?}");
        }
    }
}

// ---- the app's own wiring: the screen button, the station and the strip of the program ------------------------------------------------

/// The wiring that the app makes at its start, over stand-ins for the Mac and for the agent: the strip is the program's own (`Desktop`), the station is what the screen button's press is
/// handed to (`attended_ui::send`), and the bridge is the one the station opens for a Go.
struct Wired {
    station: Arc<Station>,
    machine: Arc<Machine>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Wired {
    fn drop(&mut self) {
        ui::reset();
        uninstall();
    }
}

fn wired() -> Wired {
    let alone = ALONE.locked();
    uninstall();
    ui::reset();
    let machine = Arc::new(Machine::new());
    let (run, queue) = kept();
    let station = Station::new(machine.clone(), Arc::new(Port::new()), Arc::new(Desktop), run);
    station.plug();
    station.thread_began(THREAD, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) });
    station.select(Some(THREAD));
    Wired { station, machine, queue, _alone: alone }
}

impl Wired {
    /// One press of the person on the screen button or on the strip, as the Thread's view makes it: the strip says what it means, the controller that is connected is handed that, and
    /// what waits on the platform is run. Whether the strip offered anything to hand over.
    fn press(&self, intent: ui::Intent) -> bool {
        let asked = ui::with(|strip| strip.intend(intent));
        let offered = asked.is_some();
        if let Some(request) = asked {
            ui::send(request);
        }
        run_all(&self.queue);
        offered
    }

    fn step(&self) -> ui::Step {
        ui::with(|strip| strip.step().clone())
    }

    fn live(&self) -> ui::Live {
        ui::with(|strip| strip.live().cloned()).expect("a share goes on")
    }

    /// One call of the agent's tool, as the relay hands it over.
    fn call(&self, arguments: Value) -> (Value, bool) {
        said(&self.station.relay(THREAD, &arguments))
    }
}

#[test]
fn a_press_on_the_screen_button_goes_by_the_connected_station_and_the_bridge_to_the_controller_and_what_comes_back_is_on_the_strip_that_was_pressed() {
    let wired = wired();
    assert!(ui::connected(), "the strip is joined where the door stands");
    ui::with(|strip| strip.choose(THREAD, recipient(), window(), ui::Asked::Person)).expect("a window may be chosen");

    // Show: nothing is open until the Go, and the Go opens for this Thread alone.
    assert!(!wired.station.is_open());
    assert!(wired.press(ui::Intent::Share));
    assert!(wired.station.is_open());
    assert!(matches!(wired.step(), ui::Step::Live(ref live) if live.reach == ui::Reach::Look), "{:?}", wired.step());
    assert!(wired.machine.said().iter().any(|line| line.starts_with(&format!("arm {THREAD} ")) && line.contains("acts=false")), "{:?}", wired.machine.said());

    // A point is only a point, and a press of an agent that was lent a look is refused before the platform is asked: the person is asked for the right to work, on this strip.
    let call = |arguments| wired.call(arguments);
    let (pointed, was_error) = pointed_through(&call, "Save");
    assert!(!was_error, "{pointed}");
    let (refused, _) = pressed_through(&call, "Save");
    assert_eq!(refused["ok"], false, "{refused}");
    let acts = |wired: &Wired| wired.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    assert_eq!(acts(&wired), 0);
    let ask = wired.live().asking.expect("the person is asked");
    assert_eq!(ask.kind, ui::AskKind::Work);

    // The yes is the press of the button on the question; it is the same press as every other.
    assert!(wired.press(ui::Intent::Allow(ask.id)));
    assert_eq!(wired.live().reach, ui::Reach::Work);
    assert!(wired.machine.said().iter().any(|line| line.contains("acts=true")), "{:?}", wired.machine.said());
    let (done, was_error) = pressed_through(&call, "Save");
    assert!(!was_error, "{done}");
    assert_eq!(acts(&wired), 1);

    // Pause, go on and Stop are buttons of the strip, and each reaches the platform and comes back as the strip's own state.
    assert!(wired.press(ui::Intent::Pause));
    assert_eq!(wired.live().paused, Some(ui::PauseWhy::Person));
    assert!(wired.machine.said().contains(&"call pause".to_string()), "{:?}", wired.machine.said());
    assert!(wired.press(ui::Intent::Resume));
    assert_eq!(wired.live().paused, None);
    assert!(wired.machine.said().contains(&"allow_resume".to_string()), "{:?}", wired.machine.said());

    assert!(wired.press(ui::Intent::Stop));
    assert!(matches!(wired.step(), ui::Step::Ended(ref over) if over.why == ui::EndWhy::Person), "{:?}", wired.step());
    assert!(wired.machine.said().contains(&"revoke".to_string()), "{:?}", wired.machine.said());
    assert!(!wired.station.is_open(), "the lease is over and so is what the Go opened");
    assert!(ui::connected(), "the strip stays joined for the next Go");
    assert!(!wired.press(ui::Intent::Stop), "a stop of a share that is over asks nothing");
}

// ---- the Mac's own adapter, over a made-up window, under the same bridge ------------------------------------------------------------------

/// The one test that has the Mac's adapter itself under the strip. Everything between them is the app's own: the platform of the host over the adapter (its session, its interlock and its
/// takeover are the real ones; the window, the keys and the accessibility tree are made up), the link, the controller, the agent's adapter, the bridge and the model of the strip. What is
/// not in it is the operating system: no window, key, screen or permission of this Mac is touched, and nothing is drawn.
#[cfg(target_os = "macos")]
mod real_mac {
    use super::*;
    use crate::screen::attended_host::mac::Staged;
    use crate::screen::attended_host::tests::opened_over;
    use crate::screen::attended_mac::tests::{STAGE_WINDOW, Stage};

    mod moved_window;

    struct Over {
        live: Arc<attended::Live>,
        stage: Arc<Stage>,
        strip: Arc<Own>,
        bridge: Arc<Bridge>,
        _alone: MutexGuard<'static, ()>,
    }

    impl Drop for Over {
        fn drop(&mut self) {
            uninstall();
        }
    }

    fn over() -> Over {
        let stage = Arc::new(Stage::new());
        let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
        let (live, alone) = opened_over(Arc::new(Staged(stage.clone())), policy);
        live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
        let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
        let bridge = Bridge::new(live.clone(), strip.clone(), inline());
        Over { live, stage, strip, bridge, _alone: alone }
    }

    /// The handle, in what the agent was given, of the element called `name` wherever it stands in the tree.
    fn handle_of(node: &Value, name: &str) -> Option<Value> {
        if node["name"] == name {
            return Some(node["id"].clone());
        }
        node["children"].as_array()?.iter().find_map(|child| handle_of(child, name))
    }

    impl Over {
        /// The person chooses the window and presses Show.
        fn share(&self) {
            let request = {
                let mut strip = self.strip.0.locked();
                let scope = ui::Scope::Window { id: STAGE_WINDOW, app: "Fixture App".to_string(), title: "Fixture Window".to_string() };
                strip.choose(THREAD, recipient(), scope, ui::Asked::Person).expect("a window may be chosen");
                strip.intend(ui::Intent::Share).expect("the share asks")
            };
            self.bridge.request(request);
        }

        fn call(&self, arguments: Value) -> (Value, bool) {
            said(&self.live.call(THREAD, &arguments))
        }

        /// The agent looks: the frame it was given, and the handle of the element called `name`.
        fn look(&self, name: &str) -> (Value, Value) {
            let (looked, was_error) = self.call(json!({ "op": "preview" }));
            assert!(!was_error, "{looked}");
            let id = handle_of(&looked["tree"]["root"], name).unwrap_or_else(|| panic!("{name} is in the tree: {looked}"));
            (looked["tree"]["frame"].clone(), id)
        }

        fn show(&self, frame: &Value, id: &Value) -> (Value, bool) {
            self.call(json!({ "op": "show", "frame": frame, "selector": { "id": id } }))
        }

        fn marking(&self) -> Option<ui::Highlight> {
            self.strip.live().marking
        }

        fn ended(&self) -> Option<ui::EndWhy> {
            match self.strip.step() {
                ui::Step::Ended(over) => Some(over.why),
                _ => None,
            }
        }
    }

    #[test]
    fn the_macs_own_place_for_a_point_is_rung_and_its_own_word_for_how_a_share_ended_reaches_the_strip() {
        let over = over();
        over.share();

        // A window that changed since the agent looked is not pointed at from the old look: the adapter refuses and nothing is rung.
        let (old, save) = over.look("Save");
        over.stage.rename("Save", "Save as");
        let (refused, _) = over.show(&old, &save);
        assert_eq!((refused["ok"].clone(), refused["evidence"]["code"].clone()), (json!(false), json!("stale")), "{refused}");
        assert_eq!(over.marking(), None);
        over.stage.rename("Save as", "Save");

        // The point after a look is rung where the Mac put its mark: the place of the element on the screens, in points, and the same one that the adapter gave.
        let (frame, save) = over.look("Save");
        let (pointed, was_error) = over.show(&frame, &save);
        assert!(!was_error && pointed["ok"] == true, "{pointed}");
        assert_eq!(over.marking(), Some(ring((120.0, 240.0, 80.0, 28.0), "Save")));
        let told = pointed.to_string();
        assert!(!told.contains("120") && !told.contains("240") && !told.contains("rect"), "the agent is not told where: {told}");

        // A person who drags the window while the ring is on: the next point is rung where the element is now, not where it was.
        over.stage.move_window(30.0);
        let (frame, save) = over.look("Save");
        assert_eq!(over.show(&frame, &save).0["ok"], true);
        assert_eq!(over.marking(), Some(ring((150.0, 240.0, 80.0, 28.0), "Save")));

        // A press on a lease for looking asks the person once for the right to work; their yes replaces the lease, and the press is then the adapter's own and takes the ring off.
        let press = |frame: &Value, save: &Value| over.call(json!({ "op": "act", "frame": frame, "selector": { "id": save }, "action": { "kind": "press" } }));
        let (frame, save) = over.look("Save");
        assert_eq!(press(&frame, &save).0["ok"], false);
        let ask = over.strip.live().asking.expect("the person is asked for the right to work");
        over.bridge.request(over.strip.press(ui::Intent::Allow(ask.id)).expect("an answer asks"));
        let (frame, save) = over.look("Save");
        let (done, _) = press(&frame, &save);
        assert_eq!(done["ok"], true, "{done}");
        assert_eq!(over.marking(), None);

        // No place is asked of the Mac, and none is given to it, for anything that was done: not for a look, a point or a press.
        assert!(over.stage.asked().iter().any(|request| request["op"] == "act"), "the press reached the adapter");
        for request in over.stage.asked() {
            let carried = request.to_string();
            for place in ["\"x\"", "\"y\"", "\"at\"", "\"rect\"", "\"point\"", "\"screen\""] {
                assert!(!carried.contains(place), "{place}: {carried}");
            }
        }

        // Escape twice, heard by the adapter's own takeover, is a share that ended as that. Nothing of the ring or of a question is left.
        over.stage.press_escape();
        over.stage.wait(100);
        over.stage.press_escape();
        assert_eq!(over.stage.state_and_cause(), (crate::screen::attended_mac::State::Revoked, true));
        over.live.poll();
        assert_eq!(over.ended(), Some(ui::EndWhy::DoubleEscape), "{:?}", over.strip.step());
        assert!(over.live.controller().lease_of(THREAD).is_none());
        let (late, _) = over.call(json!({ "op": "preview" }));
        assert_eq!(late["ok"], false, "{late}");

        // The stop button of the strip is the person's stop, and it is not Escape.
        over.strip.0.locked().dismiss();
        over.share();
        let (frame, save) = over.look("Save");
        assert_eq!(over.show(&frame, &save).0["ok"], true);
        assert!(over.marking().is_some());
        let stop = over.strip.press(ui::Intent::Stop).expect("a stop asks while it goes on");
        over.bridge.request(stop);
        assert_eq!(over.ended(), Some(ui::EndWhy::Person), "{:?}", over.strip.step());
        assert!(!over.stage.state_and_cause().1, "the adapter holds no Escape for what the stop button did: {:?}", over.stage.state_and_cause());
        over.live.poll();
        assert_eq!(over.ended(), Some(ui::EndWhy::Person), "the poll that follows does not make it Escape: {:?}", over.strip.step());
    }

    #[test]
    fn the_macs_word_that_the_screen_is_not_as_it_was_seen_takes_the_ring_off_and_a_refusal_that_says_nothing_of_the_screen_does_not() {
        let over = over();
        over.share();
        let (frame, save) = over.look("Save");
        assert_eq!(over.show(&frame, &save).0["ok"], true);
        let rung = ring((120.0, 240.0, 80.0, 28.0), "Save");
        assert_eq!(over.marking(), Some(rung.clone()));

        // A lease for looking is refused a press for that, which says nothing of the screen: the ring of the point that was made stays where it was.
        let (pressed, _) = over.call(json!({ "op": "act", "frame": frame, "selector": { "id": save }, "action": { "kind": "press" } }));
        assert_eq!((pressed["ok"].clone(), pressed["evidence"]["code"].clone()), (json!(false), json!("view_only")), "{pressed}");
        assert_eq!(over.marking(), Some(rung.clone()));

        // A new build calls the element by another name under the agent, which points again with the look it has: the Mac says the screen is not as it was seen, and the ring that
        // stood over the element is not left over what is there now.
        over.stage.rename("Save", "Save as");
        let (stale, _) = over.show(&frame, &save);
        assert_eq!((stale["ok"].clone(), stale["evidence"]["code"].clone()), (json!(false), json!("stale")), "{stale}");
        assert_eq!(over.marking(), None);

        // The element has its name again: a look rings nothing, and the point after it rings where the element is, as a ring of its own and not the old one come back.
        over.stage.rename("Save as", "Save");
        let (frame, save) = over.look("Save");
        assert_eq!(over.marking(), None);
        assert_eq!(over.show(&frame, &save).0["ok"], true);
        assert_eq!(over.marking(), Some(rung));
    }

    #[test]
    fn a_request_on_the_look_before_the_window_changed_is_refused_late_and_leaves_the_ring_of_the_point_that_followed_the_new_look() {
        let over = over();
        over.share();
        let (old, save) = over.look("Save");
        assert_eq!(over.show(&old, &save).0["ok"], true);
        assert_eq!(over.marking(), Some(ring((120.0, 240.0, 80.0, 28.0), "Save")));

        // A new build calls the element by another name and the person has dragged the window: another screen, and no request was made while it changed. The agent looks at it again and
        // points at the element where it is now.
        over.stage.rename("Save", "Save as");
        over.stage.move_window(30.0);
        let (fresh, save_as) = over.look("Save as");
        assert_ne!(fresh, old, "the Mac says it is another screen");
        assert_eq!(over.show(&fresh, &save_as).0["ok"], true);
        let rung = ring((150.0, 240.0, 80.0, 28.0), "Save as");
        assert_eq!(over.marking(), Some(rung.clone()));

        // A request that was made on the look before is refused, late, as one of a screen that is old, and the ring of the new look is left as it is.
        let (late, _) = over.show(&old, &save);
        assert_eq!((late["ok"].clone(), late["evidence"]["code"].clone()), (json!(false), json!("stale")), "{late}");
        assert_eq!(over.marking(), Some(rung));

        // The screen changes again under the ring, and the request that names the screen of the ring is refused as the Mac sees it: that one is about the ring, and it goes.
        over.stage.rename("Save as", "Save once more");
        let (stale, _) = over.show(&fresh, &save_as);
        assert_eq!((stale["ok"].clone(), stale["evidence"]["code"].clone()), (json!(false), json!("stale")), "{stale}");
        assert_eq!(over.marking(), None);
    }
}
