//! The yes that takes the place of a lease, on the real path of the assembly (`Live::share`: the lease that stands is let go of, the window is picked, the lease for the yes is made and the Mac's
//! adapter is armed for it) over the adapter on a made-up window, with what the person does at the two moments in between that no lease covers: just after the window was picked, and just before
//! the adapter is armed. A hand on the mouse or the keyboard, a question, the Pause of the strip, Esc twice, the Stop of the strip and the stop word come at each. What holds the lease back is kept
//! for the lease that the yes makes, which begins held back and is let go only by the person's go on; what takes the control back ends the yes, and a new yes lends the window again; a stop word
//! ends it too, so that nothing is armed. What came before the yes began is the lease before's: a new yes is a lease that works. A yes whose window cannot be picked leaves nothing to the one that
//! follows. What the agent held of the lease before is no good for the one that takes its place.
//!
//! The person's words reach the controller by their own door, which is not the adapter's: typed in the Thread's field or said into the microphone, they go through the Thread's ears and the spoken front
//! of the app (`Ears::shared`), and the Pause and the Stop of the strip go through the host. After a take-back no lease stands when the window is picked to hear them, so the controller keeps what
//! the person said for the yes that is being made (`Controller::yes_begins`) and meets it when it makes the lease: a question or the Pause begins the lease held back, and a stop is no lease at all.
//!
//! No window, key, screen, microphone or permission of this Mac is touched: the tap that hears the keys and the real Esc are not tried here (the made-up hands reach the adapter's takeover as the
//! tap's callback does), and the recognizer's partial words, which the spoken front only acts on for a lease that works, are not either.

use super::*;
use crate::screen::Program;
use crate::screen::attended::{Ears, Hearing, Picked, Platform, Standing};

/// What the person does at a moment of the yes, once, as the platform goes by it.
type Then = Mutex<Option<Box<dyn FnOnce() + Send>>>;

/// The Mac's adapter over the made-up window as the platform of the assembly, with room for what the person does at the two moments of a yes that no lease covers.
struct Interrupted {
    inner: Staged,
    after_the_pick: Then,
    before_the_arm: Then,
}

impl Interrupted {
    fn go_by(&self, moment: &Then) {
        let then = moment.locked().take();
        if let Some(then) = then {
            then();
        }
    }
}

impl Platform for Interrupted {
    fn call(&self, request: &Value) -> Value {
        self.inner.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let picked = self.inner.pick(window);
        self.go_by(&self.after_the_pick);
        picked
    }

    fn window_chosen(&self, window: u32, listed: Option<Program>) {
        self.inner.window_chosen(window, listed);
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.go_by(&self.before_the_arm);
        self.inner.arm(thread, lease, picked, acts, seconds)
    }

    fn disarm(&self) {
        self.inner.disarm();
    }

    fn disarm_to_replace(&self) {
        self.inner.disarm_to_replace();
    }

    fn revoke(&self) {
        self.inner.revoke();
    }

    fn allow_resume(&self) {
        self.inner.allow_resume();
    }

    fn standing(&self) -> Standing {
        self.inner.standing()
    }

    fn access_lost(&self) -> Option<String> {
        self.inner.access_lost()
    }

    fn window_lost(&self) -> Option<String> {
        self.inner.window_lost()
    }

    fn withdraw_screen(&self) {
        self.inner.withdraw_screen();
    }
}

/// The two moments of a yes at which no lease is there to hold back or to end.
#[derive(Clone, Copy, Debug)]
enum Moment {
    /// The window was picked and the lease of the yes is not made.
    AfterThePick,
    /// The lease of the yes is made and the adapter is not armed for it.
    BeforeTheArm,
}

use Moment::{AfterThePick, BeforeTheArm};

const MOMENTS: [Moment; 2] = [AfterThePick, BeforeTheArm];

