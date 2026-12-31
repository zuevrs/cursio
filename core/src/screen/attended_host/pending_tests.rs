//! An action that is prepared and not yet made, when the person takes over: the Mac's adapter over a made-up window, under the controller and the guard that the app puts over it, with the
//! calls that the strip, the voice and the keys make. A press that waits for a yes, one that is on its way to the element, one that is queued behind it: none of them is made after the
//! person's hands, their voice, Esc twice, the stop button or a new yes have come in, and nothing that was said yes to is carried over to what comes after. The same holds for a window that
//! is closed, or whose number is another process's, while it is lent: the lease is over at the next tick, with or without an action waiting, and nothing is lent again until the person chooses
//! the window and says yes again.
//!
//! No window, key, screen, microphone or permission of this Mac is touched: what is not tried here is the real operating system (the tap that hears the keys, the accessibility call that
//! presses, the microphone and a real Esc on a real window).

use super::mac::Staged;
use super::policy::{GuardPolicy, Sight};
use super::tests::{THREAD, initialize, opened_over, said};
use crate::screen::attended::{Authority, Code, Event, Heard, Live, Pause, uninstall};
use crate::screen::attended_mac::{OFF_SCREEN_MS, State};
use crate::screen::attended_mac::tests::{Hands, STAGE_WINDOW, Stage};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard};

mod replace;

/// The person has the Thread open and the window in front.
struct Eyes;

impl Sight for Eyes {
    fn selected(&self) -> Option<String> {
        Some(THREAD.to_string())
    }

    fn foreground(&self) -> bool {
        true
    }
}

/// The adapter over the made-up window, under the controller and the guard, and what a person has at hand to take over.
struct Wired {
    live: Arc<Live>,
    stage: Arc<Stage>,
    events: Arc<Mutex<Vec<Event>>>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Wired {
    fn drop(&mut self) {
        uninstall();
    }
}

/// A made-up window in which the button `Save` is called `named`, so that a press of it is, or is not, one that the guard asks the person about.
fn wired(named: &str) -> Wired {
    let stage = Arc::new(Stage::new());
    stage.rename("Save", named);
    let policy = GuardPolicy::new(Arc::new(Eyes));
    let (live, alone) = opened_over(Arc::new(Staged(stage.clone())), policy.clone());
    policy.attach(live.controller());
    let events = Arc::new(Mutex::new(Vec::new()));
    live.controller().subscribe({
        let events = events.clone();
        move |event| events.locked().push(event.clone())
    });
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    Wired { live, stage, events, _alone: alone }
}

/// The handle, in what the agent was given, of the element called `name` wherever it stands in the tree.
fn handle_of(node: &Value, name: &str) -> Option<Value> {
    if node["name"] == name {
        return Some(node["id"].clone());
    }
    node["children"].as_array()?.iter().find_map(|child| handle_of(child, name))
}

fn code(reply: &Value) -> &str {
    reply["evidence"]["code"].as_str().unwrap_or("")
}

/// Waits until `ready` says yes, and says whether it did before the deadline of a quiet machine times the slack of this one: the deadline only ends a hang.
fn becomes(ready: impl Fn() -> bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
    while !ready() {
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::yield_now();
    }
    true
}

impl Wired {
    /// The person's yes: the window of the made-up app is lent for work.
    fn share(&self) {
        self.live.share(THREAD, STAGE_WINDOW, Authority::Do, 600_000).expect("the person's yes is taken");
    }

    fn call(&self, arguments: Value) -> Value {
        said(&self.live.call(THREAD, &arguments)).0
    }

    /// The agent looks: the frame it was given, and the handle of the element called `name`.
    fn look(&self, name: &str) -> (Value, Value) {
        let looked = self.call(json!({ "op": "preview" }));
        let id = handle_of(&looked["tree"]["root"], name).unwrap_or_else(|| panic!("{name} is in the tree: {looked}"));
        (looked["tree"]["frame"].clone(), id)
    }

