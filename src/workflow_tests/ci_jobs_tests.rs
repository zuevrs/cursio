//! Two mends of the CI workflow that stood between a run and its verdict (b3698, b2016): the Tests step of the Linux job, and the dependency check
//! on our own Mac. They are read as text, like the rest of this module; `release/runner/test_deny_check.sh` runs the script of the second one
//! with a stand-in cargo, by hand like the other tests of `release/runner/`. A third test holds the step that tells the two jobs that compile whether
//! the crate is cut into packages.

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

/// The crate may be cut into packages (a `core/Cargo.toml` in the checkout). A bare `cargo clippy --all-targets` or `cargo test` at the top then covers the app
/// alone, and the rest would go unchecked without a word. So each of the two jobs that compile has ONE step, `The crate`, that asks once and sets `ALL_PACKAGES`
/// (`--workspace`, or nothing) for the commands after it; the Linux job sets `FAST_PACKAGES` too, the opt-level 0 of the other packages for its tests. The step
/// stands right after the guard, so the guard stays the first thing a job does on our own Mac. Every clippy and test command reads the names, unquoted because
/// each is a flag or nothing (a quoted empty one would be an empty argument to cargo); no other step asks for the layout, and no command names `--workspace` itself,
/// which would change the commands of the crate while it is one package. The dependency check reads the whole lock file and needs none of it.
#[test]
fn the_jobs_that_compile_ask_once_whether_the_crate_is_cut_and_every_command_follows_the_answer() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    for (job, commands, sets_fast) in [("linux", 3, true), ("macos", 2, false)] {
        let steps = the_job(&all, job).steps();
        let at = steps.iter().position(|step| field(step, "name").as_deref() == Some("The crate")).unwrap_or_else(|| panic!("the {job} job has a step called The crate"));
        assert_eq!(at, 2, "{job}: The crate stands after the checkout and the guard, and before every command that reads what it sets");
        let said = field(&steps[at], "run").expect("the step runs something");
        assert!(said.contains("[ -f core/Cargo.toml ]"), "{job}: the step asks whether core/Cargo.toml is in the checkout: {said}");
        assert!(said.contains("\"ALL_PACKAGES=--workspace\"") && said.contains("\"ALL_PACKAGES=\""), "{job}: the step sets ALL_PACKAGES to --workspace, or to nothing: {said}");
        assert_eq!(said.contains("FAST_PACKAGES="), sets_fast, "{job}: only the Linux job sets FAST_PACKAGES, because only its tests are built at opt-level 0: {said}");
        let mut readers = 0;
        for (number, step) in steps.iter().enumerate() {
            let Some(run) = field(step, "run") else { continue };
            if number != at {
                assert!(!run.contains("core/Cargo.toml") && !run.contains("--workspace"), "{job}: only the step The crate asks for the layout: {run}");
            }
            if run.contains("cargo clippy") || run.contains("cargo test") {
                readers += 1;
                assert!(number > at && run.contains(" $ALL_PACKAGES"), "{job}: this command does not cover every package when the crate is cut: {run}");
                assert!(!run.contains("\"$ALL_PACKAGES\"") && !run.contains("\"$FAST_PACKAGES\""), "{job}: the names are read unquoted, so that an empty one leaves no argument: {run}");
                if sets_fast && field(step, "name").as_deref() == Some("Tests") {
                    assert!(run.contains("--config profile.release.package.cursio.opt-level=0 $ALL_PACKAGES $FAST_PACKAGES"), "{job}: the tests build every package at opt-level 0: {run}");
                }
            }
        }
        assert_eq!(readers, commands, "{job}: {commands} commands run clippy or the tests there");
    }
    let dependencies = the_job(&all, "dependencies").steps();
    assert!(dependencies.iter().all(|step| field(step, "name").as_deref() != Some("The crate")), "the dependency check reads the whole lock file and asks nothing of the layout");
}

/// b4637. The compile of the crate's test target holds one rustc at 7.0 to 7.3 GB, and the runner of a private repository has 7 GB and a 3 GB swap: when both are gone the runner is shut down
/// ("lost communication") and the job has no log, so about half of its runs ended without a word. The Tests step runs its command through `release/runner/memwatch.sh`, which writes a heartbeat of the
/// memory and, when what is left is under 250 MB of memory and under 600 MB of swap, kills the rustc under the command, so that the step fails with its log. `release/runner/test_memwatch.sh` proves what the
/// script does; this holds the step to the script and the script to the numbers of the retest.
#[test]
fn the_linux_tests_run_through_the_memory_watch_that_stops_the_compiler_before_the_runner_is_shut_down() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let steps = the_job(&all, "linux").steps();
    let tests = steps.iter().find(|step| field(step, "name").as_deref() == Some("Tests")).expect("the Linux job has a step called Tests");
    let run = field(tests, "run").expect("the Tests step runs something");
    assert!(
        run.starts_with("bash release/runner/memwatch.sh bash release/runner/retest_alone.sh cargo test"),
        "the tests go through the watch, which hands them to the rule that runs a failed test again alone: {run}"
    );

    let script = read("release/runner/memwatch.sh");
    let code: Vec<&str> = script.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    for number in ["MEMWATCH_BEAT:-2", "MEMWATCH_AVAILABLE_MB:-250", "MEMWATCH_SWAP_MB:-600", "MEMWATCH_MEMINFO:-/proc/meminfo", "MEMWATCH_COMPILER:-rustc"] {
        assert!(code.iter().any(|line| line.contains(number)), "the watch keeps the numbers of the retest ({number}): {code:?}");
    }
    assert!(code.iter().any(|line| line.contains("kill -KILL")), "the watch stops the compiler: {code:?}");
    // It stops what runs under the command and nothing else: the process is found by its parent, and no name is killed over the whole computer.
    assert!(code.iter().any(|line| line.contains("pgrep -P")), "the compiler is looked for under the command: {code:?}");
    assert!(!code.iter().any(|line| line.contains("pkill") || line.contains("killall")), "no process is killed by its name over the whole computer: {code:?}");
}
