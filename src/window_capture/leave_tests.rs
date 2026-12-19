//! What the capture does with each standing of the leave to record (`screen::Leave`): the windows are offered and a picture is made where the system says yes to this program or to the one
//! that makes the pictures (or is not asked at all), and nothing is asked of the system for the rest; a refusal says which of two things it is, a leave that is not given or a capture that cannot be
//! made. The leave is said by `WithLeave`, and the Mac's own eyes are given their answers by `pretend_access`: nothing here asks macOS.

use super::*;
use crate::screen::leave::{Build, Signature};
use crate::testkit::scratch::Scratch;

const NO_LIST: &str = "the system does not give the list of windows";

/// Every standing of the leave, and whether it lets.
fn standings() -> [(&'static str, Leave, bool); 6] {
    let other = Build { trial: true, bundled: true, signature: Signature::Identified };
    [
        ("given", Leave::Given, true),
        ("restart", Leave::Restart, true),
        ("no list", Leave::NoList(NO_LIST.to_string()), false),
        ("another copy", Leave::OtherCopy(other), false),
        ("refused", Leave::Refused, false),
        ("not asked", Leave::Unasked, true),
    ]
}

/// The window of Notes that `StandIn::sample` has, which a person could pick.
fn notes() -> Window {
    StandIn::sample().windows.into_iter().find(|window| window.app == "Notes").expect("the sample has a window of Notes")
}

#[test]
fn eyes_that_know_a_yes_and_a_no_say_given_and_refused() {
    let mut eyes = StandIn::sample();
    assert_eq!(eyes.leave(), Leave::Given);
    assert!(eyes.may_record());
    eyes.recording = false;
    assert_eq!(eyes.leave(), Leave::Refused);
    assert!(!eyes.may_record());
}

#[test]
fn the_leave_that_is_said_is_what_the_eyes_let_and_the_rest_is_the_eyes_own() {
    for (name, leave, lets) in standings() {
        let eyes = WithLeave(StandIn::sample(), leave.clone());
        assert_eq!((eyes.leave(), eyes.may_record()), (leave, lets), "{name}");
        assert_eq!(eyes.windows(), StandIn::sample().windows(), "{name}: the windows are those of the eyes inside");
        assert_eq!(eyes.front(), StandIn::sample().front(), "{name}");
        assert!(eyes.may_read(), "{name}: the other leave is not touched by this one");
    }
}

#[test]
fn a_picture_is_made_where_the_leave_lets_and_nothing_is_asked_of_the_system_where_it_does_not() {
    for (name, leave, lets) in standings() {
        let eyes = WithLeave(StandIn::sample(), leave.clone());
        let scratch = Scratch::new("window-capture-leave");
        let into = scratch.join("captures").join(picture_name(1_795_000_000, 1));
        let picked = capture_one(&eyes, &notes(), &into, false);
        let in_front = capture_front(&eyes, &scratch.join("captures").join(picture_name(1_795_000_000, 2)), false);
        if lets {
            assert!(picked.is_ok() && in_front.is_ok(), "{name}: {picked:?} {in_front:?}");
            assert_eq!(eyes.0.taken.load(Ordering::SeqCst), 2, "{name}: a picture was asked for each time");
        } else {
            // Mended to the new fact: a list that the system does not give is a capture that cannot be made, in the system's words (it said the step of the setup before). The rest is that step.
            let refusal = match &leave {
                Leave::NoList(why) => Refusal::Failed(why.clone()),
                _ => Refusal::NeedsRecording,
            };
            assert_eq!((picked, in_front), (Err(refusal.clone()), Err(refusal)), "{name}");
            assert_eq!(eyes.0.taken.load(Ordering::SeqCst), 0, "{name}: no picture was asked for");
            assert!(!into.exists(), "{name}: and nothing was kept");
        }
    }
}

#[test]
fn the_macs_eyes_ask_the_system_afresh_at_every_call_and_let_what_the_leave_lets() {
    use crate::screen::Access;
    use crate::testkit::screen::{pretend_access, pretend_build, pretend_no_list, pretend_second};
    pretend_no_list(None);
    pretend_access(Some(Access { recording: false, accessibility: false }));
    assert!(!Mac.may_record());
    assert_eq!(Mac.leave(), Leave::Refused);
    // The leave is given in Settings and the same request is made again: it is answered from the system, not from what was said before.
    pretend_access(Some(Access::ALL));
    assert!(Mac.may_record());
    assert_eq!(Mac.leave(), Leave::Given);
    // A leave that was given after this program began is not told to it, and a new program is let: the windows are offered, and the leave says why.
    pretend_access(Some(Access::default()));
    pretend_second(Some(true));
    assert_eq!((Mac.may_record(), Mac.leave()), (true, Leave::Restart));
    // The new program is not let either and the copy is a trial: the list stays shut, and the leave says it may be another copy.
    let trial = Build { trial: true, bundled: true, signature: Signature::Identified };
    pretend_second(Some(false));
    pretend_build(Some(trial));
    assert_eq!((Mac.may_record(), Mac.leave()), (false, Leave::OtherCopy(trial)));
    // The list that the system does not give shuts the list of windows, and says why.
    pretend_no_list(Some(NO_LIST));
    assert_eq!((Mac.may_record(), Mac.leave()), (false, Leave::NoList(NO_LIST.to_string())));
    pretend_no_list(None);
    pretend_second(None);
    pretend_build(None);
    pretend_access(None);
}

/// Eyes that say how often a picture was refused to them, for what the capture tells the eyes.
struct Refusing {
    inside: StandIn,
    told: AtomicUsize,
}

impl Eyes for Refusing {
    fn may_record(&self) -> bool {
        self.inside.may_record()
    }

    fn front(&self) -> Option<Front> {
        self.inside.front()
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        self.inside.windows()
    }

    fn picture(&self, window: &Window, out: &Path) -> Result<(), String> {
        self.inside.picture(window, out)
    }

    fn refused_a_picture(&self) {
        self.told.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_picture_that_the_system_refuses_is_a_capture_that_cannot_be_made_and_the_eyes_are_told_of_it() {
    let scratch = Scratch::new("window-capture-refused");
    let mut inside = StandIn::sample();
    inside.broken = Some("the system made no picture".to_string());
    let mut eyes = Refusing { inside, told: AtomicUsize::new(0) };
    let into = scratch.join("captures").join(picture_name(1_795_000_000, 1));
    // The leave said yes, and the picture is the proof: it is not made, and that is no leave and no grant, it is a capture that cannot be made.
    assert_eq!(capture_one(&eyes, &notes(), &into, false), Err(Refusal::Failed("the system made no picture".to_string())));
    assert_eq!(eyes.told.load(Ordering::SeqCst), 1, "the eyes were told once");
    assert!(!into.exists(), "and nothing was kept");
    // A picture that is made tells the eyes nothing.
    eyes.inside.broken = None;
    assert!(capture_one(&eyes, &notes(), &into, false).is_ok());
    assert_eq!(eyes.told.load(Ordering::SeqCst), 1);
    // A refusal before any picture is asked for (the leave) tells them nothing either: nothing was refused by the system.
    eyes.inside.recording = false;
    assert_eq!(capture_one(&eyes, &notes(), &into, false), Err(Refusal::NeedsRecording));
    assert_eq!(eyes.told.load(Ordering::SeqCst), 1);
}
