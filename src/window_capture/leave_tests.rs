//! What the capture does with each standing of the leave to record (`screen::Leave`): the windows are offered and a picture is made where the system says yes to this program or to the one
//! that makes the pictures (or is not asked at all), and nothing is asked of the system for the rest; a refusal says which of the things it is, a leave that is not given (and, where it is a copy
//! that macOS may know by another entry, that it is this copy), a capture that cannot be made, or a check that could not be made; and a picture that the system refused is explained by asking afresh, with
//! no yes believed. The leave is said by `WithLeave`, and the Mac's own eyes are given their answers by `pretend_access`: nothing here asks macOS.

use super::*;
use crate::screen::leave::{Build, Signature};
use crate::testkit::scratch::Scratch;

const NO_LIST: &str = "the system does not give the list of windows";

/// A trial window, which macOS may know by another entry than the one that Settings shows as on.
fn trial() -> Build {
    Build { trial: true, bundled: true, signature: Signature::Identified }
}

/// Every standing of the leave, and whether it lets.
fn standings() -> [(&'static str, Leave, bool); 7] {
    [
        ("given", Leave::Given, true),
        ("restart", Leave::Restart, true),
        ("no list", Leave::NoList(NO_LIST.to_string()), false),
        ("another copy", Leave::OtherCopy(trial()), false),
        ("refused", Leave::Refused, false),
        ("not asked", Leave::Unasked, true),
        ("could not be checked", Leave::Unknown, false),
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
            // Mended to the new fact: a list that the system does not give is a capture that cannot be made, in the system's words (it said the step of the setup before); a copy that macOS may know by
            // another entry is told as this copy (it said the same step as a refusal before); and a check that could not be made is said as that, and no refusal.
            let refusal = match &leave {
                Leave::NoList(why) => Refusal::Failed(why.clone()),
                Leave::OtherCopy(build) => Refusal::OtherCopy(*build),
                Leave::Unknown => Refusal::Unchecked,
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
    // Mended to the new fact: a new program that could not be asked is no no (it says `Unknown`), so the refusal that these lines pin is the new program's own no, said by hand.
    pretend_second(Some(false));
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
    pretend_second(Some(false));
    pretend_build(Some(trial()));
    assert_eq!((Mac.may_record(), Mac.leave()), (false, Leave::OtherCopy(trial())));
    // The new program could not be asked: the check is not made, which is neither a yes nor a no, and nothing is let.
    pretend_second(None);
    assert_eq!((Mac.may_record(), Mac.leave()), (false, Leave::Unknown));
    // The list that the system does not give shuts the list of windows, and says why.
    pretend_no_list(Some(NO_LIST));
    assert_eq!((Mac.may_record(), Mac.leave()), (false, Leave::NoList(NO_LIST.to_string())));
    pretend_no_list(None);
    pretend_second(None);
    pretend_build(None);
    pretend_access(None);
}

/// Eyes that say how often a picture was refused to them, for what the capture tells the eyes, and what the leave is when it is asked again after that.
struct Refusing {
    inside: StandIn,
    told: AtomicUsize,
    after: Leave,
}

impl Refusing {
    fn new(inside: StandIn, after: Leave) -> Refusing {
        Refusing { inside, told: AtomicUsize::new(0), after }
    }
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

    fn leave_after_a_refusal(&self) -> Leave {
        self.after.clone()
    }
}

#[test]
fn a_picture_that_the_system_refuses_is_a_capture_that_cannot_be_made_and_the_eyes_are_told_of_it() {
    let scratch = Scratch::new("window-capture-refused");
    let mut inside = StandIn::sample();
    inside.broken = Some("the system made no picture".to_string());
    // The leave stands where it is asked again: the window is what could not be made.
    let mut eyes = Refusing::new(inside, Leave::Given);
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

#[test]
fn a_picture_that_the_system_refuses_is_explained_by_asking_the_leave_afresh_and_a_leave_that_is_gone_is_told_as_that() {
    let scratch = Scratch::new("window-capture-revoked");
    let into = scratch.join("captures").join(picture_name(1_795_000_000, 1));
    let said = "could not create image from window";
    let broken = || StandIn { broken: Some(said.to_string()), ..StandIn::sample() };
    // The leave that said yes is gone when it is asked again, whether it is plainly refused or this is a copy that macOS may know by another entry: the person is sent to the setup and no
    // window is blamed.
    for (name, after, wanted) in [
        ("refused", Leave::Refused, Refusal::NeedsRecording),
        ("another copy", Leave::OtherCopy(trial()), Refusal::OtherCopy(trial())),
    ] {
        let eyes = Refusing::new(broken(), after);
        assert_eq!(capture_one(&eyes, &notes(), &into, false), Err(wanted), "{name}");
        assert_eq!(eyes.told.load(Ordering::SeqCst), 1, "{name}: the eyes were told");
    }
    // The leave that stands, or cannot be told, or a list that is not given, leaves the refusal to the system's words, which are about the window: a window that is gone is no matter for Settings.
    for (name, after) in [
        ("given", Leave::Given),
        ("a new program is let", Leave::Restart),
        ("not asked", Leave::Unasked),
        ("could not be checked", Leave::Unknown),
        ("no list", Leave::NoList(NO_LIST.to_string())),
    ] {
        let eyes = Refusing::new(broken(), after);
        assert_eq!(capture_one(&eyes, &notes(), &into, false), Err(Refusal::Failed(said.to_string())), "{name}");
    }
    assert!(!into.exists(), "and nothing was kept");
}

#[test]
fn the_macs_eyes_do_not_believe_a_yes_of_the_system_after_a_picture_was_refused() {
    use crate::screen::Access;
    use crate::testkit::screen::{pretend_access, pretend_build, pretend_no_list, pretend_second};
    pretend_no_list(None);
    pretend_build(None);
    // macOS says yes to this running program, and the new program is not let: the leave was taken away while Cursio ran. The yes is read as it stands before a picture is made, the picture is the
    // proof, and it is not believed after the system refused one.
    pretend_access(Some(Access::ALL));
    pretend_second(Some(false));
    assert_eq!(Mac.leave(), Leave::Given, "the yes of the system is the question that costs nothing");
    assert_eq!(Mac.leave_after_a_refusal(), Leave::Refused, "and it is not believed afterwards");
    pretend_build(Some(trial()));
    assert_eq!(Mac.leave_after_a_refusal(), Leave::OtherCopy(trial()));
    // Where the new program is let, the leave stands and it is the window that could not be made.
    pretend_second(Some(true));
    assert_eq!(Mac.leave_after_a_refusal(), Leave::Restart);
    // Where it could not be asked nothing is told of the leave.
    pretend_second(None);
    assert_eq!(Mac.leave_after_a_refusal(), Leave::Unknown);
    pretend_no_list(None);
    pretend_second(None);
    pretend_build(None);
    pretend_access(None);
}

#[test]
fn a_copy_that_macos_may_know_by_another_entry_and_a_check_that_could_not_be_made_are_not_told_as_a_plain_refusal() {
    let installed = Build { trial: false, bundled: true, signature: Signature::AdHoc };
    let all = [Refusal::NeedsRecording, Refusal::OtherCopy(installed), Refusal::OtherCopy(trial()), Refusal::Unchecked];
    // Each is said in words of its own, so that what the person reads is the thing that happened (the words themselves are not pinned here).
    for (one, said) in all.iter().enumerate() {
        for (other, also) in all.iter().enumerate() {
            assert_eq!(one == other, said.words() == also.words(), "{said:?} and {also:?}");
        }
    }
}
