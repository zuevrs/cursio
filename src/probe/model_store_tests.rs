//! The lists of models that agents told the process are given back by the window lock, so a window test finds the store as the one before it found it.
//!
//! `small_jobs` keeps, for the whole process, what each agent listed the last time a Thread of it said so. About seventy window tests of the Thread tell it a list of Claude's models (opening the
//! model chip is all it takes, `ChatView::model_list_seen`), each list a stand-in's, and none gave it back: the window test that ran next, in whatever file, found the last one's list. With a small-job
//! model set, a Settings row then says "not used now" about a model that list lacks (`settings_ui::window_tests::small_job_model` has to `forget` the list for itself because of it). `probe::lock_window`
//! now holds a `small_jobs::Kept` for each window test and gives the store back when the test lets go of the lock, whether the test passed or failed.
//!
//! What this file proves is the order that showed it: a test that tells the store and the tests after it in ONE process, `--test-threads 1`, in alphabetical order, the real chat test that was the last
//! to tell the store Claude's list among them. A test that tells it on purpose cannot be part of the gate's run, so the tests named `proof_` do nothing unless `CURSIO_STORE_PROOF_CHILD` is set, and the
//! test at the bottom starts this test binary again with that variable and reads what the child says of each (the way `leak_tests` does it).

use super::*;
use crate::acp::ModelUsed;
use crate::small_jobs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Set in the child: the `proof_*` tests then do what their names say; in every other run they return at once.
const CHILD: &str = "CURSIO_STORE_PROOF_CHILD";

/// The real chat test that ends the order of the Thread's window tests with a list of Claude's models in the store: `model-a, model-b`.
const REAL_LEAKER: &str = "real_switches::claudes_ultracode_is_a_row_with_a_switch_and_is_a_chip_of_the_bar_only_while_it_is_on";

fn in_the_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

fn listing(values: &[&str]) -> Vec<(String, String)> {
    values.iter().map(|value| (value.to_string(), value.to_uppercase())).collect()
}

#[test]
fn what_a_window_test_told_the_store_is_given_back_and_the_keys_of_other_tests_are_not_touched() {
    let _window = lock_window();
    // What the test finds: a list and a failed try for Claude Code, no list for Codex, and a key that only a test of `small_jobs` would use.
    small_jobs::seen("claude", listing(&["found-a", "found-b"]));
    small_jobs::outcome("claude", "found-a", &ModelUsed::NotListed);
    crate::testkit::small_jobs::forget("codex");
    small_jobs::seen("small-jobs-test-store-proof", listing(&["first"]));
    {
        let kept = crate::testkit::small_jobs::Kept::take();
        // A Thread tells the store other things: another list, a try that used its model, a list for the agent that had none, a new word for the other test's key.
        small_jobs::seen("claude", listing(&["leaked"]));
        small_jobs::outcome("claude", "found-a", &ModelUsed::Own);
        small_jobs::seen("codex", listing(&["leaked-for-codex"]));
        small_jobs::seen("small-jobs-test-store-proof", listing(&["second"]));
        assert_eq!(small_jobs::is_listed("claude", "leaked"), Some(true), "the store took what it was told");
        drop(kept);
    }
    assert_eq!(small_jobs::is_listed("claude", "found-a"), Some(true), "the list that was found is back");
    assert_eq!(small_jobs::is_listed("claude", "leaked"), Some(false), "and the list that was told is gone");
    assert!(small_jobs::not_used_words("claude", "Claude Code", "found-a").is_some(), "the failed try that was found is back too");
    assert_eq!(small_jobs::is_listed("codex", "leaked-for-codex"), None, "an agent that had no list has none again");
    assert_eq!(small_jobs::is_listed("small-jobs-test-store-proof", "second"), Some(true), "a key that is no agent's is not the guard's to put back");
    crate::testkit::small_jobs::forget("small-jobs-test-store-proof");
}

#[test]
fn a_test_that_fails_gives_the_store_back_as_well() {
    let _window = lock_window();
    crate::testkit::small_jobs::forget("claude");
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _kept = crate::testkit::small_jobs::Kept::take();
        small_jobs::seen("claude", listing(&["told-before-the-failure"]));
        panic!("a test of the Thread failed after its menu told the store a list");
    }));
    assert!(failed.is_err(), "the stand-in test fails on purpose");
    assert_eq!(small_jobs::is_listed("claude", "told-before-the-failure"), None, "the list was given back while the test unwound");
}

/// The leaker: a Thread that tells the store a list and a failed try for Claude Code and ends with them there.
#[test]
fn proof_1_a_test_that_tells_the_store_what_claude_lists_and_does_not_give_it_back() {
    if !in_the_child() {
        return;
    }
    let _window = lock_window();
    small_jobs::seen("claude", listing(&["leaked-model"]));
    small_jobs::outcome("claude", "leaked-model", &ModelUsed::NotListed);
}

/// The victim of the leakers, which run before it in the same process: a window test that asks nothing of the store and finds no list, from the stand-in leaker above or from the real one.
#[test]
fn proof_2_a_test_after_the_leakers_finds_the_store_as_a_process_starts_it() {
    if !in_the_child() {
        return;
    }
    let _window = lock_window();
    for told in ["leaked-model", "model-a"] {
        assert_eq!(small_jobs::is_listed("claude", told), None, "{told}: a test before this one in the same process told the store a list of Claude's models and left it there");
    }
    assert_eq!(small_jobs::not_used_words("claude", "Claude Code", "leaked-model"), None, "and a failed try that was left there");
}

/// The line `test NAME ... ok` or `... FAILED` of the child's output, which says what happened to a test.
fn verdict_of(said: &str, name: &str) -> Option<String> {
    let at = format!("::{name} ... ");
    said.lines().find_map(|line| line.split_once(&at).map(|(_, verdict)| verdict.trim().to_string()))
}

#[test]
fn a_test_that_leaves_a_list_in_the_store_is_not_the_one_the_next_test_pays_for() {
    if in_the_child() {
        return;
    }
    let mut command = Command::new(std::env::current_exe().unwrap());
    // The real chat test and the proofs, in one process and in alphabetical order: `chat_ui` first, then the leaker, then the victim.
    command.args(["--test-threads", "1", REAL_LEAKER, "model_store_tests::proof_"]).env(CHILD, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let shown = || format!("\nwhat the child said:\n{said}");

    assert_eq!(verdict_of(&said, "claudes_ultracode_is_a_row_with_a_switch_and_is_a_chip_of_the_bar_only_while_it_is_on").as_deref(), Some("ok"), "the real chat test ran, and it is the one that tells the store{}", shown());
    for name in ["proof_1_a_test_that_tells_the_store_what_claude_lists_and_does_not_give_it_back", "proof_2_a_test_after_the_leakers_finds_the_store_as_a_process_starts_it"] {
        assert_eq!(verdict_of(&said, name).as_deref(), Some("ok"), "{name}{}", shown());
    }
    assert!(said.contains("3 passed; 0 failed"), "the three tests passed and no other ran{}", shown());
}
