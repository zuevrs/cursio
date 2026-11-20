//! A probe on a machine where every call to git takes long (b1904, the Windows laptop). A call of git there takes about 0.45 s where a Mac's takes a few milliseconds, the probe
//! makes four of them before it has its answer, and the 2 s that the whole question has (`DEADLINE`) were gone in one run of three: the Branch view said `cannot tell whether it
//! conflicts with main`, with nothing wrong with the branch. What a question is given scales with what one call of git is seen to take on this machine.

use super::*;
use crate::gitops::tests::Place;

/// How long each call of the stand-in waits: a good part of `DEADLINE` and under it, so that no call is too slow and four of them do not fit.
const EACH_CALL: Duration = if cfg!(windows) { Duration::from_secs(1) } else { Duration::from_millis(700) };

/// A `git` of the test's own, a program that takes the same time at each call and then answers as a git of 2.39 does where the merge goes through: its version, and the
/// places of the repository for the call that asks for them. Every call is written to `slow-git.calls` in the place. The time is fixed (`sleep`, and `ping` that waits a
/// second where Windows has no sleep that a script can run), so that how many of the calls fit in the question is what the test measures, and not the load of the machine.
fn slow_git(place: &Place) -> PathBuf {
    #[cfg(unix)]
    {
        let script = [
            "#!/bin/sh",
            "sleep 0.7",
            "echo \"$*\" >> \"$0.calls\"",
            "case \"$*\" in",
            "  *--version*) echo 'git version 2.39.5';;",
            "  *rev-parse*) printf '%s\\n%s\\n%s\\n%s\\n' /nowhere/objects \"$PWD\" 1111111111111111111111111111111111111111 2222222222222222222222222222222222222222;;",
            "esac",
            "",
        ]
        .join("\n");
        let program = crate::testkit::stage::executable(&place.dir.join("slow-git"), script);
        // The system looks at a program the first time that it is run (macOS): that is not what is counted here.
        let _ = std::process::Command::new(&program).arg("--version").output();
        let _ = std::fs::remove_file(place.dir.join("slow-git.calls"));
        program
    }
    #[cfg(windows)]
    {
        // The words after Cursio's own six are the call itself: `%8` (`--no-optional-locks`, `-c k=v` three times, and then the command).
        let script = [
            "@echo off",
            "ping -n 2 127.0.0.1 >nul",
            "set \"WHAT=%8\"",
            "echo %WHAT%>> \"%~dp0slow-git.calls\"",
            "if \"%WHAT%\"==\"--version\" (echo git version 2.39.5& exit /b 0)",
            "if \"%WHAT%\"==\"rev-parse\" (echo C:\\nowhere\\objects& echo %CD%& echo 1111111111111111111111111111111111111111& echo 2222222222222222222222222222222222222222& exit /b 0)",
            "exit /b 0",
            "",
        ]
        .join("\r\n");
        let program = place.dir.join("slow-git.cmd");
        std::fs::write(&program, script).unwrap();
        program
    }
}

/// How long one run of the stand-in takes by itself, started as the probe starts its calls: its own wait, and what it costs to start it and to end it. A machine that is quiet takes a little more than
/// `EACH_CALL`; where other runs hold every thread it takes twice that and more, and so does each call of the question (b2715).
fn one_run_alone(program: &Path, place: &Place) -> Duration {
    let began = Instant::now();
    let _ = crate::os_exec::command(program).arg("--version").current_dir(&place.dir).stdin(std::process::Stdio::null()).output();
    let took = began.elapsed();
    let _ = std::fs::remove_file(place.dir.join("slow-git.calls"));
    took
}

/// The most that a run of the stand-in may take by itself for the question to be put to the machine: half as long again as the stand-in waits. The first call of the question has `DEADLINE`, and the three that are
/// left are given twice what the first took (to `MOST_ONE_CALL`), so where a run takes more the answer is `Unknown`, as the question is made to say it for a git that slow, and it says nothing of the product.
fn quiet() -> Duration {
    EACH_CALL + EACH_CALL / 2
}