    /// The agent presses the element `id` of the look `frame`.
    fn press(&self, frame: &Value, id: &Value) -> Value {
        self.call(json!({ "op": "act", "frame": frame, "selector": { "id": id }, "action": { "kind": "press" } }))
    }

    /// What was really pressed in the made-up app, as the window, the kind and the name of what stood there.
    fn pressed(&self) -> Vec<(u32, String, String)> {
        self.stage.pressed()
    }

    /// The question that is put to the person now: the number of the last one that was asked.
    fn question(&self) -> Option<String> {
        self.events.locked().iter().rev().find_map(|event| match event {
            Event::Approval { id, .. } => Some(id.clone()),
            _ => None,
        })
    }

    /// Where the lease stands in the controller: over, or held back for the reason that is told.
    fn held(&self) -> Option<Pause> {
        self.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
    }

    fn lease(&self) -> Option<String> {
        self.live.controller().lease_of(THREAD)
    }

    /// The person says something to the Thread while it works, which is talk to the agent.
    fn talks(&self) {
        let front = |_: &Value| json!({ "ok": true, "route": "pass", "why": "talk" });
        let heard = self.live.controller().hear(&front, THREAD, &json!({ "source": "typed", "text": "wait, what is that for?" }), None);
        assert!(matches!(heard, Heard::Pass), "{heard:?}");
    }

    /// The person says the stop word.
    fn says_stop(&self) {
        let front = |_: &Value| json!({ "ok": true, "route": "ask", "request": { "v": 1, "op": "stop" }, "consume": true });
        let heard = self.live.controller().hear(&front, THREAD, &json!({ "source": "typed", "text": "stop" }), None);
        assert!(matches!(&heard, Heard::Asked { reply, .. } if reply["ok"] == true), "{heard:?}");
    }
}

/// What the person does to take over from an agent that works their window.
#[derive(Clone, Copy, Debug)]
enum Trigger {
    /// A mouse button goes down.
    Click,
    /// Esc, and Esc again.
    EscapeTwice,
    /// Words to the agent, which hold the lease back.
    Question,
    /// The Pause of the strip.
    PauseButton,
    /// The stop word.
    StopWord,
    /// The Stop of the strip.
    StopButton,
    /// A yes to a window again, while a lease is held: the lease that was there is replaced.
    NewYes,
}

use Trigger::{Click, EscapeTwice, NewYes, PauseButton, Question, StopButton, StopWord};

const ALL: [Trigger; 7] = [Click, EscapeTwice, Question, PauseButton, StopWord, StopButton, NewYes];

/// The names of the buttons whose press needs the person's own yes on the screen: one sends, one deletes, one grants a permission.
const ASKED: [&str; 3] = ["Send", "Delete", "Allow"];

/// Every way of taking over, for every kind of step that is asked about first.
fn every_step_asked() -> impl Iterator<Item = (&'static str, Trigger)> {
    ASKED.into_iter().flat_map(|name| ALL.into_iter().map(move |trigger| (name, trigger)))
}

impl Trigger {
    /// It happens, with nothing being done to the window at that moment. What the keys and the mouse do is heard by the takeover of the adapter and reaches the controller when the host
    /// next asks where the lease stands.
    fn happens(self, day: &Wired) {
        match self {
            Click => {
                day.stage.the_person(Hands::Click);
                day.live.poll();
            }
            EscapeTwice => {
                day.stage.the_person(Hands::EscapeTwice);
                day.live.poll();
            }
            Question => day.talks(),
            PauseButton => day.live.hold(THREAD),
            StopWord => day.says_stop(),
            StopButton => day.live.take_back(),
            NewYes => day.share(),
        }
    }

    /// Whether the lease is held back and only the person's go on lets it work again, and not over.
    fn holds(self) -> bool {
        matches!(self, Click | Question | PauseButton)
    }

