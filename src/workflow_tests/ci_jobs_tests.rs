//! A mend of the CI workflow that stood between a run and its verdict (b3698): the Tests step of the Linux job. It is read as text, like the rest of
//! this module.

use super::*;

/// b3698. On the tag v0.1.0-alpha.5 the Tests step of the Linux job built the crate at opt-level 3 on GitHub's two-core runner and stood 48 minutes,
/// and then "the hosted runner lost communication with the server": a run starved, not a test failed. The local gate builds its tests with the crate
/// at opt-level 0 and its dependencies at their optimised build (15 minutes of compiling against 4, measured where the gate sets it); the step does
/// the same, with the stack that the deepest test needs at opt-level 0, and still through the rule that runs a failed test again alone.
#[test]
fn the_linux_job_builds_its_tests_with_the_crate_at_opt_level_zero() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let steps = the_job(&all, "linux").steps();
    let tests = steps.iter().find(|step| field(step, "name").as_deref() == Some("Tests")).expect("the Linux job has a step called Tests");
    let run = field(tests, "run").expect("the Tests step runs something");
    for part in ["bash release/runner/retest_alone.sh cargo test --locked --release --no-default-features", "--no-fail-fast"] {
        assert!(run.contains(part), "the Tests step of the Linux job runs `{part}`: {run}");
    }
    assert!(
        run.contains("--config profile.release.package.cursio.opt-level=0"),
        "the crate is built at opt-level 0, as the gate builds its tests; at opt-level 3 the step starved GitHub's Linux runner: {run}"
    );
    let env = field(tests, "env").unwrap_or_default();
    assert!(env.contains("RUST_MIN_STACK") && env.contains("67108864"), "a test thread at opt-level 0 needs the stack that the gate gives it (RUST_MIN_STACK 67108864): {env}");
}