#[test]
fn a_probe_on_a_machine_where_every_call_to_git_is_slow_still_gives_its_answer() {
    let Some(place) = Place::new("probe_slow_calls") else { return };
    let program = slow_git(&place);
    let calls = place.dir.join("slow-git.calls");
    // b2715 asked up to three times, and a storm of runs outlasts three tries: where other runs hold every thread a run of the stand-in takes seconds, and a question that is given what its first call took (`MOST_ONE_CALL`
    // is the most that it counts for) says `Unknown` for a git that slow, as it is made to. So the question is put to the machine when it is QUIET (`quiet`: a run of the stand-in by itself that takes about its own time,
    // looked for until a deadline), and a try is read only if the machine is quiet again after it. What fails then is the answer: a question that is given no more for slow calls fails every try (four calls of a second are
    // more than the two seconds that `DEADLINE` is), so three in a row are what the test reads, and this is no way round what it is for. No time of the question is changed. A machine that is never quiet in the time
    // that is given says so and reads nothing, as a test that finds no git does: what the question is given is held without a machine by the test below.
    let waited = crate::testkit::slack_for(Duration::from_secs(90));
    let deadline = Instant::now() + waited;
    let (mut tries, mut wrong) = (0, 0);
    let (found, asked) = loop {
        let before = one_run_alone(&program, &place);
        if Instant::now() >= deadline {
            println!(
                "SKIPPED: {}: no run of the stand-in by itself took {:?} or less in {waited:?} (the last took {before:?}): the machine is too busy for the question to be put to it",
                std::thread::current().name().unwrap_or("a test"),
                quiet()
            );
            return;
        }
        if before > quiet() {
            continue;
        }
        tries += 1;
        let _ = std::fs::remove_file(&calls);
        let found = probe_with(&program, &place.dir, "main", DEADLINE);
        let asked = std::fs::read_to_string(&calls).unwrap_or_default();
        if matches!(found, Ok(Probe::Clean { .. })) {
            break (found.unwrap(), asked);
        }
        if one_run_alone(&program, &place) <= quiet() {
            wrong += 1;
            if wrong == 3 {
                break (found.unwrap(), asked);
            }
        }
    };
    assert_eq!(
        found,
        Probe::Clean { base: "main".into() },
        "each call takes about {EACH_CALL:?} and the question has {DEADLINE:?}: four calls are more than that, and the question is given what its calls need (tries: {tries}, on a quiet machine: {wrong}); the calls it made:\n{asked}"
    );
    assert_eq!(asked.lines().count(), 4, "the version, the branches of the base's name, the commits, and the merge:\n{asked}");
}

/// What the question is given for the calls that are left, with no machine in it: the times are the question's own, and each is held between the clock before the call and the clock after it, so that no load moves them.
#[test]
fn the_calls_that_are_left_are_given_twice_what_the_first_took_to_what_one_call_counts_for_and_never_past_the_ceiling() {
    let (program, root) = (Path::new("git"), Path::new("."));
    let asking = |began: Instant, patience: Duration| Asking { program, root, began, until: began + patience, patience };
    // A call of a few milliseconds (a Mac): the question keeps what it had, however long that is yet to run.
    let far = Instant::now() + Duration::from_secs(3600);
    let mut mac = asking(far, DEADLINE);
    mac.allow_for(Duration::from_millis(5), USUAL_CALLS);
    assert_eq!(mac.until, far + DEADLINE, "a machine where a call takes a few milliseconds is given what the question had");
    // Three calls are given twice what the first took, from the call: 0.45 s a call (the laptop of b1904) is 2.7 s, and a call that took longer than `MOST_ONE_CALL` counts for that much.
    for (took, counts_for) in [(Duration::from_millis(450), Duration::from_millis(450)), (Duration::from_secs(1), MOST_ONE_CALL), (Duration::from_secs(5), MOST_ONE_CALL)] {
        let wanted = counts_for * (USUAL_CALLS * MARGIN);
        let mut slow = asking(Instant::now(), DEADLINE);
        let before = Instant::now();
        slow.allow_for(took, USUAL_CALLS);
        let after = Instant::now();
        assert!(slow.until >= before + wanted && slow.until <= after + wanted, "a first call of {took:?} gives {wanted:?} from the call, and the question has {:?} from when it began", slow.until - slow.began);
    }
    // The whole question is never given more than the ceiling from when it began (a call count that is more than the question has the time for), and a test that asks for more is given what it asked.
    let mut long = asking(Instant::now(), DEADLINE);
    long.allow_for(MOST_ONE_CALL, 21);
    assert_eq!(long.until, long.began + CEILING, "twenty-one calls of a second do not make a question longer than the ceiling");
    let mut patient = asking(Instant::now(), 3 * CEILING);
    patient.allow_for(MOST_ONE_CALL, 21);
    assert_eq!(patient.until, patient.began + 3 * CEILING, "a question that was asked to take longer than the ceiling keeps its own time");
    // A question that has gone on for a while is held to the same ceiling from its beginning.
    let began = Instant::now().checked_sub(Duration::from_secs(8)).expect("this machine has been up for eight seconds");
    let mut old = asking(began, DEADLINE);
    old.allow_for(MOST_ONE_CALL, USUAL_CALLS);
    assert_eq!(old.until, began + CEILING, "six seconds from now is past the ceiling that began eight seconds ago");
}
