//! A program that is asked only whether it runs, for the page of the agents: it ran (with its version where it said one), or why it did not. The stand-ins are shell scripts of the test's own,
//! never an agent.
#![cfg(unix)]

use super::*;

#[test]
fn a_program_that_runs_is_told_to_run_and_is_asked_its_version_and_nothing_else() {
    let dir = temp("runs-ran");
    let log = dir.join("asked");
    let says = stand_in(&dir, "says", &format!("echo \"$@\" >> '{}'\necho 'tool 1.2.3'", log.display()));
    assert_eq!(runs(None, &says), Ok(Some("tool 1.2.3".into())));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "--version\n", "one question, the one that every agent is asked");
    // The word that the card of an agent gives for its version is the one it is asked with.
    assert_eq!(runs(Some(&["version"]), &says), Ok(Some("tool 1.2.3".into())));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "--version\nversion\n");
    // A program that ended with a code of its own, and said nothing, ran all the same: it is not asked what it thinks of the question.
    for code in [1, 2] {
        let program = stand_in(&dir, &format!("ends-{code}"), &format!("exit {code}"));
        assert_eq!(runs(None, &program), Ok(None), "exit {code}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_program_that_cannot_be_run_says_why_and_one_that_hangs_is_given_up_on_at_the_time_it_is_given() {
    let dir = temp("runs-not");
    // What the shell ends with for a program that cannot be run and for one that is not found (a script whose Node is not there), a program that a signal ended, and one whose interpreter is gone.
    for (name, body) in [("not-found", "exit 127"), ("not-run", "exit 126"), ("killed", "kill -9 $$")] {
        let program = stand_in(&dir, name, body);
        let why = runs(None, &program).expect_err(name);
        assert!(!why.is_empty(), "{name} says why");
    }
    let gone = crate::testkit::stage::executable(&dir.join("gone"), "#!/no/such/interpreter\n");
    assert!(runs(None, &gone).is_err_and(|why| !why.is_empty()));
    // A program that says nothing and does not end is given up on at the time given, and says that it did not answer: the page of the agents asks it off the window and never waits longer.
    let hangs = stand_in(&dir, "hangs", "sleep 30");
    let began = std::time::Instant::now();
    let why = runs_within(None, &hangs, Duration::from_millis(300)).expect_err("a program that does not answer has not shown that it runs");
    assert!(!why.is_empty());
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "given up on at once: {:?}", began.elapsed());
    let _ = std::fs::remove_dir_all(dir);
}
