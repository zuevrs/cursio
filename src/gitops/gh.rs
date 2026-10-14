//! GitHub through `gh`, the GitHub CLI that the person has signed in with: the pull request of the branch they are on,
//! what its checks say, and a new pull request. What `gh` prints as JSON (`--json`) is the interface, and it is read by
//! plain functions over what it printed (`parse_pr`), so that every shape of it is tested with no network.
//!
//! `gh` that is missing, `gh` that is not signed in, and a folder that has no GitHub remote are three different errors,
//! each in words that say what to do. Merging is not here: a pull request is made and watched from the card, and
//! merged where the person decides to.

use super::{Error, Ran, run, trouble};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long `gh` has to say what a pull request is, and to make one.
const VIEW: Duration = Duration::from_secs(30);
const CREATE: Duration = Duration::from_secs(60);

/// What is asked of `gh pr view`.
const FIELDS: &str = "number,state,url,title,isDraft,mergeable,reviewDecision,statusCheckRollup,headRefName,baseRefName";

// ---- finding gh --------------------------------------------------------------------

/// A program by its name: the first of the folders of `path` (a list as a PATH is) that has it, and then of `more`.
/// What is first on the path is the one that is run, as for the person's own shell.
pub fn find_program(name: &str, path: &str, more: &[String]) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .chain(more.iter().map(String::as_str))
        .map(|dir| Path::new(dir).join(name))
        .find(|candidate| candidate.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0))
}

/// The places a window that was started from the Dock, with the bare path of one, still finds such tools in.
fn usual_places() -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]
        .iter()
        .map(|dir| dir.to_string())
        .chain([format!("{home}/.local/bin"), format!("{home}/.nix-profile/bin")])
        .collect()
}

/// The `gh` to run: the one first on the path.
pub fn program() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(chosen) = super::tests::gh() {
        return chosen;
    }
    find_program("gh", &std::env::var("PATH").unwrap_or_default(), &usual_places())
}

/// What `gh` needs of the world: no spinner and no news of updates on a pipe, and the places that `git` is in, which it
/// runs itself.
fn world() -> Vec<(&'static str, String)> {
    let path = std::env::var("PATH").unwrap_or_default();
    let all: Vec<String> = path.split(':').filter(|dir| !dir.is_empty()).map(str::to_string).chain(usual_places()).collect();
    vec![("GH_NO_UPDATE_NOTIFIER", "1".into()), ("GH_SPINNER_DISABLED", "1".into()), ("PATH", all.join(":"))]
}

pub(super) fn gh(root: &Path, args: &[&str], input: Option<&[u8]>, patience: Duration) -> Result<Ran, Error> {
    if !root.is_dir() {
        return Err(Error::NotARepo);
    }
    let program = program().ok_or(Error::GhMissing)?;
    let world = world();
    let envs: Vec<(&str, &str)> = world.iter().map(|(key, value)| (*key, value.as_str())).collect();
    run(&program, root, args, &envs, input, patience).map_err(|problem| trouble(problem, patience, Error::GhMissing))
}

/// Why `gh` failed, from what it said. The order matters: the words that say there is no GitHub remote also tell to run
/// `gh auth login`.
pub(crate) fn failure(ran: &Ran) -> Error {
    let said = ran.said();
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    let output = || said.clone();
    if has(&["none of the git remotes", "no git remotes found", "known github host"]) {
        Error::NoGithubRemote
    } else if has(&["not a git repository"]) {
        Error::NotARepo
    } else if ran.code == Some(4)
        || has(&["gh auth login", "not logged in", "http 401", "bad credentials", "authentication required"])
    {
        Error::GhNotSignedIn
    } else if has(&["error connecting to", "could not resolve host", "no such host", "network is unreachable", "i/o timeout"]) {
        Error::Offline { output: output() }
    } else {
        Error::GhFailed { code: ran.code, output: said }
    }
}

// ---- what a pull request is --------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

/// Whether GitHub says the pull request can be merged as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mergeable {
    Yes,
    Conflicting,
    /// GitHub has not worked it out yet.
    Unknown,
}

