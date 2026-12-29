//! One lease, interrupted again and again by the person: the first hand on the mouse, a clarification spoken over the agent, a go on, a second clarification, two Escapes.
//!
//! `signal_tests` and `talk_hold_tests` stand a rig up for each signal. A person's work with an agent is one lease with all of them in a row, so what is pinned here is that none of them leaves
//! something behind for the next to find: a yes that a hand cut off does not come back, no word is a yes or a go on, a go on looks at the window again before anything is done, and what two
//! Escapes end is ended for good, with whatever was asked or said yes to, and nothing of it is in the lease that the person lends next. All of it is the real controller over the stand-in window
//! of `rig`, with a clock that moves only when it is told to: no hand, no microphone, no key, no window of the system and no agent.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Authority, Code, DOUBLE_ESC_MS, Ears, Ended, Event, Grant, Hearing, Pause, Signal, State};
use crate::screen::attended_voice;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn ears_of(rig: &Rig) -> Ears {
    Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), THREAD)
}

/// Why the lease is held back, as the Thread's strip says it, and none when it is not. It looks at nothing, so asking it never changes what the agent has seen.
fn held_by(rig: &Rig) -> Option<Pause> {
    rig.controller.state(THREAD).lent.and_then(|lent| lent.held)
}

/// Whether the lease is held back, as the agent that holds it finds out when it looks. Only asked while it is: a look that is let through is a look that was made.
fn held(rig: &Rig, grant: &Grant) -> bool {
    code(&rig.look(THREAD, grant)) == "paused"
}

/// Whether the lease that stands is the one that the person's yes made at the start, and no other.
fn is_the_one_lease(rig: &Rig, grant: &Grant) -> bool {
    rig.controller.lease_of(THREAD).as_deref() == Some(grant.lease.as_str())
}

fn count(rig: &Rig, is: fn(&Event) -> bool) -> usize {
    rig.told().iter().filter(|event| is(event)).count()
}

/// Why each hold of the lease was made, in order.
fn held_for(rig: &Rig) -> Vec<Pause> {
    rig.told()
        .into_iter()
        .filter_map(|event| match event {
            Event::Held { why, .. } => Some(why),
            _ => None,
        })
        .collect()
}

fn done(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

/// The agent does `steps` one after the other (`replay`): each is looked for afresh and is as much a request as an `act` of its own.
fn replay(rig: &Rig, grant: &Grant, steps: &Value) -> Value {
    rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "recipe": steps }),
    )
}

/// The person does `signals` at the moment the policy is asked about a step that carries their yes: the yes has been spent on it and the platform has not yet made it.
fn person_acts_on_the_step_with_the_yes(rig: &Rig, signals: Vec<Signal>) {
    let (asked, controller) = (Arc::clone(&rig.asked), Arc::clone(&rig.controller));
    *rig.during.locked() = Some(Arc::new(move || {
        let carries_the_yes = asked.locked().last().is_some_and(|request| !request["host"]["approval"].is_null());
        if carries_the_yes {
            for signal in &signals {
                controller.signal(signal.clone());
            }
        }
    }));
}

#[test]
fn a_spoken_stop_cuts_off_a_press_during_the_guard_check_before_any_words_arrive() {
    for words in ["Стой, только покажи!", "Stop, just show me."] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        let mut ears = ears_of(&rig);
        ears.agent_works(true);
        ears.opened("c1", Duration::ZERO);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(held_by(&rig), None, "opening a microphone alone interrupts nothing");
        let controller = rig.controller.clone();
        *rig.during.locked() = Some(Arc::new(move || controller.talk_spoke(THREAD, "c1")));
        let cut = rig.click(THREAD, &grant, &frame, "Save");
        *rig.during.locked() = None;
        assert_eq!(code(&cut), "paused", "{cut}");
        assert_eq!((held_by(&rig), rig.fake.pauses()), (Some(Pause::Question), 1));
        ears.partial("c1", words);
        assert!(done(&ears.said("c1", words)), "{words}");
        assert_eq!(rig.controller.lease_of(THREAD), None);
        assert!(!rig.controller.signal(Signal::Resume));
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "revoked");
        assert!(rig.fake.clicks().is_empty());
    }
}

#[test]
fn dictation_can_report_the_same_opening_through_fresh_ears_at_onset() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    ears_of(&rig).opened("dictation-1", Duration::ZERO);
    ears_of(&rig).agent_works(true);
    ears_of(&rig).spoke("dictation-0");
    assert_eq!(held_by(&rig), None);
    ears_of(&rig).spoke("dictation-1");
    assert!(held(&rig, &grant));
}

