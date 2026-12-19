//! What stands behind a no of macOS to recording the screen (`leave.rs`): the reasons told apart, a yes that is nobody's told from the system's, what is asked and when, and the answer of a new
//! program kept for the call after and forgotten when a picture is refused.
//! Nothing here starts a program or asks the system: the facts are given, and the two things that the world gives (the new program, the signature) answer nothing in a test.

use super::leave::{Build, SECOND_LIFE, SECOND_RETRY, Second, Signature, asks_the_system, build_here, bundle_of, judge, recording_word, second_look, unasked};
use super::*;
use std::cell::Cell;
use std::time::{Duration, Instant};

fn app(signature: Signature) -> Build {
    Build { trial: false, bundled: true, signature }
}

const NO_LIST: &str = "the system does not give the list of windows";

#[test]
fn where_the_system_says_yes_to_this_program_nothing_else_is_asked() {
    let asked = Cell::new(0);
    let said = judge(
        true,
        || {
            asked.set(asked.get() + 1);
            Some(NO_LIST.to_string())
        },
        || {
            asked.set(asked.get() + 1);
            Some(false)
        },
        || {
            asked.set(asked.get() + 1);
            app(Signature::AdHoc)
        },
    );
    assert_eq!(said, Leave::Given);
    assert_eq!(asked.get(), 0, "a yes of the system is not looked behind");
}

#[test]
fn a_list_that_the_system_does_not_give_is_the_whole_answer_and_starts_nothing() {
    let said = judge(false, || Some(NO_LIST.to_string()), || panic!("the new program is not asked"), || panic!("the build is not asked"));
    assert_eq!(said, Leave::NoList(NO_LIST.to_string()));
    assert!(!said.lets(), "no list, nothing to offer");
}

#[test]
fn a_new_program_that_is_let_where_this_one_is_not_is_a_restart_whatever_the_copy_is() {
    let builds = [
        app(Signature::Identified),
        app(Signature::AdHoc),
        Build { trial: true, ..app(Signature::Unsigned) },
        Build { bundled: false, ..app(Signature::Unknown) },
    ];
    for build in builds {
        let said = judge(false, || None, || Some(true), || build);
        assert_eq!(said, Leave::Restart, "{build:?}");
        assert!(said.lets(), "the windows are offered: the system says yes to the program that makes the pictures");
    }
    let said = judge(false, || None, || Some(true), || panic!("the build is not asked where the new program decides"));
    assert_eq!(said, Leave::Restart);
}

#[test]
fn where_a_new_program_is_not_let_either_another_copy_is_told_from_a_refusal_by_the_build() {
    let rows = [
        ("an installed app, signed with an identity", app(Signature::Identified), false),
        ("an installed app whose signature is not read", app(Signature::Unknown), false),
        ("a trial window", Build { trial: true, ..app(Signature::Identified) }, true),
        ("a program that runs from no app folder", Build { bundled: false, ..app(Signature::Identified) }, true),
        ("an app signed ad hoc", app(Signature::AdHoc), true),
        ("an app that is not signed", app(Signature::Unsigned), true),
    ];
    // The new program said no, or could not be asked: the copy tells the same.
    for second in [Some(false), None] {
        for (name, build, other) in rows {
            let said = judge(false, || None, || second, || build);
            let wanted = if other { Leave::OtherCopy(build) } else { Leave::Refused };
            assert_eq!(said, wanted, "{name}, the new program said {second:?}");
            assert!(!said.lets(), "{name}: the list stays shut");
        }
    }
}

#[test]
fn only_a_yes_to_this_program_or_to_the_one_that_makes_the_pictures_or_a_run_that_asks_nothing_lets() {
    assert!(Leave::Given.lets() && Leave::Restart.lets() && Leave::Unasked.lets());
    assert!(!Leave::NoList(NO_LIST.to_string()).lets());
    assert!(!Leave::OtherCopy(app(Signature::AdHoc)).lets());
    assert!(!Leave::Refused.lets());
}

#[test]
fn a_run_that_does_not_ask_the_system_says_its_yes_is_the_yes_of_nobody() {
    assert_eq!(unasked(true), Leave::Unasked);
    assert_eq!(unasked(false), Leave::Refused, "a no that is said by the run is a plain refusal");
    assert_ne!(Leave::Unasked, Leave::Given, "it is never read as the system's yes to a copy that is installed");
    // Only the shipped app on macOS asks the system: an offscreen run says what is allowed itself, and so does a system that is not macOS.
    for (offscreen, macos, asks) in [(false, true, true), (true, true, false), (false, false, false), (true, false, false)] {
        assert_eq!(asks_the_system(offscreen, macos), asks, "offscreen {offscreen}, macOS {macos}");
    }
}