impl Moment {
    /// What the person does comes at this moment of the next yes.
    fn then(self, platform: &Interrupted, what: impl FnOnce() + Send + 'static) {
        let at = match self {
            AfterThePick => &platform.after_the_pick,
            BeforeTheArm => &platform.before_the_arm,
        };
        *at.locked() = Some(Box::new(what));
    }
}

/// The person talks to the Thread while it works, which holds the lease back.
fn talks(live: &Live) {
    let front = |_: &Value| json!({ "ok": true, "route": "pass", "why": "talk" });
    let heard = live.controller().hear(&front, THREAD, &json!({ "source": "typed", "text": "wait, what is that for?" }), None);
    assert!(matches!(heard, Heard::Pass), "{heard:?}");
}

/// The person says the stop word.
fn says_stop(live: &Live) {
    let front = |_: &Value| json!({ "ok": true, "route": "ask", "request": { "v": 1, "op": "stop" }, "consume": true });
    let heard = live.controller().hear(&front, THREAD, &json!({ "source": "typed", "text": "stop" }), None);
    assert!(matches!(&heard, Heard::Asked { reply, .. } if reply["ok"] == true), "{heard:?}");
}

/// What the person does, as the trigger says. The tick of the host (`poll`) is not asked here: a yes that is being made holds it off, and the tests ask it when they want it.
fn person_does(trigger: Trigger, live: &Live, stage: &Stage) {
    match trigger {
        Click => stage.the_person(Hands::Click),
        EscapeTwice => stage.the_person(Hands::EscapeTwice),
        Question => talks(live),
        PauseButton => live.hold(THREAD),
        StopWord => says_stop(live),
        StopButton => live.take_back(),
        NewYes => {}
    }
}

/// A made-up window in which the button `Save` is called `named`, under the controller and the guard, over a platform that lets the person do something at the moments of a yes.
fn interrupted(named: &str) -> (Wired, Arc<Interrupted>) {
    let stage = Arc::new(Stage::new());
    stage.rename("Save", named);
    let platform = Arc::new(Interrupted { inner: Staged(stage.clone()), after_the_pick: Mutex::new(None), before_the_arm: Mutex::new(None) });
    let policy = GuardPolicy::new(Arc::new(Eyes));
    let (live, alone) = opened_over(platform.clone(), policy.clone());
    policy.attach(live.controller());
    let events = Arc::new(Mutex::new(Vec::new()));
    live.controller().subscribe({
        let events = events.clone();
        move |event| events.locked().push(event.clone())
    });
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    (Wired { live, stage, events, _alone: alone }, platform)
}

/// The person's yes again, at a moment of which `trigger` happens: the platform is armed, or the yes comes to nothing.
fn yes_with(day: &Wired, platform: &Arc<Interrupted>, moment: Moment, trigger: Trigger) -> Result<(), String> {
    let (live, stage) = (day.live.clone(), day.stage.clone());
    moment.then(platform, move || person_does(trigger, &live, &stage));
    day.live.share(THREAD, STAGE_WINDOW, Authority::Do, 600_000).map(|_| ()).map_err(|refusal| refusal.reason)
}

/// How the person's words come to the Thread: typed in its field, or said into the microphone and dictated.
#[derive(Clone, Copy, Debug)]
enum How {
    Typed,
    Dictated,
}

use How::{Dictated, Typed};

/// The person says `words` to the Thread as its field and its microphone carry them: to the ears that the host gives the Thread (`Ears::shared`) and the spoken front of the app, which decide what the
/// words are, and not to a front made up for the test.
fn says(words: &str, how: How) -> Hearing {
    let mut ears = Ears::shared(THREAD).expect("the host has installed the screen control");
    match how {
        Typed => ears.typed(words),
        Dictated => ears.said("dictation-1", words),
    }
}

