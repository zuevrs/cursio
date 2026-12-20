//! What stands behind a no of macOS to recording the screen (`leave.rs`): the reasons told apart, a yes that is nobody's told from the system's, what is asked and when, and the answer of a new
//! program kept for the call after, forgotten when the person comes back from Settings or a picture is refused, and never kept from a look that began before that.
//! Nothing here starts a program or asks the system: the facts are given, and the two things that the world gives (the new program, the signature) answer what a test says.

use super::leave::{
    Begin, Build, Kind, Look, SECOND_LIFE, SECOND_RETRY, Second, Signature, asks_the_system, build_kept, build_waiting, bundle_of, judge, recording_word, second_kept, second_waiting, unasked,
};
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
            Some(Look::No)
        },
        || {
            asked.set(asked.get() + 1);
            Some(app(Signature::AdHoc))
        },
    );
    assert_eq!(said, Some(Leave::Given));
    assert_eq!(asked.get(), 0, "a yes of the system is not looked behind");
}

#[test]
fn a_list_that_the_system_does_not_give_is_the_whole_answer_and_starts_nothing() {
    let said = judge(false, || Some(NO_LIST.to_string()), || panic!("the new program is not asked"), || panic!("the build is not asked"));
    assert_eq!(said, Some(Leave::NoList(NO_LIST.to_string())));
    assert!(!said.unwrap().lets(), "no list, nothing to offer");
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
        let said = judge(false, || None, || Some(Look::Yes), || Some(build)).expect("the new program has said");
        assert_eq!(said, Leave::Restart, "{build:?}");
        assert!(said.lets(), "the windows are offered: the system says yes to the program that makes the pictures");
    }
    let said = judge(false, || None, || Some(Look::Yes), || panic!("the build is not asked where the new program decides"));
    assert_eq!(said, Some(Leave::Restart));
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
    for (name, build, other) in rows {
        let said = judge(false, || None, || Some(Look::No), || Some(build)).expect("the new program has said");
        let wanted = if other { Leave::OtherCopy(build) } else { Leave::Refused };
        assert_eq!(said, wanted, "{name}");
        assert!(!said.lets(), "{name}: the list stays shut");
    }
}

// Mended to the new fact: a new program that could not be asked used to be read as a no (the copy told the same, as `OtherCopy` or `Refused`), which is a refusal said of a program that never said
// no: a probe that is slow or cannot start is not the system refusing, and the person was sent to Settings for what Settings does not mend. It is `Unknown` now, whatever the copy is, and the build is not asked.
#[test]
fn a_new_program_that_could_not_be_asked_is_neither_a_yes_nor_a_no_whatever_the_copy_is() {
    for build in [app(Signature::Identified), app(Signature::AdHoc), Build { trial: true, ..app(Signature::AdHoc) }, Build { bundled: false, ..app(Signature::Unknown) }] {
        let said = judge(false, || None, || Some(Look::Lost), || panic!("the build is no matter where nothing can be told: {build:?}")).expect("it is said that it is not known");
        assert_eq!(said, Leave::Unknown, "{build:?}");
        assert!(!said.lets(), "nothing is let, and nothing is refused as a mended thing");
    }
}

#[test]
fn a_fact_that_is_not_there_yet_leaves_the_answer_open_for_the_caller_that_does_not_wait() {
    // The new program has said nothing yet: nothing is told, and the build is not asked.
    assert_eq!(judge(false, || None, || None, || panic!("the build is not asked before the new program has said")), None);
    // It said no, and how the app is signed is not read yet: the kind of the refusal is not known.
    assert_eq!(judge(false, || None, || Some(Look::No), || None), None);
    // What it said where the build is no matter is told whether or not the build is read.
    assert_eq!(judge(false, || None, || Some(Look::Yes), || None), Some(Leave::Restart));
    assert_eq!(judge(false, || None, || Some(Look::Lost), || None), Some(Leave::Unknown));
    // A list that the system does not give and a yes of the system need no look at all.
    assert_eq!(judge(false, || Some(NO_LIST.to_string()), || None, || None), Some(Leave::NoList(NO_LIST.to_string())));
    assert_eq!(judge(true, || None, || None, || None), Some(Leave::Given));
}