    /// What the person does to have a lease that works again: they go on, or they say yes to the window once more. A new yes was said already by the trigger that is one.
    fn goes_on(self, day: &Wired) {
        match self {
            NewYes => {}
            _ if self.holds() => day.live.go_on(THREAD).expect("the person goes on"),
            _ => day.share(),
        }
    }
}

#[test]
fn a_press_that_is_on_its_way_to_the_element_is_not_made_when_the_hands_or_the_escape_of_the_person_come_in() {
    for hands in [Hands::Click, Hands::EscapeTwice] {
        let day = wired("Save");
        day.share();
        let (frame, save) = day.look("Save");
        day.stage.during_the_next_press(hands);

        let stopped = day.press(&frame, &save);
        assert_eq!(stopped["ok"], false, "{hands:?}: {stopped}");
        assert!(day.pressed().is_empty(), "{hands:?}: the press was made after the person's hands had come in");

        // What is asked before the controller has heard of it is refused by the adapter, which heard the person first: not one press is made.
        let early = day.press(&frame, &save);
        assert_eq!(early["ok"], false, "{hands:?}: {early}");
        assert!(day.pressed().is_empty(), "{hands:?}: a press was made between the person's hands and the tick that tells the controller");

        // The controller is told on the next tick, and what is asked after it is refused for what the person did: not one press is made.
        day.live.poll();
        let after = day.press(&frame, &save);
        assert_eq!(after["ok"], false, "{hands:?}: {after}");
        assert_eq!(code(&after), if matches!(hands, Hands::Click) { "paused" } else { "no_lease" }, "{hands:?}: {after}");
        assert!(day.pressed().is_empty(), "{hands:?}");

        // The person has the control again; what the agent looked at before is old, and one new look is all that is needed for one press.
        match hands {
            Hands::Click => day.live.go_on(THREAD).expect("the person goes on"),
            Hands::EscapeTwice => day.share(),
        }
        // The interrupted native press invalidated the binding before poll. Neither Resume nor a new grant restores it.
        let retired = day.press(&frame, &save);
        assert_eq!((retired["ok"].clone(), code(&retired)), (json!(false), "look_first"), "{hands:?}: {retired}");
        assert!(day.pressed().is_empty(), "{hands:?}: the retired handle must not reach the window");
        let (frame, save) = day.look("Save");
        assert_eq!(day.press(&frame, &save)["ok"], true, "{hands:?}");
        assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{hands:?}");
    }
}

#[test]
fn a_press_that_is_held_at_the_element_is_not_made_when_the_person_speaks_pauses_stops_or_says_yes_again_and_what_waits_behind_it_is_not_made_either() {
    for word in [Question, PauseButton, StopWord, StopButton, NewYes] {
        let day = wired("Save");
        day.share();
        let first = day.lease().expect("a lease");
        let (frame, save) = day.look("Save");
        let (reached, held) = channel();
        let (go, wait) = channel();
        day.stage.hold_the_next_press(reached, wait);

        let (pressing, queued, heard) = std::thread::scope(|scope| {
            let pressing = scope.spawn(|| day.press(&frame, &save));
            held.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("the press is held at the element");
            // A second one is asked while the first is held: it waits for its turn, and its turn comes after the person's word.
            let queueing = scope.spawn(|| day.press(&frame, &save));
            let saying = scope.spawn(|| word.happens(&day));
            // What the person said takes its effect while the press is still held: the lease is not running any more.
            let heard = becomes(|| day.stage.state_and_cause().0 != State::Running);
            go.send(()).expect("the press is waiting");
            saying.join().expect("the word was taken");
            (pressing.join().expect("the press ended"), queueing.join().expect("the queued press ended"), heard)
        });
        assert!(heard, "{word:?}: the word waited for the press that was held, and the press was left to be made");
        assert_eq!(pressing["ok"], false, "{word:?}: {pressing}");
        assert_eq!(queued["ok"], false, "{word:?}: {queued}");
        assert!(day.pressed().is_empty(), "{word:?}: a press was made after the person's word");

        // What the controller holds is what the person said, and it is not as if nothing was said.
        if word.holds() {
            assert!(day.held().is_some(), "{word:?}: the lease is held back");
        } else if matches!(word, NewYes) {
            assert!(day.lease().is_some_and(|lease| lease != first), "{word:?}: the lease is the new one");
        } else {
            assert_eq!(day.lease(), None, "{word:?}: the lease is over");
        }

        // The look that the held press was made from is old for whatever the person lets work again, and one new look is all that is needed for one press.
        word.goes_on(&day);
        assert_eq!(day.press(&frame, &save)["ok"], false, "{word:?}");
        assert!(day.pressed().is_empty(), "{word:?}");
        let (frame, save) = day.look("Save");
        assert_eq!(day.press(&frame, &save)["ok"], true, "{word:?}");
        assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{word:?}");
    }
}

#[test]
fn a_yes_that_comes_after_the_person_took_over_is_no_yes_and_the_press_is_asked_about_again() {
    for (name, trigger) in every_step_asked() {
        let day = wired(name);
        day.share();
        let (frame, allow) = day.look(name);
        let asked = day.press(&frame, &allow);
        assert_eq!(code(&asked), "needs_approval", "{name} {trigger:?}: {asked}");
        let question = day.question().expect("the person is asked");

        trigger.happens(&day);

        // The yes comes after: the question is not there to be said yes to, and the agent that asks again is not given what was not said.
        assert!(day.live.controller().approve(THREAD, &question).is_err(), "{name} {trigger:?}: a yes came to a question that was taken away");
        assert_eq!(day.press(&frame, &allow)["ok"], false, "{name} {trigger:?}");
        assert!(day.pressed().is_empty(), "{name} {trigger:?}: the permission was given without a yes");

        // The person has the control again, and a press is asked about once more, as a new question that only a new yes answers.
        trigger.goes_on(&day);
        let (frame, allow) = day.look(name);
        let again = day.press(&frame, &allow);
        assert_eq!(code(&again), "needs_approval", "{name} {trigger:?}: {again}");
        let new_question = day.question().expect("the person is asked again");
        assert_ne!(new_question, question, "{name} {trigger:?}: the question is a new one");
        assert!(day.pressed().is_empty(), "{name} {trigger:?}");
        day.live.controller().approve(THREAD, &new_question).expect("the yes to the new question is taken");
        assert_eq!(day.press(&frame, &allow)["ok"], true, "{name} {trigger:?}");
        assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), name.to_string())], "{name} {trigger:?}: one press, for the yes that was said");
    }
}