/// The person's yes again, at a moment of which they say `words` to the Thread: the platform is armed, or the yes comes to nothing.
fn yes_while_saying(day: &Wired, platform: &Arc<Interrupted>, moment: Moment, words: &'static str, how: How) -> Result<(), String> {
    moment.then(platform, move || {
        let _ = says(words, how);
    });
    day.live.share(THREAD, STAGE_WINDOW, Authority::Do, 600_000).map(|_| ()).map_err(|refusal| refusal.reason)
}

#[test]
fn a_hand_a_question_or_a_pause_that_comes_while_a_yes_is_made_begins_the_lease_held_back_until_the_person_goes_on() {
    for after_a_take_back in [false, true] {
        for moment in MOMENTS {
            for trigger in [Click, Question, PauseButton] {
                let which = format!("{moment:?} {trigger:?} after a take-back {after_a_take_back}");
                let (day, platform) = interrupted("Save");
                day.share();
                let first = day.lease().expect("a lease");
                let (old_frame, old_save) = day.look("Save");
                if after_a_take_back {
                    // The lease was taken back and the tick ended it: no lease stands for the yes to take the place of, and the adapter has nothing armed.
                    day.stage.the_person(Hands::EscapeTwice);
                    day.live.poll();
                    assert_eq!(day.lease(), None, "{which}");
                    assert_eq!(day.stage.state_and_cause().0, State::Idle, "{which}");
                }

                yes_with(&day, &platform, moment, trigger).unwrap_or_else(|why| panic!("{which}: the yes was refused: {why}"));
                assert!(day.lease().is_some_and(|lease| lease != first), "{which}: the lease is a new one");

                // The adapter holds the lease back from the start, so that nothing is made before the controller has heard of it, and it listens to the person's hands for it.
                assert!(matches!(day.stage.state_and_cause().0, State::Paused(_)), "{which}: the adapter armed the lease held back");
                assert!(day.stage.listening().0, "{which}");
                assert_eq!(day.press(&old_frame, &old_save)["ok"], false, "{which}");
                assert!(day.pressed().is_empty(), "{which}: a press was made for a lease that began held back");

                // The next tick tells the controller, which holds the lease for the person, and only the person's go on lets it work.
                day.live.poll();
                assert!(day.held().is_some(), "{which}: the controller holds the new lease back");
                day.live.go_on(THREAD).expect("the person goes on");
                assert_eq!(code(&day.press(&old_frame, &old_save)), "stale", "{which}: what was held of the lease before is old");
                assert!(day.pressed().is_empty(), "{which}");
                let (frame, save) = day.look("Save");
                assert_eq!(day.press(&frame, &save)["ok"], true, "{which}");
                assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{which}: one press, after the go on and a new look");
            }
        }
    }
}

/// A window that was lent and looked at, and, when `after_a_take_back`, taken back by Esc twice and the tick that ended the lease: the yes that follows has no lease to take the place of, and
/// none to hear what the person says while the window is picked. What the agent was given of the lease before comes with it.
fn lent_and_looked_at(after_a_take_back: bool, which: &str) -> (Wired, Arc<Interrupted>, Option<String>, (Value, Value)) {
    let (day, platform) = interrupted("Save");
    day.share();
    let first = day.lease();
    let seen = day.look("Save");
    if after_a_take_back {
        day.stage.the_person(Hands::EscapeTwice);
        day.live.poll();
        assert_eq!(day.lease(), None, "{which}");
    }
    (day, platform, first, seen)
}