#[test]
fn only_a_yes_to_this_program_or_to_the_one_that_makes_the_pictures_or_a_run_that_asks_nothing_lets() {
    assert!(Leave::Given.lets() && Leave::Restart.lets() && Leave::Unasked.lets());
    assert!(!Leave::NoList(NO_LIST.to_string()).lets());
    assert!(!Leave::OtherCopy(app(Signature::AdHoc)).lets());
    assert!(!Leave::Refused.lets());
    assert!(!Leave::Unknown.lets(), "a check that could not be made lets nothing");
}

#[test]
fn a_copy_is_told_by_its_kind_in_the_order_of_what_the_person_can_do_about_it() {
    assert_eq!(Build { trial: true, bundled: false, signature: Signature::AdHoc }.kind(), Kind::Trial, "a trial is a trial before it is anything else");
    assert_eq!(Build { trial: false, bundled: false, signature: Signature::AdHoc }.kind(), Kind::NoApp);
    assert_eq!(app(Signature::AdHoc).kind(), Kind::Rebuilt);
    assert_eq!(app(Signature::Unsigned).kind(), Kind::Rebuilt);
    assert_eq!(app(Signature::Identified).kind(), Kind::Plain);
    assert_eq!(app(Signature::Unknown).kind(), Kind::Plain, "what is not known is not held against the copy");
    for kind in [Kind::Trial, Kind::NoApp, Kind::Rebuilt, Kind::Plain] {
        let build = match kind {
            Kind::Trial => Build { trial: true, ..app(Signature::Identified) },
            Kind::NoApp => Build { bundled: false, ..app(Signature::Identified) },
            Kind::Rebuilt => app(Signature::AdHoc),
            Kind::Plain => app(Signature::Identified),
        };
        assert_eq!(build.may_be_unlisted(), kind != Kind::Plain, "{kind:?}");
    }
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
    let Begin::Ask(first) = second.begin(began) else { panic!("nothing is kept, and the first call looks") };
    second.done(first, Look::Yes, began);
    let later = began + Duration::from_secs(1);
    assert_eq!(second.begin(later), Begin::Kept(Look::Yes), "a yes is kept for the call after");
    second.forget();
    let Begin::Ask(again) = second.begin(later) else { panic!("a picture was refused: the call after looks anew") };
    // A look that is under way is not begun twice, and what it finds stands when it is done.
    assert_eq!(second.begin(later), Begin::Under);
    second.done(again, Look::No, later);
    assert_eq!(second.begin(later), Begin::Kept(Look::No));
}

// A leave that is taken away while it is asked about: a look that began before what was kept was forgotten (the person came back from Settings, or a picture was refused) found its answer in
// the time before, and it must not be kept as the news. It was kept before: the answer of the look that was under way was written over the forgotten one when it was done.
#[test]
fn a_look_that_is_under_way_when_what_was_kept_is_forgotten_is_not_kept_when_it_is_done() {
    let second = Second::new();
    let t = Instant::now();
    let Begin::Ask(before) = second.begin(t) else { panic!("the first call looks") };
    second.forget();
    let Begin::Ask(after) = second.begin(t) else { panic!("a look that began before the change is not waited for: the call after looks anew") };
    assert_ne!(before, after);
    // The look from before is done: what it found is of the time before, and it neither stands nor ends the look that is under way now.
    second.done(before, Look::Yes, t);
    assert_eq!(second.kept(t), None, "an answer that was made before is not kept");
    assert_eq!(second.begin(t), Begin::Under, "and the look that began after the change is the one that is waited for");
    second.done(after, Look::No, t);
    assert_eq!(second.kept(t), Some(Look::No));
}

#[test]
fn a_call_that_waits_is_given_a_kept_answer_at_once_and_a_look_that_is_not_done_in_time_is_none() {
    let second = Second::new();
    // A look that is done as it is begun is the answer, and the call after reads it and starts nothing.
    assert_eq!(second.look(Duration::from_secs(5), |ticket| second.done(ticket, Look::Yes, Instant::now())), Some(Look::Yes));
    assert_eq!(second.look(Duration::ZERO, |_| panic!("a kept answer starts nothing")), Some(Look::Yes));
    assert_eq!(second.kept(Instant::now()), Some(Look::Yes));
    // A look that is not done by the time is none: the call goes, and the look goes on.
    let slow = Second::new();
    let began = Cell::new(0);
    assert_eq!(slow.look(Duration::ZERO, |_| began.set(began.get() + 1)), None);
    assert_eq!(began.get(), 1, "the look was begun, once");
    assert_eq!(slow.begin(Instant::now()), Begin::Under, "and nobody begins another while it is under way");
}