/// What the reviewers have decided, where the branch asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Approved,
    ChangesRequested,
    Required,
}

/// How one check stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Passed,
    Failed,
    /// Not done: waiting for a runner, or running.
    Pending,
    /// Left out, or said nothing either way: it does not hold the pull request back.
    Skipped,
    Cancelled,
    /// Something GitHub says that this does not know.
    Unknown,
}

/// A check of a pull request: a run of a workflow's job, or a status that a service reported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    /// The workflow it is of, for a run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// Where to read what it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// All the checks of a pull request in a word: they have passed, some have failed (how many), some are not done (how
/// many), there are none, or it is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "count", rename_all = "snake_case")]
pub enum Summary {
    Passing,
    Failing(usize),
    Pending(usize),
    None,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checks {
    pub summary: Summary,
    pub items: Vec<Check>,
}

impl Checks {
    /// What is known before anything has been asked, and of a branch that has no pull request.
    pub fn unknown() -> Checks {
        Checks { summary: Summary::Unknown, items: Vec::new() }
    }

    /// Made from the checks themselves: one that failed or was cancelled makes it failing, else one that is not done
    /// makes it pending, else there are none, or one that is not known makes it unknown, or all have passed.
    pub fn of(items: Vec<Check>) -> Checks {
        let count = |wanted: &[CheckState]| items.iter().filter(|check| wanted.contains(&check.state)).count();
        let failing = count(&[CheckState::Failed, CheckState::Cancelled]);
        let pending = count(&[CheckState::Pending]);
        let summary = if failing > 0 {
            Summary::Failing(failing)
        } else if pending > 0 {
            Summary::Pending(pending)
        } else if items.is_empty() {
            Summary::None
        } else if count(&[CheckState::Unknown]) > 0 {
            Summary::Unknown
        } else {
            Summary::Passing
        };
        Checks { summary, items }
    }

    pub fn is_pending(&self) -> bool {
        matches!(self.summary, Summary::Pending(_))
    }
}

/// A pull request, as far as the card shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pr {
    pub number: u64,
    pub state: PrState,
    pub url: String,
    pub title: String,
    pub draft: bool,
    pub mergeable: Mergeable,
    pub review: Option<Review>,
    /// The branch it is from, and the one it goes into.
    pub head: String,
    pub base: String,
    pub checks: Checks,
}

// ---- reading what gh printed -------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPr {
    number: u64,
    state: String,
    url: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    mergeable: Option<String>,
    #[serde(default)]
    review_decision: Option<String>,
    #[serde(default)]
    head_ref_name: Option<String>,
    #[serde(default)]
    base_ref_name: Option<String>,
    #[serde(default)]
    status_check_rollup: Option<Vec<RawCheck>>,
}

/// A check run has a name, a status and, once it is done, a conclusion; a status context that a service reported has a
/// context and a state.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawCheck {
    #[serde(rename = "__typename")]
    typename: Option<String>,
    name: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    details_url: Option<String>,
    workflow_name: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    context: Option<String>,
    state: Option<String>,
    target_url: Option<String>,
}

fn text(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").trim().to_string()
}

fn non_empty(value: &Option<String>) -> Option<String> {
    Some(text(value)).filter(|value| !value.is_empty())
}

/// How a check stands, from what `gh` says of it.
fn state_of(raw: &RawCheck) -> CheckState {
    let (state, status, conclusion) = (text(&raw.state).to_uppercase(), text(&raw.status).to_uppercase(), text(&raw.conclusion).to_uppercase());
    let context = raw.typename.as_deref() == Some("StatusContext") || (raw.typename.is_none() && raw.context.is_some());
    if context {
        return match state.as_str() {
            "SUCCESS" => CheckState::Passed,
            "FAILURE" | "ERROR" => CheckState::Failed,
            "PENDING" | "EXPECTED" => CheckState::Pending,
            _ => CheckState::Unknown,
        };
    }
    if !status.is_empty() && status != "COMPLETED" {
        // QUEUED, IN_PROGRESS, WAITING, PENDING, REQUESTED.
        return CheckState::Pending;
    }
    match conclusion.as_str() {
        "SUCCESS" => CheckState::Passed,
        "NEUTRAL" | "SKIPPED" => CheckState::Skipped,
        "FAILURE" | "TIMED_OUT" | "STARTUP_FAILURE" | "ACTION_REQUIRED" => CheckState::Failed,
        "CANCELLED" => CheckState::Cancelled,
        "STALE" => CheckState::Pending,
        _ => CheckState::Unknown,
    }
}