/// The person asks the Thread something while the yes is made: the lease that the yes makes begins held back, in the controller and in the adapter alike, and nothing is pressed until the person
/// goes on.
fn a_question_while_a_yes_is_made(after_a_take_back: bool, moment: Moment, how: How) {
    let which = format!("{moment:?} {how:?} after a take-back {after_a_take_back}: a question");
    let (day, platform, first, (old_frame, old_save)) = lent_and_looked_at(after_a_take_back, &which);

    yes_while_saying(&day, &platform, moment, "wait, what is that for?", how).unwrap_or_else(|why| panic!("{which}: the yes was refused: {why}"));
    assert!(day.lease().is_some_and(|lease| Some(lease) != first), "{which}: the lease is a new one");
    assert!(day.held().is_some(), "{which}: the controller holds the lease from the start, and does not wait for a tick to hear of it");
    assert!(matches!(day.stage.state_and_cause().0, State::Paused(_)), "{which}: the adapter was armed held back");
    assert_eq!(day.press(&old_frame, &old_save)["ok"], false, "{which}");
    assert!(day.pressed().is_empty(), "{which}: a press was made for a lease that began held back");

    day.live.go_on(THREAD).expect("the person goes on");
    assert_eq!(code(&day.press(&old_frame, &old_save)), "stale", "{which}: what was held of the lease before is old");
    assert!(day.pressed().is_empty(), "{which}");
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true, "{which}");
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{which}: one press, after the go on and a new look");
}

/// The person says the stop word while the yes is made: the yes comes to nothing, so that no lease is made and nothing is armed, and a new yes, said on purpose, lends the window again.
fn the_stop_word_while_a_yes_is_made(after_a_take_back: bool, moment: Moment, how: How) {
    let which = format!("{moment:?} {how:?} after a take-back {after_a_take_back}: the stop word");
    let (day, platform, _first, (old_frame, old_save)) = lent_and_looked_at(after_a_take_back, &which);

    let refused = yes_while_saying(&day, &platform, moment, "stop", how);
    assert!(refused.is_err(), "{which}: the person said stop while the yes was made, and no lease is made");
    day.live.poll();
    assert_eq!(day.lease(), None, "{which}");
    assert_eq!(day.stage.state_and_cause().0, State::Idle, "{which}: nothing is armed");
    assert!(!day.stage.listening().0, "{which}: and nothing is listened for");
    assert_eq!(day.press(&old_frame, &old_save)["ok"], false, "{which}");
    assert!(day.pressed().is_empty(), "{which}: nothing is lent");

    day.share();
    assert_eq!(day.held(), None, "{which}: the stop is not in the new yes");
    assert_eq!(code(&day.press(&old_frame, &old_save)), "stale", "{which}");
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true, "{which}");
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{which}");
}

#[test]
fn words_to_the_thread_that_come_while_a_yes_is_made_hold_its_lease_back_or_end_the_yes_after_a_take_back_too() {
    for after_a_take_back in [false, true] {
        for moment in MOMENTS {
            for how in [Typed, Dictated] {
                a_question_while_a_yes_is_made(after_a_take_back, moment, how);
                the_stop_word_while_a_yes_is_made(after_a_take_back, moment, how);
            }
        }
    }
}

#[test]
fn a_take_back_that_comes_while_a_yes_is_made_ends_that_yes_and_only_a_new_yes_lends_the_window_again() {
    for moment in MOMENTS {
        for trigger in [EscapeTwice, StopButton] {
            let which = format!("{moment:?} {trigger:?}");
            let (day, platform) = interrupted("Save");
            day.share();
            let (old_frame, old_save) = day.look("Save");

            let refused = yes_with(&day, &platform, moment, trigger);
            assert!(refused.is_err(), "{which}: the yes was taken back before the adapter was armed, and no lease is made");
            day.live.poll();
            assert_eq!(day.lease(), None, "{which}");
            assert_eq!(day.stage.state_and_cause().0, State::Idle, "{which}: nothing is armed");
            assert!(!day.stage.listening().0, "{which}: no lease, and the person's hands are listened to for none");
            assert_eq!(day.press(&old_frame, &old_save)["ok"], false, "{which}");
            assert!(day.pressed().is_empty(), "{which}: nothing is lent");

            // A new yes, said on purpose, lends the window again: nothing of what came before is in it, and what the agent held is old.
            day.share();
            assert_eq!(day.held(), None, "{which}");
            assert_eq!(code(&day.press(&old_frame, &old_save)), "stale", "{which}");
            let (frame, save) = day.look("Save");
            assert_eq!(day.press(&frame, &save)["ok"], true, "{which}");
            assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{which}");
        }
    }
}

