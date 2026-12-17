//! Tests only: a measurement that is made on purpose and alone, and in no ordinary run of the tests.
//!
//! A test that counts what the whole program holds (its files, its threads) or that races threads against one another has to run where nothing else does, and it takes tens of seconds: it is a measurement and
//! no check. It is not `#[ignore]`d, because the number of tests that are ignored only goes down (`win_rules`); its first line is `if !alone(VARIABLE, time) { return; }` and `alone` answers in three ways:
//!
//! - Where the variable is not set it says `SKIPPED` and gives false: the test ends at once, which is all that an ordinary run of the tests pays for it.
//! - Where it is set, and the test is begun by a run of the crate's tests, it runs the test again as the one test of a new program (`--exact`, one thread, nothing captured) that is given `time` (more on a
//!   slow machine) and is ended when that is over, says again what that program said, fails the test if it failed, did not end in time or ran no test, and gives false: the caller returns.
//! - In that new program, which is told by `VARIABLE_ALONE`, it gives true and the test goes on with its work.
//!
//! What the new program says is read from a file and not from a pipe: a program that its work started and left running holds the end of a pipe open, and the run would wait for it after the time is over.

use super::scratch::Scratch;
use super::slack_for;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Whether this program makes the measurement that the variable `asked` stands for, now, as the one test that it runs. `within` is the time that the new program is given on a quiet machine; the
/// measurement takes a fraction of it, and a measurement that goes past it (a helper that waits for ever) is ended and the test fails.
pub fn alone(asked: &str, within: Duration) -> bool {
    let copy = format!("{asked}_ALONE");
    if std::env::var_os(&copy).is_some() {
        // The harness has written `test NAME ... ` and no end of line: what the work says begins on a line of its own.
        eprintln!();
        return true;
    }
    let current = std::thread::current();
    if std::env::var_os(asked).is_none() {
        eprintln!("SKIPPED: {} is a measurement: run it with {asked}=1 and --nocapture", current.name().unwrap_or("this test"));
        return false;
    }
    let test = current.name().expect("`alone` is asked from the thread of the test, which has the name of the test");
    match run_copy(test, &[(copy.as_str(), "1")], within) {
        Ok(said) => eprintln!("{said}"),
        Err(why) => panic!("{test}, made in a program of its own, did not pass: {why}"),
    }
    false
}