/// The checks that GitHub lists, one for each name of a workflow's job: a run that was done again is listed twice, and
/// the one that began last is the one that counts, so that a failure that was put right is not still a failure.
fn checks_of(raw: &[RawCheck]) -> Checks {
    let mut kept: Vec<(String, (String, String), Check)> = Vec::new();
    for item in raw {
        let name = non_empty(&item.name).or_else(|| non_empty(&item.context)).unwrap_or_else(|| "check".to_string());
        let workflow = non_empty(&item.workflow_name);
        let key = format!("{}\u{1f}{name}", workflow.as_deref().unwrap_or(""));
        let when = (text(&item.started_at), text(&item.completed_at));
        let check = Check {
            name,
            state: state_of(item),
            workflow,
            url: non_empty(&item.details_url).or_else(|| non_empty(&item.target_url)),
        };
        match kept.iter_mut().find(|(other, _, _)| *other == key) {
            Some(slot) if when >= slot.1 => *slot = (key, when, check),
            Some(_) => {}
            None => kept.push((key, when, check)),
        }
    }
    Checks::of(kept.into_iter().map(|(_, _, check)| check).collect())
}

/// What `gh pr view --json ...` printed, as a pull request.
pub fn parse_pr(printed: &str) -> Result<Pr, Error> {
    let raw: RawPr = serde_json::from_str(printed)
        .map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })?;
    let state = match raw.state.to_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::Open,
    };
    let mergeable = match text(&raw.mergeable).to_uppercase().as_str() {
        "MERGEABLE" => Mergeable::Yes,
        "CONFLICTING" => Mergeable::Conflicting,
        _ => Mergeable::Unknown,
    };
    let review = match text(&raw.review_decision).to_uppercase().as_str() {
        "APPROVED" => Some(Review::Approved),
        "CHANGES_REQUESTED" => Some(Review::ChangesRequested),
        "REVIEW_REQUIRED" => Some(Review::Required),
        _ => None,
    };
    Ok(Pr {
        number: raw.number,
        state,
        url: raw.url,
        title: text(&raw.title),
        draft: raw.is_draft,
        mergeable,
        review,
        head: text(&raw.head_ref_name),
        base: text(&raw.base_ref_name),
        checks: checks_of(raw.status_check_rollup.as_deref().unwrap_or(&[])),
    })
}

// ---- asking ------------------------------------------------------------------------

/// The pull request of the branch the project is on, with its checks: none when the branch has none.
pub fn pr_for_branch(root: &Path) -> Result<Option<Pr>, Error> {
    let ran = gh(root, &["pr", "view", "--json", FIELDS], None, VIEW)?;
    if !ran.ok() {
        // `no pull requests found for branch "feature"`.
        return if ran.said().to_lowercase().contains("no pull requests found") { Ok(None) } else { Err(failure(&ran)) };
    }
    parse_pr(&ran.out()).map(Some)
}

/// What the checks of the branch's pull request say. A branch that has none is not known to pass or to fail.
pub fn checks(root: &Path) -> Result<Checks, Error> {
    Ok(pr_for_branch(root)?.map_or_else(Checks::unknown, |pr| pr.checks))
}

/// The address that `gh pr create` printed: the last of its lines that is one.
pub fn url_in(printed: &str) -> Option<String> {
    printed.lines().rev().map(str::trim).find(|line| line.starts_with("https://") || line.starts_with("http://")).map(str::to_string)
}