#[test]
fn a_call_open_before_the_thread_is_bound_can_interrupt_a_click_but_cannot_resume_it() {
    let rig = Rig::new();
    let mut ears = ears_of(&rig);
    ears.opened("older", Duration::ZERO);
    ears.opened("current", Duration::ZERO);
    let grant = rig.grant(THREAD, Authority::Do);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    ears.agent_works(true);
    ears.spoke("older");
    assert_eq!(held_by(&rig), None, "a late onset from the previous capture is ignored");
    ears.agent_works(false);
    let ears = Arc::new(std::sync::Mutex::new(ears));
    let speaking = ears.clone();
    *rig.during.locked() = Some(Arc::new(move || speaking.locked().spoke("current")));
    let cut = rig.click(THREAD, &grant, &frame, "Save");
    *rig.during.locked() = None;
    assert_eq!(code(&cut), "paused", "{cut}");
    assert_eq!((held_by(&rig), rig.fake.pauses()), (Some(Pause::Question), 1));
    assert!(rig.fake.clicks().is_empty());
    rig.wait(500);
    ears.locked().said("current", "continue");
    assert!(held(&rig, &grant), "no opening time was known to the controller");
    ears.locked().opened("next", Duration::ZERO);
    assert!(done(&ears.locked().said("next", "continue")));
    assert_eq!(held_by(&rig), None);
}

#[test]
fn an_idle_report_cannot_hide_a_click_from_the_start_of_a_clarification() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let mut ears = ears_of(&rig);
    ears.agent_works(false);
    ears.opened("interrupt", Duration::ZERO);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let controller = rig.controller.clone();
    *rig.during.locked() = Some(Arc::new(move || {
        controller.agent_works(THREAD, false);
        controller.talk_spoke(THREAD, "interrupt");
    }));
    let cut = rig.click(THREAD, &grant, &frame, "Save");
    *rig.during.locked() = None;
    assert_eq!(code(&cut), "paused", "{cut}");
    assert_eq!(held_by(&rig), Some(Pause::Question));
    assert!(rig.controller.signal(Signal::Resume));
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "stale");
    assert!(rig.fake.clicks().is_empty());

    let fresh = rig.look(THREAD, &grant);
    assert_eq!(rig.click(THREAD, &grant, &fresh["frame"], "Save")["ok"], true);
    ears.opened("next", Duration::ZERO);
    ears.spoke("next");
    assert_eq!(held_by(&rig), None, "completion restores idle handling");
}

#[test]
fn an_idle_report_never_preserves_a_pending_or_approved_click_across_speech() {
    for approved in [false, true] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        rig.needs_approval_for(&["Delete"]);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval");
        let question = rig.question().unwrap();
        if approved {
            rig.controller.approve(THREAD, &question).unwrap();
        }
        let mut ears = ears_of(&rig);
        ears.agent_works(false);
        ears.opened("interrupt", Duration::ZERO);
        ears.spoke("interrupt");
        assert_eq!(held_by(&rig), Some(Pause::Question));
        assert!(rig.controller.approve(THREAD, &question).is_err());
        assert!(rig.controller.signal(Signal::Resume));
        let fresh = rig.look(THREAD, &grant);
        assert_eq!(code(&rig.click(THREAD, &grant, &fresh["frame"], "Delete")), "needs_approval");
        assert!(rig.fake.clicks().is_empty());
    }
}

#[test]
fn a_direct_press_is_work_even_with_an_idle_agent_and_does_not_survive_resume() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let mut ears = ears_of(&rig);
    let press = rig.controller.begin_voice_press(THREAD, &grant.lease).expect("one press");
    ears.agent_works(false);
    ears.opened("interrupt", Duration::ZERO);
    ears.spoke("interrupt");
    assert_eq!(held_by(&rig), Some(Pause::Question));
    assert!(rig.controller.signal(Signal::Resume));
    assert!(!press.current(), "the earlier command cannot proceed under the same lease after a resume");
    drop(press);
    let next = rig.controller.begin_voice_press(THREAD, &grant.lease).expect("a new command");
    assert!(next.current());
    drop(next);
    ears.opened("after", Duration::ZERO);
    ears.spoke("after");
    assert_eq!(held_by(&rig), None, "completion restores the idle agent's state");
}