#[test]
fn a_yes_that_was_said_before_the_person_took_over_is_not_carried_over_to_the_press_that_comes_after() {
    for (name, trigger) in every_step_asked() {
        let day = wired(name);
        day.share();
        let (frame, allow) = day.look(name);
        assert_eq!(code(&day.press(&frame, &allow)), "needs_approval", "{name} {trigger:?}");
        let question = day.question().expect("the person is asked");
        day.live.controller().approve(THREAD, &question).expect("the person says yes");

        // The yes is said, and the person takes over before the agent asks again.
        trigger.happens(&day);
        assert_eq!(day.press(&frame, &allow)["ok"], false, "{name} {trigger:?}");
        assert!(day.pressed().is_empty(), "{name} {trigger:?}: the press was made after the person took over");

        // The agent asks again once it may: what was said yes to before is not said yes to now.
        trigger.goes_on(&day);
        let (frame, allow) = day.look(name);
        let again = day.press(&frame, &allow);
        assert_eq!(code(&again), "needs_approval", "{name} {trigger:?}: {again}");
        assert!(day.pressed().is_empty(), "{name} {trigger:?}: the permission was given with a yes that was said before");
    }
}

#[test]
fn what_an_agent_holds_of_a_window_is_nothing_to_a_window_that_came_to_have_its_number_or_its_handles() {
    // The number of the window is another process's when the person says yes again: the look and the handles that were of the process that was lent are of no use in it.
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");
    day.live.take_back();
    day.stage.give_the_window_number_to_another_process();
    day.share();
    let refused = day.press(&frame, &save);
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "stale"), "{refused}");
    assert!(day.pressed().is_empty(), "a press for the old process was made in the one that has its number");
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true);
    assert_eq!(day.pressed().len(), 1);
    drop(day);

    // The number is another process's before the person says anything: the lease is for the process that was lent, and a press is not made in the other one. The lease ends.
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");
    day.stage.give_the_window_number_to_another_process();
    let gone = day.press(&frame, &save);
    assert_eq!((gone["ok"].clone(), code(&gone)), (json!(false), "window_gone"), "{gone}");
    assert!(day.pressed().is_empty());
    assert_eq!(day.lease(), None, "the lease of the window that is gone is over");
    drop(day);

    // The person lends another window of the same app, whose elements have the very handles of the first: a look of the first is not good in it, nor is a handle that it gave.
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");
    day.stage.open_another_window(STAGE_WINDOW + 1, "Second Window");
    day.live.share(THREAD, STAGE_WINDOW + 1, Authority::Do, 600_000).expect("the second window is lent");
    let (second, same) = day.look("Save");
    assert_eq!(same, save, "the second window has the handle of the first: the identifier is the same, the element is another");
    let refused = day.press(&frame, &save);
    // Previewing the second grant discarded the first binding. Only a retained mismatched binding reports stale.
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "look_first"), "{refused}");
    assert!(day.pressed().is_empty(), "a press that was prepared for the first window was made in the second");
    assert_eq!(day.press(&second, &same)["ok"], true);
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW + 1, "AXButton".to_string(), "Save".to_string())]);
}

