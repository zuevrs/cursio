//! The folder that an agent's pictures are kept in is made, for the user alone, by the first picture that a process keeps (`transcript::keep_picture`: mode
//! 0700; a folder that others can enter is refused, and the picture is said as `[image]`), and it is made in the folder of the data of the test PROCESS
//! (`cursio-test-home-<process id>`), so that no two processes share it. What a test can do to it is therefore in its own process alone: a test that made the
//! folder by hand, as the umask has it (0755), turned every test that kept a picture after it, in that process, into a refusal (fix161 t5, b574: the tests
//! of `tools.rs` and `picture_alone.rs`, red in the gate in the shards where a test of `kept_images.rs` had run before them and green alone).
//!
//! Which tests run in one process, and in which order, is the gate's business (a shard is a list of names, and a window test of it may wait for another),
//! so a process cannot be steered from inside it: these tests start this test binary again, for the named tests only, one thread, in the order of their
//! names, as `config/data_dir_tests.rs` does.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The test of `kept_images.rs` that puts a picture in the folder of the pictures by itself, as a question may carry one.
const MAKES_FILES_THERE: &str = "acp::tests::kept_images::a_question_takes_in_a_picture_of_the_folder_of_the_data_and_of_the_old_folder_and_none_from_anywhere_else";

/// The tests that keep the picture of an agent: they run after the one above in the order of the names (`kept_images` is before `tools`).
const KEEP_A_PICTURE: [&str; 2] = [
    "acp::tests::tools::a_picture_that_a_tool_gives_back_is_a_link_to_a_file_in_what_the_tool_shows",
    "acp::tests::tools::a_picture_that_the_agent_says_is_kept_in_a_file_of_the_users_alone_and_said_as_a_link_to_it",
];

/// This test binary again, for the tests `names` only (a name that no test has runs none, and the caller says so), on one thread, with the `$TMPDIR` that the
/// caller gives it and the data folder of a test process (`$CURSIO_HOME` unset).
fn start(names: &[&str], tmp: &Path) -> Child {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact"])
        .args(names)
        .env("TMPDIR", tmp)
        .env_remove("CURSIO_HOME")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again")
}

/// What the child said, and whether it ended well.
fn said_by(child: Child) -> (bool, String) {
    let out = child.wait_with_output().unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[cfg_attr(windows, ignore = "this test starts the test program again to run two picture tests, and the new run finds none of them (running 0 tests)")]
#[test]
fn a_test_that_put_files_in_the_folder_of_the_pictures_leaves_it_as_the_tests_that_keep_a_picture_want_it() {
    let scratch = crate::testkit::scratch::fresh("kept-images-order");
    let names = [MAKES_FILES_THERE, KEEP_A_PICTURE[0], KEEP_A_PICTURE[1]];
    let (well, said) = said_by(start(&names, &scratch));
    assert!(well, "a test that keeps a picture failed in a process where the test of `kept_images.rs` ran before it:\n{said}");
    assert!(said.contains("3 passed; 0 failed"), "the child did not run the three tests that it was asked for, so it checked nothing:\n{said}");
}

#[cfg_attr(windows, ignore = "this test starts the test program again to run two picture tests, and the new run finds none of them (running 0 tests)")]
#[test]
fn two_processes_that_keep_the_same_picture_at_once_each_keep_it_in_a_folder_of_their_own() {
    // The gate gives all of its shards ONE `$TMPDIR` and the picture's file is named by what it is made of, so two shards that keep the test pixel at the same
    // time write the same NAME; it is the folder that tells them apart (`data_dir()` has the process id in it), and this is the test that says so.
    let scratch = crate::testkit::scratch::fresh("kept-images-two-processes");
    let first = start(&KEEP_A_PICTURE, &scratch);
    let second = start(&KEEP_A_PICTURE, &scratch);
    for (which, child) in [("first", first), ("second", second)] {
        let (well, said) = said_by(child);
        assert!(well, "the {which} of two processes that kept the same picture at once failed:\n{said}");
        assert!(said.contains("2 passed; 0 failed"), "the {which} child did not run the two tests that it was asked for, so it checked nothing:\n{said}");
    }
}