/// Runs the test with the whole path `test` as the one test of a new program (this program's own file) with the variables `envs` set for it, and gives what it said (its output and its errors, in
/// the order that it wrote them) or why it did not pass. The new program is given `within` (more on a slow machine) and is ended when that is over.
fn run_copy(test: &str, envs: &[(&str, &str)], within: Duration) -> Result<String, String> {
    let program = std::env::current_exe().map_err(|why| format!("this program has no file of its own to run again: {why}"))?;
    let place = Scratch::new("measure");
    let said = place.create().join("said.txt");
    let out = std::fs::File::create(&said).map_err(|why| format!("the file for what it says could not be made: {why}"))?;
    let errors = out.try_clone().map_err(|why| format!("the file for what it says could not be shared: {why}"))?;
    let mut copy = Command::new(program)
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .envs(envs.iter().copied())
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(errors)
        .spawn()
        .map_err(|why| format!("this program could not be run again: {why}"))?;
    let given = slack_for(within);
    let until = Instant::now() + given;
    let ended = loop {
        match copy.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(25)),
            Ok(None) => {
                let _ = copy.kill();
                let _ = copy.wait();
                break None;
            }
            Err(why) => {
                let _ = copy.kill();
                let _ = copy.wait();
                return Err(format!("it could not be waited for: {why}"));
            }
        }
    };
    let text = String::from_utf8_lossy(&std::fs::read(&said).unwrap_or_default()).into_owned();
    match ended {
        None => Err(format!("it did not end within {given:?} and was ended; what it said:\n{text}")),
        Some(status) if !status.success() => Err(format!("it failed ({status}); what it said:\n{text}")),
        Some(_) if !text.contains("1 passed") => Err(format!("it ran no test, `{test}` is no whole path of one; what it said:\n{text}")),
        Some(_) => Ok(text),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testkit::slack_below;

    /// The variable of the probe, which stands for the measurement of a test that asks for one.
    const ASKED: &str = "CURSIO_MEASURE_PROBE";
    /// What `alone` sets for the new program that makes the probe's work, and what the other probes are told by.
    const COPY: &str = "CURSIO_MEASURE_PROBE_ALONE";
    /// The folder where the probe that leaves a program running says the number of that program.
    const FOLDER: &str = "CURSIO_MEASURE_PROBE_FOLDER";

    /// The whole path of a test of this file.
    fn named(test: &str) -> String {
        let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
        format!("{module}::{test}")
    }

    /// What the program of the work says that it is, as the numbers after `word`.
    fn numbers<'a>(said: &'a str, word: &str) -> Vec<&'a str> {
        said.lines().filter_map(|line| line.split_once(word).map(|(_, number)| number.trim())).collect()
    }

    /// The test that stands for a measurement. In an ordinary run it is not asked for and ends at once; where the variable is set it makes its work in a program of its own, and says which.
    #[test]
    fn the_probe_of_a_measurement() {
        println!("PROBE begun {}", std::process::id());
        if !alone(ASKED, Duration::from_secs(60)) {
            return;
        }
        println!("PROBE made {}", std::process::id());
    }

    /// A test that fails, but only in a program that is run again for it.
    #[test]
    fn the_probe_that_fails() {
        if std::env::var_os(COPY).is_some() {
            panic!("the probe fails on purpose");
        }
    }

    /// A test that never ends, but only in a program that is run again for it.
    #[test]
    fn the_probe_that_does_not_end() {
        if std::env::var_os(COPY).is_some() {
            std::thread::sleep(Duration::from_secs(600));
        }
    }

    /// A test that starts a program that runs for half a minute, with the output of the test, and ends: only in a program that is run again for it. A shell starts it and says its number.
    #[test]
    fn the_probe_that_leaves_a_program_running() {
        if std::env::var_os(COPY).is_some() {
            let folder = std::env::var_os(FOLDER).expect("the probe is told a folder");
            let line = format!("sleep 30 & echo $! > '{}/kid'", std::path::Path::new(&folder).display());
            assert!(Command::new("/bin/sh").args(["-c", &line]).status().expect("sh runs").success());
        }
    }

    #[test]
    fn a_measurement_that_is_asked_for_is_made_once_in_a_new_program_that_runs_only_it() {
        let said = run_copy(&named("the_probe_of_a_measurement"), &[(ASKED, "1")], Duration::from_secs(60)).expect("the probe passes");
        // Two programs began the probe: the one that was asked for it and the one that it started. The work was made in the second and in no other, and each ran one test and no more.
        let (begun, made) = (numbers(&said, "PROBE begun "), numbers(&said, "PROBE made "));
        assert_eq!(begun.len(), 2, "the probe was begun by two programs:\n{said}");
        assert_ne!(begun[0], begun[1], "the new program is not the one that was asked:\n{said}");
        assert_eq!(made, [begun[1]], "the work is made once, in the new program:\n{said}");
        assert_eq!(said.matches("1 passed").count(), 2, "each of the two programs ran the one test:\n{said}");
    }

    #[test]
    fn a_new_program_that_fails_fails_the_test_with_what_it_said() {
        let why = run_copy(&named("the_probe_that_fails"), &[(COPY, "1")], Duration::from_secs(60)).expect_err("a probe that fails is no pass");
        assert!(why.contains("it failed") && why.contains("the probe fails on purpose"), "{why}");
    }

    #[test]
    fn a_new_program_that_does_not_end_is_ended_when_its_time_is_over_and_the_test_fails() {
        let began = Instant::now();
        let why = run_copy(&named("the_probe_that_does_not_end"), &[(COPY, "1")], Duration::from_secs(2)).expect_err("a probe that does not end is no pass");
        assert!(why.contains("did not end"), "{why}");
        assert!(began.elapsed() < slack_for(Duration::from_secs(30)), "it was ended when its time was over, and not left to sleep its ten minutes");
    }

    #[test]
    fn a_new_program_that_leaves_a_program_running_does_not_keep_the_run_waiting() {
        let folder = Scratch::new("measure-probe");
        let place = folder.create();
        let began = Instant::now();
        let said = run_copy(&named("the_probe_that_leaves_a_program_running"), &[(COPY, "1"), (FOLDER, place.to_str().expect("a path of text"))], Duration::from_secs(60));
        let waited = began.elapsed();
        // The sleeper is this test's own and is ended at once, whatever came of the run.
        if let Some(kid) = std::fs::read_to_string(place.join("kid")).ok().and_then(|text| text.trim().parse::<i32>().ok()) {
            // SAFETY: the number is that of the sleeper that the probe started a moment ago, which has half a minute to run; it is ended with the signal that cannot be ignored.
            unsafe { libc::kill(kid, libc::SIGKILL) };
        }
        said.expect("the probe passes");
        assert!(waited < slack_below(Duration::from_secs(20), Duration::from_secs(30)), "the run waited for the program that the work left running (half a minute): {waited:?}");
    }

    #[test]
    fn a_name_that_is_no_test_is_an_error_and_no_pass() {
        let why = run_copy(&named("no_such_probe"), &[(COPY, "1")], Duration::from_secs(60)).expect_err("a run of no test is no pass");
        assert!(why.contains("ran no test"), "{why}");
    }
}