#[test]
fn the_first_order_and_sounds_from_an_old_capture_do_not_stop_the_window() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let mut ears = ears_of(&rig);
    ears.agent_works(false);
    ears.opened("first", Duration::ZERO);
    ears.spoke("first");
    assert_eq!(ears.said("first", "press Save"), Hearing::Go);
    ears.agent_works(true);
    ears.opened("next", Duration::ZERO);
    rig.controller.talk_spoke(THREAD, "first");
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    assert_eq!(rig.fake.pauses(), 0);
}

#[test]
fn a_hand_a_clarification_and_two_escapes_in_a_row_leave_one_lease_in_the_persons_control() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "Remove")));
    rig.needs_approval_for(&["Delete", "Remove"]);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears_of(&rig);
    ears.agent_works(true);

    // Before anyone interrupts, the agent looks and works, and is let.
    let first_look = rig.look(THREAD, &grant);
    let saved = rig.click(THREAD, &grant, &first_look["frame"], "Save");
    assert_eq!(saved["ok"], true, "{saved}");
    let frame = saved["frame"].clone();
    assert_eq!(rig.fake.clicks(), ["Save"]);
    assert_eq!((held_by(&rig), rig.fake.pauses()), (None, 0));

    // The agent has two steps to do and the first needs the person's own yes: they are asked, and they say yes.
    let steps = json!([
        { "selector": { "role": "button", "name": "Delete" }, "action": "click" },
        { "selector": { "role": "button", "name": "Save" }, "action": "click" },
    ]);
    let asked = replay(&rig, &grant, &steps);
    assert_eq!(code(&asked), "needs_approval", "{asked}");
    assert_eq!(asked["evidence"]["replayed"], 0, "{asked}");
    let first = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &first).expect("the person's yes is taken");

    // The agent does them, and the person's hand lands on the mouse after the yes was spent on the first step and before the window was made to do it.
    person_acts_on_the_step_with_the_yes(&rig, vec![Signal::ManualInput]);
    let cut = replay(&rig, &grant, &steps);
    *rig.during.locked() = None;
    assert_eq!(code(&cut), "paused", "{cut}");
    assert_eq!(cut["evidence"]["replayed"], 0, "{cut}");
    assert_eq!(rig.fake.clicks(), ["Save"], "neither the step nor the one after it was made: the hand came first");
    assert_eq!((held_by(&rig), rig.fake.pauses()), (Some(Pause::Manual), 1), "the window's backend dropped what it had queued, once");
    assert!(held(&rig, &grant) && is_the_one_lease(&rig, &grant));
    assert!(rig.controller.approve(THREAD, &first).is_err(), "the yes was spent on a step that did not happen: it cannot be given again");

    // The person speaks to the agent while the lease is held. Nothing they say gives it back, nothing is held a second time, and no word is a yes.
    rig.wait(400);
    ears.opened("c1", Duration::ZERO);
    rig.wait(300);
    ears.partial("c1", "wait why would you delete that");
    for words in ["wait why would you delete that one", "yes", "yes please", "go ahead", "do it"] {
        assert_eq!(ears.said("c1", words), Hearing::Go, "{words}: it goes on to the agent as talk");
    }
    assert_eq!(held_for(&rig), [Pause::Manual], "the first reason stands");
    assert_eq!((rig.fake.pauses(), rig.fake.resumes()), (1, 0), "the backend was told once to hold, and never to go on");
    assert_eq!(count(&rig, |event| matches!(event, Event::Approved { .. })), 1, "the only yes is the person's own, from before the hand");
    assert!(held(&rig, &grant) && is_the_one_lease(&rig, &grant));
    assert_eq!(rig.fake.clicks(), ["Save"]);

    // The hand changed the screen meanwhile: the Save button is gone. The person says go on, in a talk that began after the hold, and only that gives the lease back.
    rig.fake.change();
    rig.fake.without("Save");
    rig.wait(500);
    ears.opened("c2", Duration::ZERO);
    rig.wait(300);
    let went_on = ears.said("c2", "continue");
    assert!(done(&went_on), "{went_on:?}");
    assert_eq!((held_by(&rig), rig.fake.resumes()), (None, 1));
    assert_eq!(count(&rig, |event| matches!(event, Event::Resumed { .. })), 1);
    // The window was asked, by the lease's own window and generation, whether it is still the one that was lent.
    let asked_of_the_window = rig.fake.seen().into_iter().rev().find(|request| request["op"] == "resume").expect("the window was looked at again");
    assert_eq!(asked_of_the_window["window"], json!(grant.window));
    assert_eq!(asked_of_the_window["generation"], json!(grant.generation));

    // What the agent saw before the hand is not what is there: it is refused, and the window is not so much as asked.
    let reached = rig.fake.seen().len();
    let stale = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(code(&stale), "stale", "{stale}");
    assert_eq!(rig.fake.seen().len(), reached);
    // It looks again and finds its target afresh: the button that is gone is not clicked, and the one that is there is asked about again, as a new question.
    let fresh = rig.look(THREAD, &grant);
    assert_eq!(fresh["ok"], true, "{fresh}");
    assert_ne!(fresh["frame"], frame);
    let gone = rig.click(THREAD, &grant, &fresh["frame"], "Save");
    assert_eq!(code(&gone), "not_found", "{gone}");
    assert_eq!(code(&rig.click(THREAD, &grant, &fresh["frame"], "Delete")), "needs_approval", "the yes that the hand cut off does not come back");
    let second = rig.question().expect("the person is asked again");
    assert_ne!(second, first);
    assert_eq!(rig.fake.clicks(), ["Save"]);

    // A word is not the yes to it either: it says what is waited for, and the question stays where it is.
    let heard = ears.said("c2", "do it");
    let Hearing::Taken(told) = &heard else { panic!("{heard:?}") };
    let needs = told.needs().expect("what is waited for");
    assert_eq!(needs["approval"]["given"], "on_screen");
    assert_eq!(code(&rig.click(THREAD, &grant, &fresh["frame"], "Delete")), "needs_approval");
    assert_eq!((rig.question(), count(&rig, |event| matches!(event, Event::Approved { .. }))), (Some(second.clone()), 1));
    assert_eq!(rig.fake.clicks(), ["Save"]);
    assert!(is_the_one_lease(&rig, &grant));

    // A new clarification over the agent at work, with the question open: the lease is held back again, and the question is taken back, so that no yes can be given to it.
    rig.wait(500);
    ears.opened("c3", Duration::ZERO);
    rig.wait(300);
    ears.partial("c3", "wait why would you delete that");
    assert_eq!(held_for(&rig), [Pause::Manual, Pause::Question]);
    assert_eq!((held_by(&rig), rig.fake.pauses()), (Some(Pause::Question), 2));
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id, .. } if *id == second)), "the question is not asked any more");
    assert_eq!(rig.controller.approve(THREAD, &second).unwrap_err().code, Code::NotFound);
    // The last words of that talk began before the hold, and no other word gives the lease back: only the person's own go on does.
    for words in ["continue", "yes", "go ahead", "do it"] {
        assert_eq!(ears.said("c3", words), Hearing::Go, "{words}");
    }
    assert_eq!((held_by(&rig), rig.fake.resumes()), (Some(Pause::Question), 1));
    assert!(held(&rig, &grant) && is_the_one_lease(&rig, &grant));
    rig.wait(500);
    rig.controller.resume(THREAD).expect("the person's go on is taken");
    assert_eq!((held_by(&rig), rig.fake.resumes()), (None, 2));
    assert_eq!(code(&rig.click(THREAD, &grant, &fresh["frame"], "Delete")), "stale", "a go on by hand looks at the window again as well");

    // The agent looks again and is asked about two steps. The person says yes to the first, and the second is a question of its own that the yes does not reach.
    let looked = rig.look(THREAD, &grant);
    assert_eq!(code(&rig.click(THREAD, &grant, &looked["frame"], "Delete")), "needs_approval");
    let third = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &third).expect("the person's yes is taken");
    assert_eq!(code(&rig.click(THREAD, &grant, &looked["frame"], "Remove")), "needs_approval", "a yes is for one step");
    let fourth = rig.question().expect("the person is asked about the second");
    assert_ne!(third, fourth);

    // One Escape is the app's own: nothing is changed, and the question is still open. A second, soon after, takes the lease away.
    assert!(!rig.controller.signal(Signal::Escape));
    assert!(is_the_one_lease(&rig, &grant));
    assert_eq!(rig.controller.state(THREAD).asking.map(|asking| asking.id), Some(fourth.clone()));
    rig.wait(DOUBLE_ESC_MS / 2);
    assert!(rig.controller.signal(Signal::Escape), "the second soon after the first");
    assert_eq!(rig.controller.lease_of(THREAD), None);
    assert_eq!(rig.controller.state(THREAD).ended, Some(Ended::Escape));
    assert_eq!(rig.fake.stops(), 1, "the window's backend dropped what it had queued");
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id, .. } if *id == fourth)), "the question that was open is not asked any more");

    // Nothing that was asked or said yes to can be answered or spent: the lease that it was for is over, and what the agent holds of it is nothing.
    for id in [&third, &fourth] {
        assert_eq!(rig.controller.approve(THREAD, id).unwrap_err().code, Code::NoLease, "{id}");
    }
    let late = rig.click(THREAD, &grant, &looked["frame"], "Delete");
    assert_eq!(code(&late), "revoked", "{late}");
    assert!(!rig.fake.clicks().iter().any(|name| name == "Delete" || name == "Remove"), "{:?}", rig.fake.clicks());
    // No word that comes after lends, goes on or works anything.
    for words in ["continue", "go ahead", "do it", "yes"] {
        assert_eq!(ears.said("c4", words), Hearing::Go, "{words}");
    }
    assert_eq!((rig.controller.lease_of(THREAD), rig.fake.resumes(), rig.fake.pauses()), (None, 2, 2));

    // The person lends the window again. It is another lease, and the yes of the one before is in none of it.
    let again = rig.grant_for(THREAD, Authority::Do, 600_000);
    assert_ne!(again.lease, grant.lease);
    assert_eq!(code(&rig.look(THREAD, &grant)), "wrong_lease", "the lease that two Escapes ended is nothing to anyone");
    let seen = rig.look(THREAD, &again);
    assert_eq!(seen["ok"], true, "{seen}");
    for name in ["Delete", "Remove"] {
        assert_eq!(code(&rig.click(THREAD, &again, &seen["frame"], name)), "needs_approval", "{name}: the person is asked again");
    }
    // They say yes to the last, and press Escape once. The second Escape lands as the step with the yes is being made: nothing is done, and the lease is gone before the window is asked.
    let last = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &last).expect("the person's yes is taken");
    assert!(!rig.controller.signal(Signal::Escape));
    rig.wait(DOUBLE_ESC_MS / 2);
    person_acts_on_the_step_with_the_yes(&rig, vec![Signal::Escape]);
    let cut_short = rig.click(THREAD, &again, &seen["frame"], "Remove");
    *rig.during.locked() = None;
    assert_eq!(code(&cut_short), "revoked", "{cut_short}");
    assert_eq!((rig.controller.lease_of(THREAD), rig.fake.stops()), (None, 2));
    assert_eq!(rig.controller.state(THREAD).ended, Some(Ended::Escape));
    assert!(!rig.fake.clicks().iter().any(|name| name == "Delete" || name == "Remove"), "{:?}", rig.fake.clicks());

    // Through every hold, go on and end, the strip is what the events said.
    let events = rig.told();
    let mut from_the_start = State::new(THREAD);
    for event in &events {
        from_the_start.apply(event);
    }
    from_the_start.last = None;
    assert_eq!(rig.controller.state(THREAD), from_the_start);
}