#[test]
fn a_call_that_waits_is_told_when_the_look_is_done_and_looks_again_when_what_it_waited_for_is_forgotten() {
    use std::sync::mpsc;
    let second = Second::new();
    let (send, made) = mpsc::channel();
    std::thread::scope(|scope| {
        // The call that waits is the one that is told to look; the look is made here, as a program that is started would make it.
        let waiting = scope.spawn(|| second.look(Duration::from_secs(60), move |ticket| send.send(ticket).expect("the test is there")));
        let before = made.recv().expect("the call that waits began the look");
        // The person comes back from Settings while the look is under way: it is of the time before, and the call that waits looks again.
        second.forget();
        let after = made.recv().expect("and it looked again");
        assert_ne!(before, after);
        second.done(before, Look::Yes, Instant::now());
        second.done(after, Look::No, Instant::now());
        assert_eq!(waiting.join().expect("the call that waited"), Some(Look::No), "it is told what the look after the change found, and not what the look before it found");
    });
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
    // The first call is told to look; a call while the look is under way is told so and is not told to look.
    let Begin::Ask(ticket) = second.begin(t) else { panic!("the first call looks") };
    assert_eq!(second.begin(after(0.05)), Begin::Under);
    assert_eq!(second.kept(after(0.05)), None, "nothing is kept while the look is under way");
    // A no is kept for a breath only, so that two requests together start one program, and a person who comes back from Settings is answered anew.
    second.done(ticket, Look::No, after(0.1));
    assert_eq!(second.begin(after(0.5)), Begin::Kept(Look::No));
    let late = SECOND_RETRY.as_secs_f64() + 0.5;
    assert_eq!(second.kept(after(late)), None, "the old no is not told as news");
    let Begin::Ask(ticket) = second.begin(after(late)) else { panic!("and the call after the old no looks anew") };
    // A yes is kept longer: a leave that was given does not go away while the app runs.
    second.done(ticket, Look::Yes, after(3.0));
    assert_eq!(second.kept(after(20.0)), Some(Look::Yes));
    assert_eq!(second.kept(after(3.0 + SECOND_LIFE.as_secs_f64())), None);
    // A look that could not be made is no yes: it is kept for a breath as a no is.
    let Begin::Ask(ticket) = second.begin(after(40.0)) else { panic!("and the call after the old yes looks anew") };
    second.done(ticket, Look::Lost, after(40.0));
    assert_eq!(second.kept(after(41.0)), Some(Look::Lost));
    assert_eq!(second.kept(after(43.0)), None);
}

#[test]
fn a_test_starts_no_program_and_reads_no_signature_and_says_what_they_would() {
    // Where a test says nothing the new program could not be asked and the build is a plain app, whatever the test run is (it may have `CURSIO_HOME` set).
    assert_eq!(second_waiting(), Look::Lost);
    assert_eq!(build_waiting(), app(Signature::Unknown));
    assert_eq!(build_kept(), Some(app(Signature::Unknown)), "a test has the build at once");
    pretend_second(Some(false));
    pretend_build(Some(app(Signature::AdHoc)));
    assert_eq!((second_waiting(), build_waiting()), (Look::No, app(Signature::AdHoc)));
    pretend_second(None);
    pretend_build(None);
    assert_eq!((second_waiting(), build_waiting()), (Look::Lost, app(Signature::Unknown)));
}

