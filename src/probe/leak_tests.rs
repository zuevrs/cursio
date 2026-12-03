//! A window test that leaves a flag of the PROCESS turned fails by itself, with its own name (b667).
//!
//! `motion_flags::ASKED_FOR_LESS` is one flag for the whole test process. A window test that turns it ("the system asked for less motion") and does not put it
//! back leaves every window test that runs after it in the same process with motion gone, and the victims are other files' tests: in r155 build124's
//! `sidebar_hide_tests` left it, six tests of `split_motion_window_tests` and `tab_bounce_tests` failed with `an ask hops: 0`, the sharded gate passed
//! once on the order of its deal, and the alone pass, which runs the failed tests in ONE process in alphabetical order, found them. `probe::lock_window`
//! now reads the process's flags when a test takes the window lock and again when the test lets it go (`WindowGuard`'s `Drop`), and the test that
//! turned one and did not give it back is the one that fails, by name; the flag is put back, so the tests after it are not its victims. `notify::pretend_active` is not read: it is a
//! thread's own in a test (`notify::tests::pretend_active_is_isolated_per_test_thread`), so it cannot reach another test, and forty tests of five files end with it set.
//!
//! What this file proves is the order that hid it: a leaker and the tests after it in ONE process, `--test-threads 1`, in alphabetical order. A test that
//! leaks on purpose cannot be part of the gate's run, so the tests named `proof_*` do nothing unless `CURSIO_LEAK_PROOF_CHILD` is set, and the test at the
//! bottom starts this test binary again with that variable and reads what the child says of each (the way `config::data_dir_tests` does it).

use super::*;
use gpui_kit::TestAppContext;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Set in the child: the `proof_*` tests then do what their names say; in every other run they return at once.
const CHILD: &str = "CURSIO_LEAK_PROOF_CHILD";

fn in_the_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

fn turn_motion_off(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    assert!(crate::widgets::asked_for_less_in_test(), "the proof turns the flag, and it is turned");
}

/// The leaker: it turns the flag after it has the lock and ends without putting it back.
#[gpui_kit::test]
fn proof_1_a_test_that_turns_motion_off_and_does_not_give_it_back(cx: &mut TestAppContext) {
    if !in_the_child() {
        return;
    }
    let _guard = lock_window();
    turn_motion_off(cx);
}

/// The same leaker, and it fails by itself on top: the lock must not make a second panic of it (a panic while one is in flight ends the process), and the flag must still be put back.
#[gpui_kit::test]
fn proof_2_a_test_that_fails_by_itself_with_motion_turned_off(cx: &mut TestAppContext) {
    if !in_the_child() {
        return;
    }
    let _guard = lock_window();
    turn_motion_off(cx);
    panic!("its own assertion failed, with motion turned off");
}

/// The victim of the leakers above, which run before it in the same process: it asks for nothing and finds the process as it starts.
#[gpui_kit::test]
fn proof_3_a_test_after_the_leakers_finds_the_process_as_it_starts(_cx: &mut TestAppContext) {
    if !in_the_child() {
        return;
    }
    let _guard = lock_window();
    assert!(
        !crate::widgets::asked_for_less_in_test(),
        "this test found motion asked away: a test before it in the same process turned it and left it turned"
    );
}

/// A test that does it right: it gives the flag back before its window lock goes, as `sidebar_hide_tests::Held` does. It passes.
#[gpui_kit::test]
fn proof_4_a_test_that_gives_motion_back_before_the_lock_goes(cx: &mut TestAppContext) {
    if !in_the_child() {
        return;
    }
    let _guard = lock_window();
    turn_motion_off(cx);
    crate::widgets::forget_the_ask_for_less_in_test();
}

/// The line `test NAME ... ok` or `... FAILED` of the child's output, which says what happened to a test.
fn verdict_of(said: &str, name: &str) -> Option<String> {
    let at = format!("::{name} ... ");
    said.lines().find_map(|line| line.split_once(&at).map(|(_, verdict)| verdict.trim().to_string()))
}

/// What the child's output says in the block of one failed test (`---- NAME stdout ----` up to the next block), which is where its panic message is.
fn block_of<'a>(said: &'a str, name: &str) -> &'a str {
    let head = format!("::{name} stdout ----");
    let Some(at) = said.find(&head) else { return "" };
    let rest = &said[at..];
    let end = rest[head.len()..].find("\n---- ").map_or(rest.len(), |next| next + head.len());
    &rest[..end]
}

#[test]
fn a_test_that_leaves_a_process_flag_turned_is_the_one_that_fails_and_the_tests_after_it_pass() {
    if in_the_child() {
        return;
    }
    let mut command = Command::new(std::env::current_exe().unwrap());
    // Every test of this module whose name begins `proof_`, in alphabetical order, in one process: the order that hid the leak of r155.
    command.args(["--test-threads", "1", "leak_tests::proof_"]).env(CHILD, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let shown = || format!("\nwhat the child said:\n{said}");

    let leaker = "proof_1_a_test_that_turns_motion_off_and_does_not_give_it_back";
    assert_eq!(verdict_of(&said, leaker).as_deref(), Some("FAILED"), "the test that left motion off must be the one that fails{}", shown());
    let block = block_of(&said, leaker);
    assert!(block.contains(&format!("{leaker} left the process's flags turned when it let go of the window lock")), "it fails with its own name{}", shown());
    // The flag moved from `widgets` to `motion_flags` (the engine reads it), so the failure names it there.
    assert!(block.contains("motion_flags::ASKED_FOR_LESS"), "and says which flag{}", shown());

    let both = "proof_2_a_test_that_fails_by_itself_with_motion_turned_off";
    assert_eq!(verdict_of(&said, both).as_deref(), Some("FAILED"), "a test that fails by itself still fails{}", shown());
    assert!(block_of(&said, both).contains("its own assertion failed, with motion turned off"), "with its own words{}", shown());
    assert!(said.contains(&format!("{both} left the process's flags turned")), "and the flag it left is told on the side, not by a second panic{}", shown());
    assert!(said.contains("test result: FAILED."), "the child ended by itself (a second panic would have ended it at once){}", shown());

    assert_eq!(verdict_of(&said, "proof_4_a_test_that_gives_motion_back_before_the_lock_goes").as_deref(), Some("ok"), "a test that gives it back passes{}", shown());
    assert_eq!(
        verdict_of(&said, "proof_3_a_test_after_the_leakers_finds_the_process_as_it_starts").as_deref(),
        Some("ok"),
        "the test after the leakers is not their victim: the flag was put back{}",
        shown()
    );
    assert!(said.contains("2 passed; 2 failed"), "two pass and two fail, and no other{}", shown());
}

#[test]
fn the_flags_that_a_test_turned_are_those_on_now_that_were_not_on_when_it_took_the_lock() {
    let off = ProcessFlags::default();
    let motion = ProcessFlags { asked_for_less: true };
    assert!(off.turned_since(off).is_empty());
    assert_eq!(motion.turned_since(off), vec![Flag::AskedForLess]);
    // A process that was found turned (by an earlier test that never held the lock) is not this test's to give back, and a flag the test turned back off is no leak.
    assert!(motion.turned_since(motion).is_empty());
    assert!(off.turned_since(motion).is_empty());
}
