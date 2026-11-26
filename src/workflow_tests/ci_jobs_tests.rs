//! Two mends of the CI workflow that stood between a run and its verdict (b3698, b2016): the Tests step of the Linux job, and the dependency check
//! on our own Mac. They are read as text, like the rest of this module; `release/runner/test_deny_check.sh` runs the script of the second one
//! with a stand-in cargo, by hand like the other tests of `release/runner/`.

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

/// b2016. The check that comes after the fetch of the advisory database fetches it AGAIN by itself, so a route that dropped for the last try failed the job
/// all the same (run 43748063933). The step hands the fetching to `release/runner/deny_check.sh`, which fetches in a loop and then judges OFFLINE on what is
/// on the disk; a new advisory still fails the job, because nothing there hides the status of the check.
#[test]
fn the_dependency_check_on_our_mac_fetches_in_a_loop_and_then_judges_offline() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let steps = the_job(&all, "dependencies").steps();
    let step = steps.iter().find(|step| step.iter().any(|line| line.contains("cargo install --locked cargo-deny"))).expect("the dependencies job installs cargo-deny on our own machine");
    let run = field(step, "run").expect("the step runs something");
    assert!(run.ends_with("bash release/runner/deny_check.sh"), "the step ends with the script, so that the status of the script is the step's: {run}");
    assert!(!run.contains("deny fetch") && !run.contains("--all-features"), "the loop and the check are the script's, and not a second copy in the step: {run}");

    let script = read("release/runner/deny_check.sh");
    let code: Vec<&str> = script.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    assert!(code.contains(&"if cargo fetch --locked && cargo deny fetch; then"), "each try fetches the crates, then the advisory database: {code:?}");
    assert!(code.contains(&"cargo deny --offline --all-features check"), "the check is offline, with every feature as the action runs it: {code:?}");
    assert!(code.iter().any(|line| line.starts_with("echo \"::warning::") && line.contains("could not be fetched")), "when every try failed it says so in a warning: {code:?}");
    // A cargo-deny that does not know --offline is run the way it always was, and the log says so.
    assert!(code.contains(&"cargo deny --all-features check") && code.iter().any(|line| line.contains("does not know --offline")), "{code:?}");
    for line in code.iter().filter(|line| line.contains("cargo deny") && line.ends_with("check")) {
        assert!(!line.contains("||") && !line.contains('&'), "a new advisory must still fail the job: the status of the check is the script's: {line}");
    }
    assert_eq!(code.last(), Some(&"fi"), "the check is the last thing the script does, so its status is the script's");
    assert!(!code.iter().any(|line| line.starts_with("exit 0") || line.contains("|| true")), "nothing in the script turns a failed check into a good job: {code:?}");
}
