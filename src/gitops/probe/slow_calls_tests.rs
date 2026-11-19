//! A probe on a machine where every call to git takes long (b1904, the Windows laptop). A call of git there takes about 0.45 s where a Mac's takes a few milliseconds, the probe
//! makes four of them before it has its answer, and the 2 s that the whole question has (`DEADLINE`) were gone in one run of three: the Branch view said `cannot tell whether it
//! conflicts with main`, with nothing wrong with the branch. What a question is given scales with what one call of git is seen to take on this machine.

use super::*;
use crate::gitops::tests::Place;

/// How long each call of the stand-in takes, in words for a failure: a good part of `DEADLINE` and under it, so that no call is too slow and four of them do not fit.
const EACH_CALL: &str = if cfg!(windows) { "1 s" } else { "0.7 s" };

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

#[test]
fn a_probe_on_a_machine_where_every_call_to_git_is_slow_still_gives_its_answer() {
    let Some(place) = Place::new("probe_slow_calls") else { return };
    let program = slow_git(&place);
    let calls = place.dir.join("slow-git.calls");
    // b2715: where other runs hold every thread, a call of the stand-in (`EACH_CALL`) takes several seconds to begin and to end, and a question that is scaled by one call is not given what four of those need
    // (`MOST_ONE_CALL`): that is a machine that is slower than the one that is pinned here, and the question says `Unknown` for it, as it is made to. It is asked again, up to three times, and the last answer is the one
    // that is read. A question that is given no more for slow calls fails each of the three (four calls of a second are more than the two seconds that `DEADLINE` is), so this is no way round what the test is for.
    let mut tries = 0;
    let (found, asked) = loop {
        tries += 1;
        let _ = std::fs::remove_file(&calls);
        let found = probe_with(&program, &place.dir, "main", DEADLINE);
        let asked = std::fs::read_to_string(&calls).unwrap_or_default();
        if tries == 3 || matches!(found, Ok(Probe::Clean { .. })) {
            break (found.unwrap(), asked);
        }
    };
    assert_eq!(
        found,
        Probe::Clean { base: "main".into() },
        "each call takes about {EACH_CALL} and the question has {DEADLINE:?}: four calls are more than that, and the question is given what its calls need (tries: {tries}); the calls it made:\n{asked}"
    );
    assert_eq!(asked.lines().count(), 4, "the version, the branches of the base's name, the commits, and the merge:\n{asked}");
}