#[test]
fn a_spoken_wait_holds_the_screen_but_keeps_the_call_and_rejects_stale_clicks() {
    for words in ["Подожди", "Hold on"] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        let mut ears = ears_of(&rig);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        ears.agent_works(true);
        ears.opened("c1", Duration::ZERO);
        ears.spoke("c1");
        assert!(done(&ears.said("c1", words)));
        assert!(held(&rig, &grant));
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "paused");
        rig.wait(500);
        ears.opened("c2", Duration::ZERO);
        assert!(done(&ears.said("c2", "Продолжай")));
        assert_ne!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
        assert!(rig.fake.clicks().is_empty());
    }
}

#[test]
fn a_new_interruption_beats_the_pending_window_check_and_requires_a_fresh_approval() {
    for signal in [Signal::FocusLost, Signal::ManualInput, Signal::Question { thread: THREAD.into() }] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        rig.needs_approval_for(&["Delete"]);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval");
        let old = rig.question().unwrap();
        rig.controller.approve(THREAD, &old).unwrap();
        assert!(rig.controller.signal(Signal::ManualInput));

        let controller = Arc::downgrade(&rig.controller);
        let once = std::sync::Once::new();
        rig.fake.after("resume", move || {
            once.call_once(|| {
                let controller = controller.upgrade().unwrap();
                controller.signal(signal.clone());
            });
        });
        assert!(!rig.controller.signal(Signal::Resume));
        assert!(held(&rig, &grant));
        assert_eq!(rig.fake.pauses(), 2);
        assert!(rig.controller.signal(Signal::Resume));
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "stale");
        let fresh = rig.look(THREAD, &grant);
        assert_eq!(code(&rig.click(THREAD, &grant, &fresh["frame"], "Delete")), "needs_approval");
        let current = rig.question().unwrap();
        assert_ne!(old, current);
        assert!(rig.controller.approve(THREAD, &old).is_err());
        rig.controller.approve(THREAD, &current).unwrap();
        assert_eq!(rig.click(THREAD, &grant, &fresh["frame"], "Delete")["ok"], true);
        assert_eq!(rig.fake.clicks(), ["Delete"]);
    }
}