#[test]
fn a_window_that_was_closed_ends_its_lease_at_the_tick_with_nothing_asked_of_it_and_nothing_pending() {
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");
    assert!(day.lease().is_some());

    // The window is closed. The system lists what is on the screen, so a window that is missing is given a moment to come back before it is taken for closed.
    day.stage.close_the_window();
    day.live.poll();
    assert!(day.lease().is_some(), "a window that was missed once is not told closed at the first tick");

    day.stage.wait(OFF_SCREEN_MS);
    day.live.poll();
    assert_eq!(day.lease(), None, "the lease of a window that is closed is over at the tick: no request found it out and no action was waiting");
    assert_eq!(day.stage.state_and_cause().0, State::Idle, "and the adapter holds nothing for it");
    let late = day.press(&frame, &save);
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "no_lease"), "{late}");
    assert!(day.pressed().is_empty());
}

#[test]
fn a_window_that_is_off_the_screen_for_a_moment_keeps_its_lease_and_one_that_is_called_something_else_is_the_same_window() {
    let day = wired("Save");
    day.share();

    // Hidden, or in another Space, and back before the moment is over; the count begins anew each time the window is missed.
    for _ in 0..3 {
        day.stage.put_the_window_away(true);
        day.live.poll();
        day.stage.wait(OFF_SCREEN_MS - 1);
        day.live.poll();
        day.stage.put_the_window_away(false);
        day.live.poll();
        day.stage.wait(OFF_SCREEN_MS);
    }
    assert!(day.lease().is_some(), "a window that comes back is not lost");

    // Its title is no word of which window it is: a page that was loaded, a document that was saved.
    day.stage.retitle_the_window("Saved just now");
    day.stage.wait(OFF_SCREEN_MS * 5);
    day.live.poll();
    assert!(day.lease().is_some(), "a window that is called something else is the one that was lent");
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true);
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())]);
}