#[test]
fn a_stop_word_that_comes_just_before_the_adapter_is_armed_leaves_nothing_armed_and_the_next_yes_is_not_found_busy() {
    let (day, platform) = interrupted("Save");
    day.share();
    let (old_frame, old_save) = day.look("Save");

    let ended = yes_with(&day, &platform, BeforeTheArm, StopWord);
    assert!(ended.is_err(), "the lease that the yes made was over before the adapter was armed for it");
    day.live.poll();
    assert_eq!(day.lease(), None);
    assert_eq!(day.stage.state_and_cause().0, State::Idle, "nothing is left armed that the controller does not hold");
    assert!(!day.stage.listening().0, "and nothing is listened for");
    assert_eq!(day.press(&old_frame, &old_save)["ok"], false);
    assert!(day.pressed().is_empty());

    // The person says yes again, on purpose: the adapter is not found busy, and a look and a press are made.
    day.share();
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true);
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())]);
}

#[test]
fn what_was_done_to_the_lease_before_the_yes_began_is_not_carried_and_a_new_yes_is_a_lease_that_works() {
    for trigger in [Click, Question, PauseButton] {
        let (day, _platform) = interrupted("Save");
        day.share();
        let (old_frame, old_save) = day.look("Save");
        person_does(trigger, &day.live, &day.stage);
        day.live.poll();
        assert!(day.held().is_some(), "{trigger:?}: the lease that stood is held back");

        // The person says yes to the window again, on purpose: it is no go on for the lease before and no pause for the one that takes its place.
        day.share();
        assert_eq!(day.stage.state_and_cause().0, State::Running, "{trigger:?}: the adapter armed a lease that works");
        assert_eq!(day.held(), None, "{trigger:?}");
        day.live.poll();
        assert_eq!(day.held(), None, "{trigger:?}");
        assert_eq!(code(&day.press(&old_frame, &old_save)), "stale", "{trigger:?}");
        let (frame, save) = day.look("Save");
        assert_eq!(day.press(&frame, &save)["ok"], true, "{trigger:?}");
        assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())], "{trigger:?}");
    }
}

#[test]
fn a_yes_whose_window_could_not_be_picked_ends_the_lease_that_stood_and_leaves_nothing_to_the_yes_that_follows() {
    let (day, _platform) = interrupted("Save");
    day.share();
    let (old_frame, old_save) = day.look("Save");

    // The window is off the screen when the person says yes again: it cannot be picked, and nothing is lent.
    day.stage.put_the_window_away(true);
    let failed = day.live.share(THREAD, STAGE_WINDOW, Authority::Do, 600_000);
    assert!(failed.is_err(), "the window is not there");
    assert_eq!(day.lease(), None, "the lease that stood went with the yes that was to take its place");
    assert_eq!(day.stage.state_and_cause().0, State::Idle);
    assert!(!day.stage.listening().0, "and the listening that was kept for the yes went with it");

    // The person's hands and Esc meanwhile are of no lease, and none of it is waiting for the yes that comes after.
    day.stage.the_person(Hands::Click);
    day.stage.the_person(Hands::EscapeTwice);
    day.live.poll();
    assert_eq!(day.lease(), None);
    day.stage.put_the_window_away(false);

    // The retry is a yes of its own: a lease that works, and what the agent held is old.
    day.share();
    assert_eq!(day.stage.state_and_cause().0, State::Running);
    day.live.poll();
    assert_eq!(day.held(), None);
    assert_eq!(code(&day.press(&old_frame, &old_save)), "stale");
    let (frame, save) = day.look("Save");
    assert_eq!(day.press(&frame, &save)["ok"], true);
    assert_eq!(day.pressed(), vec![(STAGE_WINDOW, "AXButton".to_string(), "Save".to_string())]);
}