/// Makes a pull request of the branch the project is on (which is to be on the remote already), into `base` or the
/// branch that the repository has for it, and says its address. The body goes in on standard input.
pub fn pr_create(root: &Path, title: &str, body: &str, base: Option<&str>, draft: bool) -> Result<String, Error> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::EmptyTitle);
    }
    if let Some(base) = base.filter(|base| !super::branch_name(base)) {
        return Err(Error::BadName { name: base.chars().take(200).collect() });
    }
    let (title, base) = (format!("--title={title}"), base.map(|base| format!("--base={base}")));
    let mut args = vec!["pr", "create", title.as_str(), "--body-file=-"];
    args.extend(base.as_deref());
    if draft {
        args.push("--draft");
    }
    let ran = gh(root, &args, Some(body.as_bytes()), CREATE)?;
    let said = ran.said();
    if !ran.ok() {
        let low = said.to_lowercase();
        return Err(if low.contains("already exists") {
            Error::PrExists { url: url_in(&said).unwrap_or_default() }
        } else if low.contains("must first push the current branch") || low.contains("you must first push") {
            Error::NotPushed
        } else {
            failure(&ran)
        });
    }
    url_in(&ran.out()).ok_or(Error::GhFailed { code: ran.code, output: format!("it made a pull request and said no address: {said}") })
}

#[cfg(test)]
mod tests {
    use super::super::tests::Place;
    use super::*;
    use std::fs;

    /// What `gh pr view --json ...` prints for a pull request, with the checks it is given.
    fn view(state: &str, draft: bool, mergeable: &str, review: &str, rollup: &str) -> String {
        format!(
            r#"{{"baseRefName":"main","headRefName":"feature/x","isDraft":{draft},"mergeable":"{mergeable}","number":12,"reviewDecision":"{review}","state":"{state}","statusCheckRollup":{rollup},"title":"Add a thing","url":"https://github.com/o/r/pull/12"}}"#
        )
    }

    fn run_of(name: &str, status: &str, conclusion: &str, workflow: &str, started: &str) -> String {
        format!(
            r#"{{"__typename":"CheckRun","completedAt":"2026-10-12T10:09:00Z","conclusion":"{conclusion}","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{name}","name":"{name}","startedAt":"{started}","status":"{status}","workflowName":"{workflow}"}}"#
        )
    }

    fn green(name: &str) -> String {
        run_of(name, "COMPLETED", "SUCCESS", "CI", "2026-10-12T10:00:00Z")
    }

    fn rollup(items: &[String]) -> String {
        format!("[{}]", items.join(","))
    }