#[test]
fn a_press_that_waits_for_a_yes_is_not_made_when_its_window_was_closed_before_the_yes_came() {
    let day = wired("Delete");
    day.share();
    let (frame, delete) = day.look("Delete");
    assert_eq!(code(&day.press(&frame, &delete)), "needs_approval");
    let question = day.question().expect("the person is asked");

    // The window is closed. The moment that a missing window is given is counted from the first tick that misses it, and the clock of a test goes on only when it is told to.
    day.stage.close_the_window();
    day.live.poll();
    assert!(day.lease().is_some(), "a window that was missed once is not told closed at the first tick");

    day.stage.wait(OFF_SCREEN_MS);
    day.live.poll();
    assert_eq!(day.lease(), None, "the lease is over, with a question still open for it");

    // The yes comes after: the question went with the lease, and the agent that asks again is not given what was not said.
    assert!(day.live.controller().approve(THREAD, &question).is_err(), "a yes came to a question about a window that is closed");
    assert_eq!(day.press(&frame, &delete)["ok"], false);
    assert!(day.pressed().is_empty(), "a press was made in a window that is closed");
}

#[test]
fn a_number_that_another_process_came_to_have_ends_the_lease_at_once_and_what_the_agent_held_is_good_for_nothing() {
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");
    day.stage.give_the_window_number_to_another_process();

    // No moment is given to a window that is another process's: the window that was lent is not there, whatever else is.
    day.live.poll();
    assert_eq!(day.lease(), None, "the lease of a window whose number is another process's is over at the first tick");
    let late = day.press(&frame, &save);
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), "no_lease"), "{late}");
    assert!(day.pressed().is_empty(), "a press was made in the window that has the number now");
}

#[test]
fn after_a_loss_nothing_is_lent_again_until_the_person_chooses_and_says_yes_and_then_it_is_the_window_that_they_chose() {
    let day = wired("Save");
    day.share();
    let (frame, save) = day.look("Save");

    // The window is closed, and another window of the same app is there in its place. The moment that a missing window is given is counted from the first tick that misses it.
    day.stage.open_another_window(STAGE_WINDOW + 1, "Second Window");
    day.stage.close_the_window();
    day.live.poll();
    assert!(day.lease().is_some(), "a window that was missed once is not told closed at the first tick");

    day.stage.wait(OFF_SCREEN_MS);
    day.live.poll();
    day.live.poll();
    assert_eq!(day.lease(), None, "the lease is over, and no lease was made for the window that is there now");
    assert_eq!(day.press(&frame, &save)["ok"], false);
    assert!(day.pressed().is_empty(), "what the agent held of the window that is closed was used in the one that is open");

    // The person chooses the window and says yes: that window is lent, and no other.
    day.live.share_chosen(THREAD, STAGE_WINDOW + 1, "Fixture App", Authority::Do, 600_000).expect("a fresh choice and a fresh yes are taken");
    let (second, same) = day.look("Save");
    assert_eq!(day.press(&second, &same)["ok"], true);
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW + 1, "AXButton".to_string(), "Save".to_string())]);
}

#[test]
fn a_window_whose_number_another_app_has_now_is_not_lent_for_a_choice_that_was_made_before() {
    let day = wired("Save");
    day.stage.give_the_window_number_to_another_app("Another App");

    // The list showed the window of the first app at that number; what has the number now is another app's, and a yes to it is for a window that is not what was shown.
    let refused = day.live.share_chosen(THREAD, STAGE_WINDOW, "Fixture App", Authority::Do, 600_000).expect_err("the window that was chosen is not there");
    assert_eq!(refused.code, Code::WindowGone);
    assert_eq!(day.lease(), None);
    assert_eq!(day.stage.state_and_cause().0, State::Idle, "and the adapter was not armed on it");

    // Chosen again as what it is now, it is lent.
    day.live.share_chosen(THREAD, STAGE_WINDOW, "Another App", Authority::Do, 600_000).expect("the window that is there is lent when it is the one that was chosen");
    assert!(day.lease().is_some());
}
