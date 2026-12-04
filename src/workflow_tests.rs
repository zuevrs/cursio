//! The shape of the two workflows now that a job may run on our own Mac (fix147). The runner of every job is chosen by a repository
//! variable; a job that can reach our Mac never runs for a fork; the first thing such a job does, after the checkout that brings the
//! script, is wait for the quiet window; and the scripts that set the runner up are scripts that at least parse.
//!
//! A job on a self-hosted runner runs the code of whoever can push to the repository, so a line of these files that moves any of this is
//! a new fact for the owner to look at, not a quiet edit (`release/RUNNER.md` says why, and what to do before the repository is public).
//! The files are read as text, with the few patterns that matter: no YAML crate is a dependency and the shape of the files is simple
//! enough that a line reader is the whole parser. `outbound_tests::release` pins the other half (the actions, the token, the secrets).

use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;

// Two mends of the Linux job and the dependency check, in a file of their own (b3698, b2016).
mod ci_jobs_tests;

fn root() -> PathBuf {
    crate::testkit::tree::root().to_path_buf()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|why| panic!("{rel} was not read: {why}"))
}

/// Every workflow file as (path from the root, text), in the order of the names.
fn workflows() -> Vec<(String, String)> {
    let dir = root().join(".github/workflows");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|why| panic!("{} was not read: {why}", dir.display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| matches!(path.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")))
        .map(|path| {
            let rel = format!(".github/workflows/{}", path.file_name().unwrap().to_string_lossy());
            let text = read(&rel);
            (rel, text)
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no workflow files");
    out
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The fork guard of `release/RUNNER.md`: a pull request from a fork never reaches our own machine.
const FORK_GUARD: &str = "github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository";

/// A job: its id and its lines (a line that is only a comment and a blank line taken out), from the one after `  id:` to the next job.
struct Job {
    id: String,
    lines: Vec<String>,
}

fn jobs(text: &str) -> Vec<Job> {
    let mut out: Vec<Job> = Vec::new();
    let mut in_jobs = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if indent(line) == 0 {
            in_jobs = line.trim_end() == "jobs:";
            continue;
        }
        if !in_jobs {
            continue;
        }
        if indent(line) == 2 && line.trim_end().ends_with(':') {
            out.push(Job { id: line.trim().trim_end_matches(':').to_string(), lines: Vec::new() });
        } else if let Some(job) = out.last_mut() {
            job.lines.push(line.to_string());
        }
    }
    out
}

/// A value without the words of a block scalar's first line, and without a comment after it.
fn clean(value: &str) -> String {
    let value = value.split(" #").next().unwrap_or("").trim();
    let value = ["|-", ">-", "|", ">"].iter().fold(value, |left, mark| if left == *mark { "" } else { left });
    value.to_string()
}

impl Job {
    /// The value of a key of the job itself (four spaces in), joined over the deeper lines that continue it.
    fn key(&self, key: &str) -> Option<String> {
        let head = format!("    {key}:");
        let at = self.lines.iter().position(|line| line.starts_with(&head))?;
        let mut value = clean(&self.lines[at][head.len()..]);
        for line in &self.lines[at + 1..] {
            if indent(line) <= 4 {
                break;
            }
            if !value.is_empty() {
                value.push(' ');
            }
            value.push_str(line.trim());
        }
        Some(value)
    }

    /// The steps: each is the lines from its `- ` (six spaces in) to the line before the next step.
    fn steps(&self) -> Vec<Vec<String>> {
        let Some(at) = self.lines.iter().position(|line| line.trim_end() == "    steps:") else { return Vec::new() };
        let mut out: Vec<Vec<String>> = Vec::new();
        for line in &self.lines[at + 1..] {
            if indent(line) <= 4 {
                break;
            }
            if indent(line) == 6 && line.trim_start().starts_with("- ") {
                out.push(Vec::new());
            }
            if let Some(step) = out.last_mut() {
                step.push(line.to_string());
            }
        }
        out
    }
}

/// The value of a key of a step, joined over the deeper lines that continue it. The keys of a step stand eight spaces in, the first of
/// them on the dash line (six spaces and `- `).
fn field(step: &[String], key: &str) -> Option<String> {
    let head = format!("{key}:");
    for (at, line) in step.iter().enumerate() {
        let (key_indent, text) = match line.trim_start().strip_prefix("- ") {
            Some(rest) if indent(line) == 6 => (8, rest),
            _ => (indent(line), line.trim_start()),
        };
        let Some(rest) = text.strip_prefix(&head).filter(|_| key_indent == 8) else { continue };
        let mut value = clean(rest);
        for deeper in &step[at + 1..] {
            if indent(deeper) <= 8 {
                break;
            }
            if !value.is_empty() {
                value.push(' ');
            }
            value.push_str(deeper.trim());
        }
        return Some(value);
    }
    None
}

fn uses(step: &[String], action: &str) -> bool {
    field(step, "uses").is_some_and(|value| value.starts_with(action))
}

/// The label that a switch falls back to, when `value` is `${{ fromJSON(vars.NAME || '["label"]') }}` and NAME is one of `names`
/// (`CI_RUNS_ON_MAC` or `CI_RUNS_ON` for every job that may run on our Mac; `CI_WINDOWS_RUNS_ON` for the one on a Windows machine).
fn switch_label(value: &str, names: &[&str]) -> Option<String> {
    let rest = value.strip_prefix("${{ fromJSON(vars.")?;
    let rest = names.iter().find_map(|name| rest.strip_prefix(name))?;
    let label = rest.strip_prefix(" || '[\"")?.strip_suffix("\"]') }}")?;
    Some(label.to_string())
}

/// What each job fell back to before the switch, and still does with no variable set: GitHub's own runners.
const HOSTED_LABELS: &[(&str, &str, &str)] = &[
    (".github/workflows/ci.yml", "linux", "ubuntu-24.04"),
    (".github/workflows/ci.yml", "macos", "macos-15"),
    (".github/workflows/ci.yml", "dependencies", "ubuntu-24.04"),
    (".github/workflows/release.yml", "dmg", "macos-15"),
    (".github/workflows/release.yml", "draft", "ubuntu-24.04"),
    // build114 (windows.yml): the compile check runs where ci.yml's linux job runs; the native job is for a Windows machine.
    (".github/workflows/windows.yml", "windows_check", "ubuntu-24.04"),
    (".github/workflows/windows.yml", "windows", "windows-2025"),
];

/// The one job that runs on a Windows machine and never on our Mac (build114): it reads its runner from CI_WINDOWS_RUNS_ON, so the
/// variable that sends every other job to the Mac mini does not send it there, and it does not run the Mac's lock script (`wait_quiet.sh`
/// is written for the Mac mini's /private/tmp and its marker). It is dormant until that variable names a machine. A job added to this list is a
/// new fact for the owner to look at, not a quiet edit.
const ON_A_WINDOWS_MACHINE: &[(&str, &str)] = &[(".github/workflows/windows.yml", "windows")];

/// The jobs that have no checkout and so no guard: the guard is a script of the repository. The draft release runs nothing but `gh`
/// and holds the one right to write (`outbound_tests::release` pins that it checks nothing out).
const NO_CHECKOUT: &[(&str, &str)] = &[(".github/workflows/release.yml", "draft")];

fn the_job<'a>(all: &'a [Job], id: &str) -> &'a Job {
    all.iter().find(|job| job.id == id).unwrap_or_else(|| panic!("no job `{id}`"))
}

#[test]
fn every_runs_on_goes_through_the_variable_and_falls_back_to_githubs_own_runner() {
    let mut seen = 0;
    for (path, text) in workflows() {
        for job in jobs(&text) {
            let value = job.key("runs-on").unwrap_or_else(|| panic!("{path}: job `{}` has no runs-on", job.id));
            // The job on a Windows machine reads CI_WINDOWS_RUNS_ON and no other job may; the others read CI_RUNS_ON.
            let names: &[&str] = if ON_A_WINDOWS_MACHINE.contains(&(path.as_str(), job.id.as_str())) { &["CI_WINDOWS_RUNS_ON"] } else { &["CI_RUNS_ON_MAC", "CI_RUNS_ON"] };
            let label = switch_label(&value, names).unwrap_or_else(|| {
                panic!("{path}: job `{}` runs-on is `{value}`; it is to be `${{{{ fromJSON(vars.CI_RUNS_ON || '[\"label\"]') }}}}` so that a variable can send it to our own machine (the job of ON_A_WINDOWS_MACHINE reads `vars.CI_WINDOWS_RUNS_ON` instead)", job.id)
            });
            let want = HOSTED_LABELS
                .iter()
                .find(|(file, id, _)| *file == path && *id == job.id)
                .unwrap_or_else(|| panic!("{path}: job `{}` is new: add it to HOSTED_LABELS with the runner it falls back to", job.id));
            assert_eq!(label, want.2, "{path}: job `{}` falls back to `{label}`: with no variable set it must behave as it did", job.id);
            seen += 1;
        }
    }
    assert_eq!(seen, HOSTED_LABELS.len(), "a job of HOSTED_LABELS is gone, or one was not read");
}

#[test]
fn no_workflow_uses_pull_request_target() {
    // That event runs the BASE branch's file with the base repository's token and secrets for a stranger's pull request: on a runner that
    // is ours it would hand the Mac to whoever opens one. Comment lines may say the word; no other line may.
    for (path, text) in workflows() {
        let at = text.lines().position(|line| !line.trim_start().starts_with('#') && line.contains("pull_request_target"));
        assert!(at.is_none(), "{path} line {}: pull_request_target is not used (release/RUNNER.md says why)", at.unwrap_or(0) + 1);
    }
}

/// An action that is not ours (`./` is) is named by the commit that was read, with the version beside it as a comment, never by a tag or a
/// branch: a maintainer's account can move a tag after the audit, and a job on our own Mac or the one that signs would run what it was moved
/// to (b558, his form `old_security`). Dependabot reads the comment to name the version it proposes when an advisory makes it open a pull request for a
/// pin (its version updates are off, `.github/dependabot.yml`).
#[test]
fn every_action_that_is_not_ours_is_named_by_a_commit_with_its_version_beside_it() {
    let mut seen = 0;
    for (path, text) in workflows() {
        for (at, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            let Some(rest) = trimmed.strip_prefix("- uses:").or_else(|| trimmed.strip_prefix("uses:")) else { continue };
            seen += 1;
            let (value, comment) = rest.split_once(" #").map(|(value, comment)| (value.trim(), comment.trim())).unwrap_or((rest.trim(), ""));
            if value.starts_with("./") {
                continue;
            }
            let number = at + 1;
            let (name, pin) = value.split_once('@').unwrap_or_else(|| panic!("{path}:{number}: `{value}` has no ref"));
            assert!(
                pin.len() == 40 && pin.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
                "{path}:{number}: `{name}@{pin}` is a tag or a branch; name the commit (40 lowercase hex digits, read with `gh api repos/{name}/commits/{pin}`) and put the version after it as `# v1.2.3`"
            );
            assert!(
                comment.strip_prefix('v').and_then(|rest| rest.chars().next()).is_some_and(|first| first.is_ascii_digit()),
                "{path}:{number}: `{name}` is pinned with no version beside it (`# v1.2.3`): `{comment}`"
            );
        }
    }
    assert!(seen >= 20, "the reader found {seen} `uses:` lines of the workflows; there were twenty when the actions were pinned");
}

/// The events under `on:` (block form only: a file that writes them in another form is not understood by this reader, and says so).
fn events(path: &str, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if indent(line) == 0 {
            assert!(!line.starts_with("on:") || line.trim_end() == "on:", "{path}: `on:` is written in a form this reader does not know; use the block form");
            inside = line.trim_end() == "on:";
            continue;
        }
        if inside && indent(line) == 2 {
            out.push(line.trim().trim_end_matches(':').to_string());
        }
    }
    assert!(!out.is_empty(), "{path}: no events under on:");
    out
}

#[test]
fn a_job_that_can_run_for_a_pull_request_has_the_fork_guard() {
    let mut checked = 0;
    for (path, text) in workflows() {
        if !events(&path, &text).iter().any(|event| event == "pull_request") {
            continue;
        }
        for job in jobs(&text) {
            let condition = job.key("if").unwrap_or_default();
            assert!(
                condition.contains(FORK_GUARD),
                "{path}: job `{}` can run for a pull request and has no fork guard; its `if:` is `{condition}` and must hold `{FORK_GUARD}`",
                job.id
            );
            checked += 1;
        }
    }
    assert!(checked >= 5, "the two workflows have a pull_request trigger and five jobs; only {checked} were read");
}

#[test]
fn permissions_stand_at_the_top_and_only_the_draft_may_write() {
    for (path, text) in workflows() {
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#')).collect();
        let at = lines.iter().position(|line| line.trim_end() == "permissions:");
        let at = at.unwrap_or_else(|| panic!("{path}: no `permissions:` at the top of the file"));
        assert_eq!(lines[at + 1].trim_end(), "  contents: read", "{path}: the permissions at the top are `contents: read`");
        for job in jobs(&text) {
            if job.lines.iter().any(|line| line.trim_end() == "    permissions:") {
                assert_eq!((path.as_str(), job.id.as_str()), (".github/workflows/release.yml", "draft"), "{path}: job `{}` asks for permissions of its own", job.id);
                let at = job.lines.iter().position(|line| line.trim_end() == "    permissions:").unwrap();
                assert_eq!(job.lines[at + 1].trim_end(), "      contents: write", "the draft's one extra right is contents: write, and it says nothing else");
            }
        }
    }
}

#[test]
fn nothing_that_runs_on_our_mac_reads_a_secret() {
    // ci.yml holds no secret at all. In release.yml the six optional signing secrets are named only in the job that builds, and the switch
    // turns signing off for it whenever the variable names a runner (a job's own `env` cannot ask `runner.environment`, so it asks the
    // variable, which also holds for a self-hosted label that does not say `self-hosted`): a run on the Mac never signs and uses no key.
    assert!(!read(".github/workflows/ci.yml").contains("secrets."), "ci.yml names no secret");
    let release = read(".github/workflows/release.yml");
    let all = jobs(&release);
    let draft = the_job(&all, "draft");
    assert!(!draft.lines.iter().any(|line| line.contains("secrets.")), "the draft job reads no secret: it has the run's own token");
    let dmg = the_job(&all, "dmg");
    let sign = dmg.lines.iter().find(|line| line.trim_start().starts_with("SIGN:")).expect("the dmg job has the SIGN switch");
    assert!(sign.contains("vars.CI_RUNS_ON == ''"), "SIGN is false whenever the switch names a runner of ours: {sign}");
    assert!(sign.contains("github.event_name != 'pull_request'"), "SIGN is false for a pull request: {sign}");
}

#[test]
fn every_job_that_checks_out_starts_with_the_quiet_guard_and_lets_go_at_the_end() {
    for (path, text) in workflows() {
        for job in jobs(&text) {
            let steps = job.steps();
            let at = steps.iter().position(|step| uses(step, "actions/checkout@"));
            let Some(at) = at else {
                assert!(NO_CHECKOUT.contains(&(path.as_str(), job.id.as_str())), "{path}: job `{}` has no checkout, so no guard; name it in NO_CHECKOUT after a look", job.id);
                assert!(!steps.iter().flatten().any(|line| line.contains("wait_quiet")), "{path}: job `{}` has no checkout and cannot run the guard", job.id);
                continue;
            };
            assert_eq!(at, 0, "{path}: job `{}`: the checkout is the first step (the guard is a file of the repository)", job.id);
            if ON_A_WINDOWS_MACHINE.contains(&(path.as_str(), job.id.as_str())) {
                // It never reaches our Mac (its runner is CI_WINDOWS_RUNS_ON, pinned above), so there is no quiet window to wait for and no lock to
                // let go; the script that does both is the Mac mini's and must not be among its steps.
                assert!(!steps.iter().flatten().any(|line| line.contains("wait_quiet")), "{path}: job `{}` runs on a Windows machine and cannot run the Mac's lock script", job.id);
                continue;
            }
            let guard = steps.get(1).unwrap_or_else(|| panic!("{path}: job `{}` has no step after the checkout", job.id));
            assert_eq!(field(guard, "run").as_deref(), Some("bash release/runner/wait_quiet.sh"), "{path}: job `{}`: the step after the checkout waits for the quiet mini", job.id);
            assert_eq!(field(guard, "if").as_deref(), Some("runner.environment == 'self-hosted'"), "{path}: job `{}`: the guard is for our own runner only", job.id);
            let last = steps.last().unwrap();
            assert_eq!(field(last, "run").as_deref(), Some("bash release/runner/wait_quiet.sh release"), "{path}: job `{}`: the last step lets the lock go", job.id);
            assert_eq!(field(last, "if").as_deref(), Some("always() && runner.environment == 'self-hosted'"), "{path}: job `{}`: the lock is let go also when the job fails or is cancelled", job.id);
        }
    }
}

#[test]
fn what_is_for_githubs_image_stays_off_our_own_runner() {
    let mut caches = 0;
    let mut toolchains = 0;
    for (path, text) in workflows() {
        for job in jobs(&text) {
            for step in job.steps() {
                if uses(&step, "dtolnay/rust-toolchain@") {
                    toolchains += 1;
                    assert_eq!(field(&step, "if").as_deref(), Some("runner.environment == 'github-hosted'"), "{path}: job `{}`: the toolchain action reinstalls the compiler of the machine it runs on with the minimal profile, which took clippy out of the Mac mini's own toolchain under its other jobs (2026-10-30 16:50); our own Mac keeps its toolchain", job.id);
                }
                if uses(&step, "Swatinem/rust-cache@") {
                    caches += 1;
                    assert_eq!(field(&step, "if").as_deref(), Some("runner.environment == 'github-hosted'"), "{path}: job `{}`: the cache action is for GitHub's runners (the Mac mini has mbx's own cache)", job.id);
                }
                if uses(&step, "EmbarkStudios/cargo-deny-action@") {
                    assert_eq!(field(&step, "if").as_deref(), Some("runner.environment == 'github-hosted'"), "{path}: job `{}`: that action is a container; it cannot run on a Mac", job.id);
                }
            }
        }
    }
    assert_eq!(caches, 5, "the cache action is used by the linux, macos and dmg jobs and by windows_check and windows of windows.yml (build114), and by no other");
    assert_eq!(toolchains, 5, "the toolchain action is used by the linux, macos and dmg jobs and by windows_check and windows of windows.yml (build114), and by no other");
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let dependencies = the_job(&all, "dependencies");
    let installs = dependencies.steps().into_iter().find(|step| step.iter().any(|line| line.contains("cargo install --locked cargo-deny")));
    let installs = installs.expect("the dependencies job installs cargo-deny on our own machine");
    assert_eq!(field(&installs, "if").as_deref(), Some("runner.environment == 'self-hosted'"), "installing cargo-deny is for our own runner");
}

#[test]
fn the_linux_job_also_checks_the_linux_target_on_our_mac() {
    // What `par gate --full --only h` does for the Linux cross clippy; GitHub's Linux runner builds that target natively and needs neither line.
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let linux = the_job(&all, "linux").steps();
    let at_add = linux.iter().position(|step| step.iter().any(|line| line.contains("rustup target add x86_64-unknown-linux-gnu"))).expect("a step adds the Linux target");
    let at_clippy = linux.iter().position(|step| step.iter().any(|line| line.contains("--target x86_64-unknown-linux-gnu"))).expect("a step runs clippy for the Linux target");
    assert!(at_add < at_clippy, "the target is added before it is checked");
    for at in [at_add, at_clippy] {
        assert_eq!(field(&linux[at], "if").as_deref(), Some("runner.environment == 'self-hosted'"), "the Linux target is checked on our own machine only");
    }
    let line = field(&linux[at_clippy], "run").unwrap();
    // MENDED to the new fact, not loosened: when the crate is cut into packages the gate's own command names every package, so the command now ends in the name
    // `$ALL_PACKAGES` that the step `The crate` sets (`--workspace` then, nothing while the crate is one package: the command as it was).
    assert_eq!(line, "cargo clippy --locked --release --no-default-features --target x86_64-unknown-linux-gnu --all-targets $ALL_PACKAGES -- -D warnings", "the same command as the gate's");
}

#[test]
fn the_macos_job_runs_in_every_run_when_the_switch_is_set() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    let condition = the_job(&all, "macos").key("if").expect("the macos job has an `if:`");
    assert!(condition.contains("vars.CI_RUNS_ON != ''"), "with the variable set the macOS job is not held back by the cost reason: {condition}");
    for old in ["workflow_dispatch", "schedule", "refs/tags/v"] {
        assert!(condition.contains(old), "with no variable it still runs for `{old}` as before: {condition}");
    }
    // The NEW fact (fix309): a push to main starts no run by itself. A run takes one to two hours on the one runner and a landing comes about every
    // hour, so a run for each landing never gave a tip its verdict; a run of main is begun through workflow_dispatch once the tip has been quiet for
    // 45 minutes. This pin used to ask only for a `push` and a `pull_request` (the `push` then had `branches: [main]`); it now says what is left:
    // the `push` is a version tag and nothing else, and the dispatch, the pull request and the weekly cron are what else begin a run.
    let on = events(".github/workflows/ci.yml", &ci);
    for event in ["push", "pull_request", "workflow_dispatch", "schedule"] {
        assert!(on.iter().any(|name| name == event), "ci.yml starts on `{event}`: {on:?}");
    }
    let push: Vec<String> = ci
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .skip_while(|line| line.trim_end() != "  push:")
        .skip(1)
        .take_while(|line| indent(line) > 2)
        .map(|line| line.trim().to_string())
        .collect();
    assert_eq!(push, [r#"tags: ["v*"]"#], "the `push` of ci.yml is a version tag alone: a branch under it makes every landing on main start a run again");
}

/// The lines under a key of a workflow file, as they stand (`head` is the key's own line, its indentation and colon included), with the
/// comment lines and the blank lines left out.
fn under<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    let depth = indent(head);
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .skip_while(|line| line.trim_end() != head)
        .skip(1)
        .take_while(|line| indent(line) > depth)
        .collect()
}

#[test]
fn a_newer_push_cancels_a_pull_requests_run_and_never_a_run_of_main() {
    // One group for each workflow and ref, so that the next push to a pull request (its ref is `refs/pull/N/merge`) replaces that pull request's
    // run, and `cancel-in-progress` is true for a pull request and for no other event. A run of main takes most of an hour on the one runner:
    // cancelling one that had begun for a newer tip left no tip with a verdict. A run that has begun finishes, and the one that is still
    // waiting is replaced by a newer one.
    let ci = read(".github/workflows/ci.yml");
    let block: Vec<&str> = under(&ci, "concurrency:").into_iter().map(str::trim).collect();
    assert_eq!(
        block,
        ["group: ci-${{ github.workflow }}-${{ github.ref }}", "cancel-in-progress: ${{ github.event_name == 'pull_request' }}"],
        "the concurrency of ci.yml is one group for each ref, cancelled by a newer push for a pull request alone: a run of main that has begun is never cancelled"
    );
}

#[test]
fn the_macos_job_comes_after_the_short_jobs_and_a_dispatch_has_it_only_when_asked() {
    let ci = read(".github/workflows/ci.yml");
    let all = jobs(&ci);
    // After the two short jobs and no other: Linux and the dependencies take minutes, macOS takes most of an hour or two on the one runner, so a
    // change that either of them refuses is told at once and never holds the Mac for the long job. The short jobs need nothing (they start at
    // once) and no job waits for macOS (a cycle is a file that GitHub refuses to read).
    let needs = the_job(&all, "macos").key("needs").expect("the macos job has `needs:`");
    let mut named: Vec<&str> = needs.trim_start_matches('[').trim_end_matches(']').split(',').map(str::trim).collect();
    named.sort();
    assert_eq!(named, ["dependencies", "linux"], "the macOS job waits for the two short jobs and for no other: `{needs}`");
    for short in ["linux", "dependencies"] {
        assert!(the_job(&all, short).key("needs").is_none(), "`{short}` is a short job: it needs nothing, so that it starts at once and macOS can wait for it");
    }
    // The box of a run begun by hand: the input `macos`, a boolean that is not ticked unless the person ticks it (or says `-f macos=true`).
    let dispatch = under(&ci, "  workflow_dispatch:");
    let at = dispatch.iter().position(|line| line.trim_end() == "      macos:").expect("workflow_dispatch has the input `macos`");
    let own: Vec<&str> = dispatch[at + 1..].iter().take_while(|line| indent(line) > 6).map(|line| line.trim()).collect();
    assert!(own.contains(&"type: boolean") && own.contains(&"default: false"), "the input `macos` is a boolean that is false unless it is given: {own:?}");
    // And the job reads it: on our own runner (CI_RUNS_ON set) a run begun by hand has the job only with the box ticked; a pull request, a tag and the
    // weekly cron are not workflow_dispatch and never read the box, and with no variable a run begun by hand has the job as it did.
    let condition = the_job(&all, "macos").key("if").expect("the macos job has an `if:`");
    let gate = "(vars.CI_RUNS_ON == '' || github.event_name != 'workflow_dispatch' || inputs.macos)";
    assert!(condition.contains(gate), "the macOS job reads the box of a run begun by hand, on our own runner only; its `if:` must hold `{gate}`: {condition}");
}

/// The scripts of `release/runner/`, by name.
#[cfg(unix)]
fn runner_scripts() -> Vec<PathBuf> {
    let dir = root().join("release/runner");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|why| panic!("{} was not read: {why}", dir.display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("sh"))
        .collect();
    out.sort();
    out
}

#[cfg(unix)]
#[test]
fn every_script_of_the_runner_parses_and_passes_shellcheck_when_it_is_installed() {
    let scripts = runner_scripts();
    let names: Vec<String> = scripts.iter().map(|path| path.file_name().unwrap().to_string_lossy().to_string()).collect();
    for need in ["runner_mini.sh", "wait_quiet.sh", "test_runner_mini.sh", "test_wait_quiet.sh"] {
        assert!(names.iter().any(|name| name == need), "release/runner/{need} is missing; there are {names:?}");
    }
    for script in &scripts {
        let out = Command::new("bash").arg("-n").arg(script).output().expect("bash is installed");
        assert!(out.status.success(), "bash -n {}:\n{}", script.display(), String::from_utf8_lossy(&out.stderr));
    }
    // shellcheck is not a dependency: where the machine has it the scripts are held to it (warnings and errors; its notes about style are
    // advice, not a fault), where it has not they are held to bash -n.
    let have = Command::new("shellcheck").arg("--version").output().is_ok_and(|out| out.status.success());
    if !have {
        eprintln!("shellcheck is not installed here: the scripts of release/runner/ were only parsed");
        return;
    }
    for script in &scripts {
        let dir = script.parent().unwrap();
        let out = Command::new("shellcheck").args(["-x", "--shell=bash", "--severity=warning"]).arg(script).current_dir(dir).output().expect("shellcheck was just found");
        assert!(out.status.success(), "shellcheck {}:\n{}", script.display(), String::from_utf8_lossy(&out.stdout));
    }
}

#[test]
fn the_runner_tool_pins_what_it_downloads_in_its_first_lines() {
    let tool = read("release/runner/runner_mini.sh");
    let head: Vec<&str> = tool.lines().take(40).collect();
    let version = head.iter().find_map(|line| line.strip_prefix("RUNNER_VERSION=")).expect("RUNNER_VERSION is among the first lines");
    let version = version.trim_matches('"');
    assert!(version.split('.').count() == 3 && version.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit())), "a version like 2.338.2: {version}");
    let sum = head.iter().find_map(|line| line.strip_prefix("RUNNER_SHA256=")).expect("RUNNER_SHA256 is among the first lines");
    let sum = sum.trim_matches('"');
    assert!(sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "a sha-256 in lower case hex: {sum}");
    assert!(tool.contains("osx-arm64"), "the download is the one for Apple silicon");
}

#[test]
fn the_release_page_and_the_runner_page_say_the_same_about_where_the_dmg_is_built() {
    let release = read("docs/RELEASE.md");
    let runner = read("release/RUNNER.md");
    for (name, page) in [("docs/RELEASE.md", &release), ("release/RUNNER.md", &runner)] {
        for needle in ["Mac mini", "CI_RUNS_ON", "unsigned", "SHA256SUMS", "never signs"] {
            assert!(page.contains(needle), "{name} does not say `{needle}`");
        }
    }
    assert!(release.contains("release/RUNNER.md"), "the release page points to the runner page");
    // What the owner does to publish is his, and the same on both pages: untick pre-release, tick latest.
    for (name, page) in [("docs/RELEASE.md", &release), ("release/RUNNER.md", &runner)] {
        assert!(page.contains("Set as a pre-release") && page.contains("Set as the latest release"), "{name} names the two boxes of the publish step");
    }
    for needle in ["runner_mini.sh remove", "Require approval for all outside collaborators", "B8"] {
        assert!(runner.contains(needle), "release/RUNNER.md does not say `{needle}`");
    }
}