#[test]
fn the_facts_come_in_order_and_a_restart_or_another_copy_is_what_the_system_and_the_build_say() {
    let trial = Build { trial: true, ..app(Signature::AdHoc) };
    pretend_no_list(None);
    pretend_access(Some(Access::default()));
    // Mended to the new fact: a new program that could not be asked is no no, so "nothing is found against a plain app" is said with the new program's own no.
    pretend_second(Some(false));
    assert_eq!(leave_now(), Leave::Refused);
    // A new program that could not be asked says that it is not known.
    pretend_second(None);
    assert_eq!(leave_now(), Leave::Unknown);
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
    pretend_second(Some(false));
    pretend_access(Some(Access { recording: false, accessibility: true }));
    assert_eq!(leave_now(), Leave::Refused);
    // The leave is given in Settings and the same program is asked again: what it said before is not kept.
    pretend_access(Some(Access::ALL));
    assert_eq!(leave_now(), Leave::Given);
    pretend_access(Some(Access::default()));
    assert_eq!(leave_now(), Leave::Refused, "a leave that was taken away is no longer given");
    pretend_second(None);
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

#[test]
fn the_window_thread_reads_what_is_kept_and_a_thread_that_waits_makes_the_look() {
    pretend_build(Some(app(Signature::AdHoc)));
    pretend_second(Some(true));
    assert_eq!(no_kept(), None, "nothing is kept yet: the window's thread asks nobody, and says that it is not known");
    assert_eq!(no_told(), Leave::Restart, "a thread that waits makes the look");
    assert_eq!(no_kept(), Some(Leave::Restart), "and what it found is what the window's thread reads after");
    // The person comes back from System Settings: what was kept is not trusted, and the answer is made anew.
    forget_leave();
    assert_eq!(no_kept(), None, "what was kept is forgotten when the window comes back to the front");
    pretend_second(Some(false));
    assert_eq!(no_told(), Leave::OtherCopy(app(Signature::AdHoc)), "the new program is not let either, and the copy is signed for this build only");
    assert_eq!(no_kept(), Some(Leave::OtherCopy(app(Signature::AdHoc))));
    // A look that could not be made is no refusal, and is kept for a breath as a no is.
    pretend_second(None);
    assert_eq!(no_told(), Leave::Unknown);
    assert_eq!(no_kept(), Some(Leave::Unknown));
    pretend_second(None);
    pretend_build(None);
}

#[test]
fn what_the_new_program_said_is_read_back_by_the_window_thread_and_the_copy_matters_only_where_it_said_no() {
    // A yes or a check that could not be made is told whatever the copy is; the copy is read, and told, only where the new program said no.
    pretend_build(Some(Build { trial: true, ..app(Signature::AdHoc) }));
    pretend_second(Some(true));
    no_told();
    assert_eq!(second_kept(), Some(Look::Yes));
    assert_eq!(no_kept(), Some(Leave::Restart), "the build is no matter where the new program is let");
    pretend_second(Some(false));
    no_told();
    assert_eq!(second_kept(), Some(Look::No));
    assert!(matches!(no_kept(), Some(Leave::OtherCopy(build)) if build.trial));
    pretend_second(None);
    pretend_build(None);
}

#[test]
fn a_yes_of_the_system_is_not_believed_after_a_picture_was_refused() {
    pretend_no_list(None);
    pretend_build(None);
    pretend_access(Some(Access::ALL));
    pretend_second(Some(false));
    assert_eq!(leave_now(), Leave::Given, "the yes of the system is the question that costs nothing");
    assert_eq!(leave_after_a_refusal(), Leave::Refused, "and a new program that is not let says that the leave was taken away while this one ran");
    pretend_second(Some(true));
    assert_eq!(leave_after_a_refusal(), Leave::Restart, "where the new program is let the leave stands");
    pretend_second(None);
    assert_eq!(leave_after_a_refusal(), Leave::Unknown, "and where it could not be asked nothing is told of it");
    pretend_access(None);
    pretend_second(None);
}

#[test]
fn whether_macos_lets_cursio_record_is_asked_of_recording_alone_and_the_way_back_from_a_no_is_the_same_with_accessibility_on_and_off() {
    pretend_no_list(None);
    pretend_build(None);
    for accessibility in [true, false] {
        // This program is let: that is the whole of the answer, and nothing is looked behind it.
        pretend_access(Some(Access { recording: true, accessibility }));
        pretend_second(Some(false));
        assert!(recording(), "accessibility {accessibility}");
        assert_eq!(leave_now(), Leave::Given, "accessibility {accessibility}");
        // This program is not let and a new program is: the leave was given while this one ran, whether or not Cursio may also read other apps.
        pretend_access(Some(Access { recording: false, accessibility }));
        pretend_second(Some(true));
        assert!(!recording(), "accessibility {accessibility}");
        assert_eq!(leave_now(), Leave::Restart, "accessibility {accessibility}");
        assert_eq!(leave_after_a_refusal(), Leave::Restart, "accessibility {accessibility}");
        // Neither is let: the refusal is the plain one, and the way back from it is the same.
        pretend_second(Some(false));
        assert_eq!(leave_now(), Leave::Refused, "accessibility {accessibility}");
        assert_eq!(leave_after_a_refusal(), Leave::Refused, "accessibility {accessibility}");
    }
    pretend_second(None);
    pretend_access(None);
}
