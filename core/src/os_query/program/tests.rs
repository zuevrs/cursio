//! What the calls of `os_query` say of a program: which file it runs, when it began, and that a number is ended only while it is the program that was looked at (a number is given to another program once the one that had it is
//! gone). The program that is looked at is this test program started again as one that only waits (`CURSIO_TEST_QUERY_CHILD`).

use super::*;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Set in the program that waits to be ended.
const CHILD: &str = "CURSIO_TEST_QUERY_CHILD";
/// The whole path of the test that is that program, as the test binary is asked for it.
const CHILD_TEST: &str = "os_query::program::tests::a_program_that_waits_to_be_ended";

/// Not a test of its own: where the test binary is started again for it (`CHILD` is set) it waits for the test that started it to end it. Everywhere else it has nothing to do.
#[test]
fn a_program_that_waits_to_be_ended() {
    if std::env::var_os(CHILD).is_some() {
        std::thread::sleep(Duration::from_secs(120));
    }
}

/// This test program, started again as the one that waits.
fn waiting() -> Child {
    Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("this test program starts again")
}

/// Takes the program away at the end of a test, whatever the test came to.
struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_program_is_told_by_the_file_it_runs_and_the_moment_it_began() {
    let child = Ends(waiting());
    let pid = child.0.id();
    let program = program_of(pid).expect("the system says what a program that runs is");
    let own = std::env::current_exe().expect("the test program");
    assert_eq!(program.file.file_name(), own.file_name(), "it runs the file of this test program: {:?}", program.file);
    assert!(program.began > 0, "{program:?}");
    assert_eq!(program_of(pid).map(|again| again.began), Some(program.began), "the moment is the program's own, and the same at every look");
    assert!(runs_since(pid, program.began), "the program that began then is there");
    assert!(!runs_since(pid, program.began + 1), "a program with the same number that began at another moment is not it");
    let this = program_of(std::process::id()).expect("this program is one too");
    assert!(this.began < program.began, "the one that was started began after the one that started it: {this:?} {program:?}");
}

#[test]
fn a_number_that_no_program_has_is_no_program() {
    let nobody = u32::MAX - 7;
    assert_eq!(program_of(nobody), None);
    assert!(!runs_since(nobody, 1));
    assert!(!end_program_since(nobody, 1).expect("a number that is no program's is nothing to refuse"));
}

#[test]
fn a_program_that_began_at_another_moment_is_left_and_the_one_that_began_then_is_ended() {
    let mut child = Ends(waiting());
    let pid = child.0.id();
    let began = program_of(pid).expect("it is there").began;
    assert!(!end_program_since(pid, began + 1).expect("nothing to refuse"), "a number is not enough to end a program by");
    assert!(!end_program_since(pid, began.saturating_sub(1)).expect("nothing to refuse"));
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.0.try_wait().expect("it can be asked").is_none(), "it was not ended");
    assert!(runs_since(pid, began));
    assert!(end_program_since(pid, began).expect("this program may end its own child"));
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while child.0.try_wait().expect("it can be asked").is_none() {
        assert!(Instant::now() < until, "the program that was told to end is still there");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!runs_since(pid, began), "it has ended");
    assert!(!end_program_since(pid, began).expect("nothing to refuse"), "and ending it again touches nothing");
}