    #[test]
    fn a_pull_request_with_no_checks_has_none_and_is_not_taken_for_one_that_passes() {
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "", "[]")).unwrap();
        assert_eq!((pr.number, pr.state, pr.draft, pr.mergeable, pr.review), (12, PrState::Open, false, Mergeable::Yes, None));
        assert_eq!((pr.title.as_str(), pr.head.as_str(), pr.base.as_str()), ("Add a thing", "feature/x", "main"));
        assert_eq!(pr.url, "https://github.com/o/r/pull/12");
        assert_eq!(pr.checks, Checks { summary: Summary::None, items: vec![] });
        // `null` for the checks, as for a pull request that nothing has run on, and for fields that are not there at all.
        let null = r#"{"number":3,"state":"OPEN","url":"https://github.com/o/r/pull/3","statusCheckRollup":null,"reviewDecision":null,"mergeable":null}"#;
        let pr = parse_pr(null).unwrap();
        assert_eq!((pr.checks.summary, pr.mergeable, pr.review, pr.title.as_str()), (Summary::None, Mergeable::Unknown, None, ""));
    }

    #[test]
    fn checks_that_all_passed_pass_and_one_that_was_skipped_does_not_hold_them_back() {
        let all = rollup(&[green("build"), green("test"), run_of("deploy", "COMPLETED", "SKIPPED", "CI", "2026-10-12T10:00:00Z")]);
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "APPROVED", &all)).unwrap();
        assert_eq!(pr.review, Some(Review::Approved));
        assert_eq!(pr.checks.summary, Summary::Passing);
        let states: Vec<(&str, CheckState)> = pr.checks.items.iter().map(|check| (check.name.as_str(), check.state)).collect();
        assert_eq!(states, [("build", CheckState::Passed), ("test", CheckState::Passed), ("deploy", CheckState::Skipped)]);
        assert_eq!(pr.checks.items[0].workflow.as_deref(), Some("CI"));
        assert_eq!(pr.checks.items[0].url.as_deref(), Some("https://github.com/o/r/actions/runs/1/job/build"));
        assert!(!pr.checks.is_pending());
    }

    #[test]
    fn one_check_that_failed_makes_it_failing_whatever_else_has_passed_or_is_still_running() {
        let some = rollup(&[
            green("test"),
            run_of("build", "COMPLETED", "FAILURE", "CI", "2026-10-12T10:00:00Z"),
            run_of("lint", "IN_PROGRESS", "", "CI", "2026-10-12T10:00:00Z"),
            run_of("slow", "COMPLETED", "TIMED_OUT", "CI", "2026-10-12T10:00:00Z"),
        ]);
        let pr = parse_pr(&view("OPEN", false, "CONFLICTING", "CHANGES_REQUESTED", &some)).unwrap();
        assert_eq!((pr.mergeable, pr.review), (Mergeable::Conflicting, Some(Review::ChangesRequested)));
        assert_eq!(pr.checks.summary, Summary::Failing(2), "a run that timed out failed, and a run that is still going is not counted");
        let cancelled = rollup(&[green("a"), run_of("b", "COMPLETED", "CANCELLED", "CI", "2026-10-12T10:00:00Z")]);
        assert_eq!(parse_pr(&view("OPEN", false, "UNKNOWN", "REVIEW_REQUIRED", &cancelled)).unwrap().checks.summary, Summary::Failing(1));
        assert_eq!(parse_pr(&view("OPEN", false, "UNKNOWN", "REVIEW_REQUIRED", "[]")).unwrap().review, Some(Review::Required));
    }

    #[test]
    fn checks_that_are_not_done_make_it_pending_with_how_many() {
        let waiting = rollup(&[
            green("lint"),
            run_of("build", "IN_PROGRESS", "", "CI", "2026-10-12T10:00:00Z"),
            run_of("test", "QUEUED", "", "CI", "2026-10-12T10:00:00Z"),
        ]);
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "", &waiting)).unwrap();
        assert_eq!(pr.checks.summary, Summary::Pending(2));
        assert!(pr.checks.is_pending());
        assert!(pr.checks.items.iter().filter(|check| check.state == CheckState::Pending).all(|check| check.name != "lint"));
    }

    #[test]
    fn a_status_that_a_service_reported_counts_with_the_check_runs() {
        let context = |name: &str, state: &str| {
            format!(
                r#"{{"__typename":"StatusContext","context":"{name}","startedAt":"2026-10-12T10:00:00Z","state":"{state}","targetUrl":"https://ci.example.com/{name}"}}"#
            )
        };
        let failing = rollup(&[green("build"), context("ci/circleci: unit", "FAILURE"), context("deploy/preview", "PENDING")]);
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "", &failing)).unwrap();
        assert_eq!(pr.checks.summary, Summary::Failing(1));
        let unit = pr.checks.items.iter().find(|check| check.name == "ci/circleci: unit").unwrap();
        assert_eq!((unit.state, unit.workflow.clone(), unit.url.as_deref()), (CheckState::Failed, None, Some("https://ci.example.com/ci/circleci: unit")));
        let preview = pr.checks.items.iter().find(|check| check.name == "deploy/preview").unwrap();
        assert_eq!(preview.state, CheckState::Pending);
        let fine = rollup(&[green("build"), context("coverage", "SUCCESS"), context("old", "ERROR")]);
        assert_eq!(parse_pr(&view("OPEN", false, "MERGEABLE", "", &fine)).unwrap().checks.summary, Summary::Failing(1), "an error is a failure");
        let ok = rollup(&[green("build"), context("coverage", "SUCCESS")]);
        assert_eq!(parse_pr(&view("OPEN", false, "MERGEABLE", "", &ok)).unwrap().checks.summary, Summary::Passing);
        // A state that is not known is not taken for a pass: it is said not to be known.
        let odd = rollup(&[green("build"), context("future", "SOMETHING_NEW")]);
        assert_eq!(parse_pr(&view("OPEN", false, "MERGEABLE", "", &odd)).unwrap().checks.summary, Summary::Unknown);
    }

    #[test]
    fn a_draft_a_closed_and_a_merged_pull_request_say_what_they_are() {
        let draft = parse_pr(&view("OPEN", true, "MERGEABLE", "", "[]")).unwrap();
        assert!(draft.draft && draft.state == PrState::Open);
        let closed = parse_pr(&view("CLOSED", false, "UNKNOWN", "", &rollup(&[run_of("build", "COMPLETED", "FAILURE", "CI", "2026-10-12T10:00:00Z")]))).unwrap();
        assert_eq!((closed.state, closed.checks.summary), (PrState::Closed, Summary::Failing(1)));
        let merged = parse_pr(&view("MERGED", false, "UNKNOWN", "APPROVED", &rollup(&[green("build"), green("test")]))).unwrap();
        assert_eq!((merged.state, merged.checks.summary, merged.review), (PrState::Merged, Summary::Passing, Some(Review::Approved)));
        for bad in ["", "not json", "[]", r#"{"state":"OPEN"}"#] {
            assert!(matches!(parse_pr(bad), Err(Error::GhFailed { .. })), "{bad:?}");
        }
    }

    #[test]
    fn a_run_that_was_done_again_counts_as_the_one_that_began_last() {
        let again = rollup(&[
            run_of("build", "COMPLETED", "FAILURE", "CI", "2026-10-12T10:00:00Z"),
            green("test"),
            run_of("build", "COMPLETED", "SUCCESS", "CI", "2026-10-12T11:00:00Z"),
        ]);
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "", &again)).unwrap();
        assert_eq!(pr.checks.summary, Summary::Passing, "the failure was put right");
        assert_eq!(pr.checks.items.len(), 2);
        // The same name in another workflow is another check.
        let two = rollup(&[
            run_of("test", "COMPLETED", "FAILURE", "Nightly", "2026-10-12T10:00:00Z"),
            run_of("test", "COMPLETED", "SUCCESS", "CI", "2026-10-12T10:00:00Z"),
        ]);
        assert_eq!(parse_pr(&view("OPEN", false, "MERGEABLE", "", &two)).unwrap().checks.summary, Summary::Failing(1));
        // The other way round, in the order that GitHub lists them: the newer is first.
        let newer_first = rollup(&[
            run_of("build", "COMPLETED", "SUCCESS", "CI", "2026-10-12T11:00:00Z"),
            run_of("build", "COMPLETED", "FAILURE", "CI", "2026-10-12T10:00:00Z"),
        ]);
        assert_eq!(parse_pr(&view("OPEN", false, "MERGEABLE", "", &newer_first)).unwrap().checks.summary, Summary::Passing);
    }

    #[test]
    fn a_summary_goes_as_json_with_its_count_and_comes_back() {
        let checks = Checks::of(vec![Check { name: "build".into(), state: CheckState::Failed, workflow: None, url: None }]);
        let json = serde_json::to_string(&checks).unwrap();
        assert_eq!(json, r#"{"summary":{"state":"failing","count":1},"items":[{"name":"build","state":"failed"}]}"#);
        assert_eq!(serde_json::from_str::<Checks>(&json).unwrap(), checks);
        assert_eq!(serde_json::to_string(&Summary::Passing).unwrap(), r#"{"state":"passing"}"#);
        assert_eq!(Checks::unknown().summary, Summary::Unknown);
        let pr = parse_pr(&view("OPEN", false, "MERGEABLE", "APPROVED", &rollup(&[green("a")]))).unwrap();
        assert_eq!(serde_json::from_str::<Pr>(&serde_json::to_string(&pr).unwrap()).unwrap(), pr);
    }

    fn ran(code: i32, said: &str) -> Ran {
        Ran { code: Some(code), signal: None, stdout: Vec::new(), stderr: said.as_bytes().to_vec(), cut: false }
    }

    #[test]
    fn gh_that_is_not_signed_in_or_has_no_github_remote_to_look_at_says_which() {
        // What `gh` printed, as it was run in folders that had no remote, a remote that is not GitHub's, and no sign-in.
        assert_eq!(failure(&ran(1, "no git remotes found")), Error::NoGithubRemote);
        let gitlab = "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub host, please use `gh auth login`";
        assert_eq!(failure(&ran(1, gitlab)), Error::NoGithubRemote, "it also says gh auth login, and it is not that");
        let signed_out = "To get started with GitHub CLI, please run:  gh auth login\nAlternatively, populate the GH_TOKEN environment variable with a GitHub API authentication token.";
        assert_eq!(failure(&ran(4, signed_out)), Error::GhNotSignedIn);
        assert_eq!(failure(&ran(1, "HTTP 401: Bad credentials (https://api.github.com/graphql)\nTry authenticating with:  gh auth login")), Error::GhNotSignedIn);
        assert_eq!(failure(&ran(4, "")), Error::GhNotSignedIn, "exit 4 is gh's for it");
        assert_eq!(failure(&ran(128, "fatal: not a git repository (or any of the parent directories): .git")), Error::NotARepo);
        assert!(matches!(failure(&ran(1, "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com")), Error::Offline { .. }));
        assert!(matches!(failure(&ran(1, "GraphQL: API rate limit exceeded for user ID 1")), Error::GhFailed { .. }));
        assert_eq!(Error::GhMissing.to_string(), "gh is not installed");
        assert_eq!(Error::GhNotSignedIn.to_string(), "gh is not signed in: run gh auth login");
        assert_eq!(Error::NoGithubRemote.to_string(), "this folder has no GitHub remote");
    }

    #[test]
    fn a_program_is_the_first_on_the_path_that_can_be_run() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("cursio-gitops-find-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["first", "second", "extra", "plain"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for folder in ["first", "second", "extra"] {
            let path = dir.join(folder).join("gh");
            fs::write(&path, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        // A file that is not to be run is not the program.
        fs::write(dir.join("plain/gh"), "text").unwrap();
        let (first, second, plain, extra) = (dir.join("first"), dir.join("second"), dir.join("plain"), dir.join("extra"));
        let path = |dirs: &[&Path]| dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>().join(":");
        assert_eq!(find_program("gh", &path(&[&first, &second]), &[]), Some(first.join("gh")), "first on the path is run");
        assert_eq!(find_program("gh", &path(&[&plain, &second, &first]), &[]), Some(second.join("gh")));
        assert_eq!(find_program("gh", &format!(":{}", first.display()), &[]), Some(first.join("gh")), "an empty place is skipped");
        assert_eq!(find_program("gh", &path(&[&plain]), &[extra.display().to_string()]), Some(extra.join("gh")), "then the usual places");
        assert_eq!(find_program("gh", &path(&[&plain]), &[]), None);
        assert_eq!(find_program("gh-not-here", &path(&[&first]), &[]), None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A project with the stand-in `gh` of a test in front of it.
    fn project(name: &str) -> Option<(Place, PathBuf)> {
        let place = Place::new(name)?;
        let repo = place.repo("r");
        place.fake_gh();
        Some((place, repo))
    }

    #[test]
    fn the_pull_request_of_the_branch_is_asked_of_gh_with_the_fields_the_card_needs() {
        let Some((place, repo)) = project("ghview") else { return };
        let printed = view("OPEN", false, "MERGEABLE", "APPROVED", &rollup(&[green("build"), run_of("test", "IN_PROGRESS", "", "CI", "2026-10-12T10:00:00Z")]));
        place.gh_says(&printed, "", 0);
        let pr = pr_for_branch(&repo).unwrap().unwrap();
        assert_eq!((pr.number, pr.checks.summary), (12, Summary::Pending(1)));
        assert_eq!(place.gh_args(), [vec!["pr", "view", "--json", FIELDS]], "that and nothing else is asked, and no shell is in between");
        assert_eq!(checks(&repo).unwrap().summary, Summary::Pending(1));

        // A branch that has none: not a failure.
        place.gh_says("", "no pull requests found for branch \"feature/x\"", 1);
        assert_eq!(pr_for_branch(&repo), Ok(None));
        assert_eq!(checks(&repo).unwrap(), Checks::unknown());
        // The three things that are plainly told: not signed in, not on GitHub, not installed.
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(pr_for_branch(&repo), Err(Error::GhNotSignedIn));
        place.gh_says("", "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub host, please use `gh auth login`", 1);
        assert_eq!(pr_for_branch(&repo), Err(Error::NoGithubRemote));
        place.gh_says("not what gh prints", "", 0);
        assert!(matches!(pr_for_branch(&repo), Err(Error::GhFailed { .. })), "what cannot be read is said, and not taken for a pull request");
        place.no_gh();
        assert_eq!(pr_for_branch(&repo), Err(Error::GhMissing));
        assert_eq!(checks(&repo), Err(Error::GhMissing));
        assert_eq!(pr_for_branch(&place.dir.join("not-here")), Err(Error::NotARepo));
    }

    #[test]
    fn a_pull_request_is_made_with_the_title_and_body_given_and_its_address_comes_back() {
        let Some((place, repo)) = project("ghcreate") else { return };
        place.gh_says("https://github.com/o/r/pull/77\n", "Warning: 1 uncommitted change", 0);
        let url = pr_create(&repo, "  Add a thing  ", "The body\n\n- of it; $(not run)\n", Some("develop"), true).unwrap();
        assert_eq!(url, "https://github.com/o/r/pull/77");
        assert_eq!(
            place.gh_args(),
            [vec!["pr", "create", "--title=Add a thing", "--body-file=-", "--base=develop", "--draft"]],
            "the title is one argument whatever it holds, and the body is not an argument"
        );
        assert_eq!(place.gh_stdin(), "The body\n\n- of it; $(not run)\n");
        place.gh_forget();
        pr_create(&repo, "-Odd title", "", None, false).unwrap();
        assert_eq!(place.gh_args(), [vec!["pr", "create", "--title=-Odd title", "--body-file=-"]]);

        assert_eq!(pr_create(&repo, "  ", "b", None, false), Err(Error::EmptyTitle));
        assert!(matches!(pr_create(&repo, "t", "b", Some("--web"), false), Err(Error::BadName { .. })));
        assert!(matches!(pr_create(&repo, "t", "b", Some("a b"), false), Err(Error::BadName { .. })));
        place.gh_says("", "a pull request for branch \"feature/x\" into branch \"main\" already exists:\nhttps://github.com/o/r/pull/9", 1);
        assert_eq!(pr_create(&repo, "t", "b", None, false), Err(Error::PrExists { url: "https://github.com/o/r/pull/9".into() }));
        place.gh_says("", "aborted: you must first push the current branch to a remote, or use the --head flag", 1);
        assert_eq!(pr_create(&repo, "t", "b", None, false), Err(Error::NotPushed));
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(pr_create(&repo, "t", "b", None, false), Err(Error::GhNotSignedIn));
        place.gh_says("created, but no address\n", "", 0);
        assert!(matches!(pr_create(&repo, "t", "b", None, false), Err(Error::GhFailed { .. })));
        assert_eq!(url_in("Creating...\nhttps://github.com/o/r/pull/1\n"), Some("https://github.com/o/r/pull/1".to_string()));
        assert_eq!(url_in("no address"), None);
    }
}