#[test]
fn a_kept_yes_is_not_trusted_after_a_picture_that_the_system_refused() {
    let second = Second::new();
    let began = Instant::now();
    assert_eq!(second.take(began), (None, true), "nothing is kept, and the first call looks");
    second.done(Some(true), began);
    let later = began + Duration::from_secs(1);
    assert_eq!(second.take(later), (Some(true), false), "a yes is kept for the call after");
    second.forget();
    assert_eq!(second.take(later), (None, true), "a picture was refused: the call after looks anew");
    // A look that is under way is not begun twice, and what it finds stands when it is done.
    assert_eq!(second.take(later), (None, false));
    second.done(Some(false), later);
    assert_eq!(second.take(later), (Some(false), false));
}

// The shapes of what `codesign -dvv` prints for an ad hoc build, a build with an identity and a folder that is not signed, written by hand: the tool is never run here.
const AD_HOC: &str = "\
Executable=/Applications/Cursio.app/Contents/MacOS/cursio
Identifier=dev.cursio.terminal
Format=app bundle with Mach-O thin (arm64)
CodeDirectory v=20400 size=1234 flags=0x20002(adhoc,linker-signed) hashes=30+7 location=embedded
Signature=adhoc
Info.plist entries=12
TeamIdentifier=not set
";
const COMPANY: &str = "\
Executable=/Applications/Cursio.app/Contents/MacOS/cursio
Identifier=dev.cursio.terminal
CodeDirectory v=20500 size=2345 flags=0x10000(runtime) hashes=60+7
Signature size=9012
Authority=Developer ID Application: Example Company (ABCDE12345)
Authority=Developer ID Certification Authority
Authority=Apple Root CA
TeamIdentifier=ABCDE12345
";
const DEVELOPMENT: &str = "\
Identifier=dev.cursio.terminal
Signature size=4800
   Authority=Apple Development: A Person (ZYXWV98765)
Authority=Apple Worldwide Developer Relations Certification Authority
";
const NOT_SIGNED: &str = "/Applications/Cursio.app: code object is not signed at all\n";

#[test]
fn how_an_app_is_signed_is_read_from_what_codesign_prints() {
    assert_eq!(Signature::read(AD_HOC), Signature::AdHoc);
    assert_eq!(Signature::read(COMPANY), Signature::Identified);
    assert_eq!(Signature::read(DEVELOPMENT), Signature::Identified);
    assert_eq!(Signature::read(NOT_SIGNED), Signature::Unsigned);
    for nothing in ["", "   \n", "codesign: some other thing", "Identifier=dev.cursio.terminal\n"] {
        assert_eq!(Signature::read(nothing), Signature::Unknown, "{nothing:?}");
    }
    assert!(app(Signature::AdHoc).may_be_unlisted() && app(Signature::Unsigned).may_be_unlisted());
    assert!(!app(Signature::Identified).may_be_unlisted(), "a signature with an identity stays with the app");
    assert!(!app(Signature::Unknown).may_be_unlisted(), "what is not known is not held against the copy");
}

#[test]
fn the_new_programs_line_is_read_back_from_what_cursio_screen_check_prints() {
    // The words are the ones that `check_command` prints (`check_says`), so a change of them stops being silent here.
    for (record, control, wanted) in [(true, true, true), (true, false, true), (false, true, false), (false, false, false)] {
        let says = check_says(record, control);
        assert_eq!(recording_word(&says), Some(wanted), "{says}");
        let with_help = format!("{says}\nmacOS gives these to an app, and the app is the one that started this: a terminal, or Cursio.\n");
        assert_eq!(recording_word(&with_help), Some(wanted), "the help that follows is not read");
    }
    assert_eq!(recording_word("  screen recording    yes   pictures of windows"), Some(true), "the spaces between the words do not matter");
    let says_nothing = [
        "",
        "accessibility     yes   the mouse and the keyboard\n",
        "screen recording  maybe\n",
        "screen recordings  yes\n",
        "recording  yes\n",
        "screen recording\n",
    ];
    for nothing in says_nothing {
        assert_eq!(recording_word(nothing), None, "{nothing:?}");
    }
}

