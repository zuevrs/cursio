//! A program that is here and cannot be run is told as broken, with why, and is not asked whether it is signed in; a program that has not shown that it runs is never said to be signed
//! out. The stand-ins are shell scripts of the test's own, never an agent.
#![cfg(unix)]

use super::*;

#[test]
fn a_program_that_does_not_start_is_broken_and_says_why() {
    let dir = temp("broken-start");
    // A script whose interpreter is not there is found, and the system cannot start it.
    let program = crate::testkit::stage::executable(&dir.join("pi"), "#!/no/such/interpreter\n");
    let probed = probe(Agent::Pi, &program, None);
    assert!(matches!(&probed, Probe::Broken(why) if !why.is_empty()), "{probed:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_program_that_ends_as_one_that_cannot_run_does_is_broken_and_one_that_ran_and_said_no_is_not() {
    let dir = temp("broken-codes");
    // The shell's codes for a program that cannot be run and for one that is not found (what a script ends with when the Node that it asks for is not there), and a program that a signal ended.
    for (name, body) in [("not-found", "exit 127"), ("not-run", "exit 126"), ("killed", "kill -9 $$")] {
        let program = stand_in(&dir, name, body);
        let probed = probe(Agent::Pi, &program, None);
        assert!(matches!(&probed, Probe::Broken(why) if !why.is_empty()), "{name}: {probed:?}");
    }
    // A program that ran and ended with a code of its own answered: it is not broken, and it has said no version.
    for code in [1, 2] {
        let program = stand_in(&dir, &format!("ends-{code}"), &format!("exit {code}"));
        assert_eq!(probe(Agent::Pi, &program, None), Probe::Answered { version: None, signed_in: None }, "exit {code}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_program_that_has_not_shown_that_it_runs_is_never_said_to_be_signed_out() {
    let dir = temp("broken-status");
    let home = temp("broken-status-home");
    // Codex's status command ends 1 when nobody is signed in. A program that ends 1 for every question has not said that: it may have fallen over, and then it says nothing. (A person who has
    // OPENAI_API_KEY in the environment is signed in whatever the program says.)
    let key = env_is_set("OPENAI_API_KEY");
    let falls_over = stand_in(&dir, "codex-falls-over", "exit 1");
    assert_eq!(probe(Agent::Codex, &falls_over, Some(&home)), Probe::Answered { version: None, signed_in: key.then_some(true) });
    // One that says its version and then that nobody is signed in is signed out, as it always was.
    let works = stand_in(&dir, "codex-works", "case \"$1\" in --version) echo 'codex-cli 9.9.9';; *) exit 1;; esac");
    assert_eq!(probe(Agent::Codex, &works, Some(&home)), Probe::Answered { version: Some("codex-cli 9.9.9".into()), signed_in: Some(key) });
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(home);
}
