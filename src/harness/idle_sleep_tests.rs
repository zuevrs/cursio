//! A scripted run never holds the real Mac awake (`build56`'s loose end, `fix113` p5): `ScriptedPlatform` answers the platform's door for an
//! idle-sleep assertion with a guard that does nothing, and does not hand the call on to the real platform, whose guard is a real assertion
//! (`NSProcessInfo.beginActivity`). A run that no script drives (the Mac's window, which has the wrapper for its text system) hands the call on, and
//! `plain_platform_tests` pins that this is all that it does. `workspace/awake.rs` takes no door of the platform in a scripted run (its `replaced()` is true for
//! `cfg!(test)`, the `offscreen` feature and `CURSIO_SCRIPT`), and this is what stops the next caller that is not it.
//!
//! The platform that the scripted one wraps cannot be made in a test (the Mac's is made on the main thread, and GPUI's own test platform is
//! private to GPUI), so the first test reads the door as it is written in the file, as `waits_tests.rs` reads `report_of`, and the second
//! runs what the door answers with.
use super::*;

/// The body of `prevent_idle_sleep` in `impl gpui_kit::Platform for ScriptedPlatform`, as the file has it.
fn the_door() -> String {
    let source = crate::testkit::tree::read("src/harness.rs");
    let platform = source.split("impl gpui_kit::Platform for ScriptedPlatform {").nth(1).expect("the scripted platform is in the file");
    let from = platform.split("fn prevent_idle_sleep(").nth(1).expect("the scripted platform has the door");
    from.split("\n    }\n").next().expect("the door ends").to_string()
}

#[test]
fn the_door_for_an_assertion_of_a_scripted_platform_does_not_go_to_the_real_platform() {
    // This pin said that the door never names the real platform. The wrapper now stands in front of the Mac's window as well, and in a run that no script drives the door must be
    // the real one: so what is pinned is that the real platform is named only before the guard that does nothing, in the branch of a run that is not scripted.
    let door = the_door();
    let (plain_run, scripted_run) = door.split_once("no_idle_sleep_guard()").expect("the door answers a scripted run with the guard that does nothing");
    assert!(plain_run.contains("if !self.scripted"), "the real platform's door is taken only by a run that no script drives: {door}");
    assert!(!scripted_run.contains("inner"), "a scripted run that used the platform's door would hold the real Mac awake: {door}");
}

#[test]
fn what_the_door_answers_is_a_guard_that_is_given_at_once_and_does_nothing() {
    let guard = futures::executor::block_on(no_idle_sleep_guard()).expect("the door gives a guard, not a refusal");
    // Letting go of it is the only thing a guard can be asked, and a guard that holds nothing has nothing to give back.
    drop(guard);
}