#[test]
fn the_app_folder_of_a_program_is_the_nearest_one_above_it() {
    assert_eq!(bundle_of(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio")), Some(Path::new("/Applications/Cursio.app").to_path_buf()));
    assert_eq!(
        bundle_of(Path::new("/Applications/Cursio.app/Contents/Frameworks/Helper.app/Contents/MacOS/helper")),
        Some(Path::new("/Applications/Cursio.app/Contents/Frameworks/Helper.app").to_path_buf())
    );
    assert_eq!(bundle_of(Path::new("/Users/someone/cursio/target/release/cursio")), None, "a build in a terminal runs from no app folder");
    assert_eq!(bundle_of(Path::new("/opt/thing.app")), None, "a program is not its own app folder");
}

#[test]
fn the_new_programs_answer_is_kept_for_the_call_after_and_asked_again_when_it_is_old() {
    let t = Instant::now();
    let after = |secs: f64| t + Duration::from_secs_f64(secs);
    let second = Second::new();
    // The first call is told to look; a call while the look is under way is told nothing and is not told to look.
    assert_eq!(second.take(t), (None, true));
    assert_eq!(second.take(after(0.05)), (None, false));
    // A no is kept for a breath only, so that two requests together start one program, and a person who comes back from Settings is answered anew.
    second.done(Some(false), after(0.1));
    assert_eq!(second.take(after(0.5)), (Some(false), false));
    let late = SECOND_RETRY.as_secs_f64() + 0.5;
    assert_eq!(second.take(after(late)), (None, true), "the old no is not told as news");
    // A yes is kept longer: a leave that was given does not go away while the app runs.
    second.done(Some(true), after(3.0));
    assert_eq!(second.take(after(20.0)), (Some(true), false));
    assert_eq!(second.take(after(3.0 + SECOND_LIFE.as_secs_f64())), (None, true));
    // A look that could not be made is no yes.
    second.done(None, after(40.0));
    assert_eq!(second.take(after(41.0)), (None, false));
    assert_eq!(second.take(after(43.0)), (None, true));
}

#[test]
fn a_test_starts_no_program_and_reads_no_signature_and_says_what_they_would() {
    // Where a test says nothing the new program is not known and the build is a plain app, whatever the test run is (it may have `CURSIO_HOME` set).
    assert_eq!(second_look(), None);
    assert_eq!(build_here(), app(Signature::Unknown));
    pretend_second(Some(false));
    pretend_build(Some(app(Signature::AdHoc)));
    assert_eq!((second_look(), build_here()), (Some(false), app(Signature::AdHoc)));
    pretend_second(None);
    pretend_build(None);
    assert_eq!((second_look(), build_here()), (None, app(Signature::Unknown)));
}

#[test]
fn the_facts_come_in_order_and_a_restart_or_another_copy_is_what_the_system_and_the_build_say() {
    let trial = Build { trial: true, ..app(Signature::AdHoc) };
    pretend_no_list(None);
    pretend_access(Some(Access::default()));
    // Nothing is found against a plain app: the leave is not given.
    assert_eq!(leave_now(), Leave::Refused);
    // The new program is let: the leave was given after this one began, whatever the copy is.
    pretend_second(Some(true));
    pretend_build(Some(trial));
    assert_eq!(leave_now(), Leave::Restart);
    // The new program is not let either, and the copy is a trial.
    pretend_second(Some(false));
    assert_eq!(leave_now(), Leave::OtherCopy(trial));
    // A list that the system does not give comes before them, and a yes of the system before everything.
    pretend_no_list(Some(NO_LIST));
    assert_eq!(leave_now(), Leave::NoList(NO_LIST.to_string()));
    pretend_access(Some(Access::ALL));
    assert_eq!(leave_now(), Leave::Given);
    pretend_no_list(None);
    pretend_second(None);
    pretend_build(None);
    pretend_access(None);
}

#[test]
fn the_system_is_asked_afresh_at_every_call() {
    pretend_no_list(None);
    pretend_access(Some(Access { recording: false, accessibility: true }));
    assert_eq!(leave_now(), Leave::Refused);
    // The leave is given in Settings and the same program is asked again: what it said before is not kept.
    pretend_access(Some(Access::ALL));
    assert_eq!(leave_now(), Leave::Given);
    pretend_access(Some(Access::default()));
    assert_eq!(leave_now(), Leave::Refused, "a leave that was taken away is no longer given");
    pretend_access(None);
}

#[test]
fn a_list_that_the_system_does_not_give_is_told_as_it_is_and_is_not_asked_where_the_system_says_yes() {
    pretend_access(Some(Access::default()));
    pretend_no_list(Some(NO_LIST));
    assert_eq!(leave_now(), Leave::NoList(NO_LIST.to_string()));
    pretend_access(Some(Access::ALL));
    assert_eq!(leave_now(), Leave::Given, "the list is no matter where the system says yes");
    pretend_no_list(None);
    pretend_access(None);
}