#[test]
fn microphone_onset_during_resume_cancels_only_the_owners_check() {
    for capture in ["previous", "current"] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        rig.controller.signal(Signal::FocusLost);
        rig.wait(200);
        let mut ears = ears_of(&rig);
        ears.agent_works(false);
        ears.opened("previous", Duration::ZERO);
        ears.opened("current", Duration::ZERO);
        let controller = Arc::downgrade(&rig.controller);
        let once = std::sync::Once::new();
        rig.fake.after("resume", move || {
            once.call_once(|| controller.upgrade().unwrap().talk_spoke(THREAD, capture));
        });
        let interrupted = capture == "current";
        assert_eq!(rig.controller.resume(THREAD).is_err(), interrupted);
        if interrupted {
            assert!(held(&rig, &grant));
            rig.wait(200);
            ears.said(capture, "continue");
            assert!(held(&rig, &grant));
            rig.controller.resume(THREAD).unwrap();
        }
        let fresh = rig.look(THREAD, &grant);
        assert_eq!(rig.click(THREAD, &grant, &fresh["frame"], "Save")["ok"], true);
    }
}

#[test]
fn a_late_resume_after_close_or_stop_cannot_release_another_thread() {
    for close in [false, true] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        rig.controller.signal(Signal::FocusLost);
        let controller = Arc::downgrade(&rig.controller);
        let once = std::sync::Once::new();
        rig.fake.after("resume", move || {
            once.call_once(|| {
                let controller = controller.upgrade().unwrap();
                if close {
                    controller.thread_ended(THREAD);
                } else {
                    assert!(controller.signal(Signal::Stop));
                }
            });
        });
        assert!(!rig.controller.signal(Signal::Resume));
        assert_eq!(rig.fake.stops(), 1);
        assert_eq!(rig.controller.lease_of(THREAD), None);
        let other = "a separate thread";
        let next = rig.grant(other, Authority::Do);
        assert_ne!(next.lease, grant.lease);
        assert!(rig.controller.signal(Signal::ManualInput));
        assert!(rig.controller.resume(THREAD).is_err());
        assert_eq!(code(&rig.look(other, &next)), "paused");
        rig.controller.resume(other).unwrap();
        assert_eq!(rig.look(other, &next)["ok"], true);
    }
}

#[test]
fn closing_the_owner_or_revoking_during_policy_discards_the_approved_press() {
    for close in [true, false] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        rig.needs_approval_for(&["Save"]);
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "needs_approval");
        let question = rig.question().unwrap();
        rig.controller.approve(THREAD, &question).unwrap();
        let controller = rig.controller.clone();
        let asked = rig.asked.clone();
        *rig.during.locked() = Some(Arc::new(move || {
            if asked.locked().last().is_some_and(|request| request["host"]["approval"].is_string()) {
                if close {
                    controller.thread_ended(THREAD);
                } else {
                    controller.signal(Signal::Stop);
                }
            }
        }));
        let late = rig.click(THREAD, &grant, &frame, "Save");
        *rig.during.locked() = None;
        assert_eq!(late["ok"], false);
        assert!(rig.fake.clicks().is_empty());
        assert_eq!(rig.fake.stops(), 1);
        assert!(!rig.controller.signal(Signal::Resume));
        let next = rig.grant(THREAD, Authority::Do);
        assert!(rig.controller.approve(THREAD, &question).is_err());
        let fresh = rig.look(THREAD, &next);
        assert_eq!(code(&rig.click(THREAD, &next, &fresh["frame"], "Save")), "needs_approval");
    }
}
