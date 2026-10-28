//! A scripted run never holds the real Mac awake (`build56`'s loose end, `fix113` p5): `ScriptedPlatform` answers the platform's door for an
//! idle-sleep assertion with a guard that does nothing, and does not hand the call on to the real platform, whose guard is a real assertion
//! (`NSProcessInfo.beginActivity`). `workspace/awake.rs` takes no door of the platform in a scripted run (its `replaced()` is true for
//! `cfg!(test)`, the `offscreen` feature and `CURSIO_SCRIPT`), and this is what stops the next caller that is not it.
//!
//! The platform that the scripted one wraps cannot be made in a test (the Mac's is made on the main thread, and GPUI's own test platform is
//! private to GPUI), so the first test reads the door as it is written in the file, as `waits_tests.rs` reads `report_of`, and the second
//! runs what the door answers with.
use super::*;

/// The body of `prevent_idle_sleep` in `impl gpui_kit::Platform for ScriptedPlatform`, as the file has it.
fn the_door() -> String {
    let source = include_str!("../harness.rs");
    let platform = source.split("impl gpui_kit::Platform for ScriptedPlatform {").nth(1).expect("the scripted platform is in the file");
    let from = platform.split("fn prevent_idle_sleep(").nth(1).expect("the scripted platform has the door");
    from.split("\n    }\n").next().expect("the door ends").to_string()
}

#[test]
fn the_door_for_an_assertion_of_a_scripted_platform_does_not_go_to_the_real_platform() {
    let door = the_door();
    assert!(!door.contains("inner"), "a scripted run that used the platform's door would hold the real Mac awake: {door}");
    assert!(door.contains("no_idle_sleep_guard()"), "the door answers with the guard that does nothing: {door}");
}

#[test]
fn what_the_door_answers_is_a_guard_that_is_given_at_once_and_does_nothing() {
    let guard = futures::executor::block_on(no_idle_sleep_guard()).expect("the door gives a guard, not a refusal");
    // Letting go of it is the only thing a guard can be asked, and a guard that holds nothing has nothing to give back.
    drop(guard);
}
