//! The folder that `data_dir()` names in a test process: `$TMPDIR/cursio-test-home-<process id>`. It is taken away when the process ends (`scratch::remove_at_exit`; a process that
//! is killed leaves it) and process ids come round, so a process that was given the id of an earlier one found what that one had saved: the marks of the Sessions panel
//! made two window tests say that a press had "archived the next session" (b128: with the marks planted, 20 of 20 runs were red). The first use
//! in a process empties the folder, and no later use does, or what one test saved would be gone before the next read it.
//!
//! "The first use in a process" is seen only from a process of its own, which the tests of this binary are not (the ones that ran before have
//! used the folder already). So the test starts this test binary again, for this one test, with a `$TMPDIR` of its own to leave the real one
//! alone, and the child does the checking.

use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Set in the child: the same test, which then does the checking and not the starting.
const CHILD: &str = "CURSIO_DATA_DIR_TEST_CHILD";

/// The name of the test below, which is what the child is asked to run (a name that no test has would run none, and the parent says so).
const TEST: &str = "the_folder_of_a_test_process_is_emptied_by_its_first_use_and_by_no_other";

/// What the child does: nothing has asked for the folder yet in this process, so what lies in it now is what an earlier process of the same
/// id left, put there by hand.
fn as_the_first_use_of_a_process() {
    let home = std::env::temp_dir().join(format!("cursio-test-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("session-marks.json"), "{}").unwrap();

    let first = data_dir();
    assert_eq!(first, home, "the folder of a test process is named by its process id");
    assert!(!first.join("session-marks.json").exists(), "the first use did not empty what an earlier process of this id left in the folder");

    // What a test of this process saves is its own, and the tests that read it after it have to find it.
    std::fs::create_dir_all(&first).unwrap();
    std::fs::write(first.join("saved-by-a-test"), "x").unwrap();
    assert_eq!(data_dir(), first, "the folder moved between two uses");
    assert!(first.join("saved-by-a-test").exists(), "a later use emptied what a test of this process had saved in the folder");
}

#[test]
fn the_folder_of_a_test_process_is_emptied_by_its_first_use_and_by_no_other() {
    if std::env::var_os(CHILD).is_some() {
        as_the_first_use_of_a_process();
        return;
    }
    let scratch = std::env::temp_dir().join(format!("cursio-data-dir-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();

    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", TEST])
        .env(CHILD, "1")
        .env("TMPDIR", &scratch)
        .env_remove("CURSIO_HOME")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&scratch);

    assert!(out.status.success(), "the child process failed:\n{said}");
    assert!(said.contains("1 passed; 0 failed"), "the child ran no test of this name, so it checked nothing:\n{said}");
}
