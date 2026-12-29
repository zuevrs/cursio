//! GitHub through `gh`, the GitHub CLI that the person has signed in with: the pull request of the branch they are on,
//! what its checks say, and a new pull request. What `gh` prints as JSON (`--json`) is the interface, and it is read by
//! plain functions over what it printed (`parse_pr`), so that every shape of it is tested with no network.
//!
//! `gh` that is missing, `gh` that is not signed in, and a folder that has no GitHub remote are three different errors,
//! each in words that say what to do. A pull request is made and watched from the card, and merged only where the person
//! has been asked and said yes (`pr_merge`: one way, a squash, of the branch's own pull request, never forced and never
//! with an administrator's override; what holds a pull request back is `Pr::holds`).

use super::{Error, Ran, run, trouble};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

// The agent's line in the message of a merge (the key `merge_drop_agent_line`).
mod merge_line;
pub use merge_line::MergeAs;

/// How long `gh` has to say what a pull request is, and to make one. What it has to say what a pull request is also bounds
/// how far a wait for its checks can run over the time it was given (`wait::OVER`).
pub(super) const VIEW: Duration = Duration::from_secs(30);
const CREATE: Duration = Duration::from_secs(60);

/// What is asked of `gh pr view`.
const FIELDS: &str = "number,state,url,title,isDraft,mergeable,reviewDecision,statusCheckRollup,headRefName,headRefOid,baseRefName";

// ---- finding gh --------------------------------------------------------------------

/// A program by its name: the first of the folders of `path` (a list as a PATH is) that has it, and then of `more`.
/// What is first on the path is the one that is run, as for the person's own shell.
pub fn find_program(name: &str, path: &str, more: &[String]) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = crate::agents::path_dirs(std::ffi::OsStr::new(path)).into_iter().chain(more.iter().map(PathBuf::from)).collect();
    crate::os_exec::find_in(name, &dirs)
}

/// The places a window that was started from the Dock, with the bare path of one, still finds such tools in.
fn usual_places() -> Vec<String> {
    // A test names the places itself when it wants some (a folder it made), so that what it runs does not depend on the machine it is run on.
    #[cfg(any(test, test_support))]
    if let Some(chosen) = super::tests::places() {
        return chosen;
    }
    // A program that is started from the Start menu has the person's whole PATH, so a Windows has no usual places to add.
    #[cfg(windows)]
    {
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok()).unwrap_or_default();
        ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"]
            .iter()
            .map(|dir| dir.to_string())
            .chain([format!("{home}/.local/bin"), format!("{home}/.nix-profile/bin")])
            .collect()
    }
}

/// A path, as `PATH` is: the person's own folders as they stand and in their order (an empty one is no folder), and then each of `places` that
/// they do not have already. The places come AFTER what the person has, never before: a tool that they put first on their path is the one that runs.
pub(super) fn path_with(own: &str, places: &[String]) -> String {
    // The folders of a PATH are cut at the letter the system uses: a colon cuts a Windows drive (`C:\`) from its folder.
    let separator = crate::os_exec::path_separator();
    let mut all: Vec<&str> = own.split(separator).filter(|dir| !dir.is_empty()).collect();
    for place in places {
        if !all.contains(&place.as_str()) {
            all.push(place);
        }
    }
    all.join(&separator.to_string())
}

/// `own`, a path, with the usual places after it. It is what `gh` is run with, and git too (`b224`): a hook that runs `npx` or `cargo`, a filter
/// and a credential helper are found as they are from a terminal, though the window was started from the Dock with the path `/usr/bin:/bin`.
pub(super) fn with_usual_places(own: &str) -> String {
    path_with(own, &usual_places())
}

/// What a call that would run the machine's own `gh` in a test says instead (b497, fix161 t8). A test names its `gh` for ITS thread
/// (`Place::fake_gh`, `use_gh_in_tests`), so a thread that the test did not start itself (a poll of the window, a merge or a pull request
/// that a background thread asks for) names none, and the lookup down the path of whoever runs the tests finds their real `gh`, signed in:
/// a real program run in a test, which this crate never allows. The words say the rule and the way out, since the one who
/// reads them is a test's failure.
#[cfg(any(test, test_support))]
const REAL_GH_IN_A_TEST: &str = "a test is never given the real gh (no real program is run in a test): this thread named no stand-in, so name one for it with `use_gh_in_tests` or `Place::fake_gh`";

/// The `gh` to run: the one first on the path. A test build never gives the real one (`REAL_GH_IN_A_TEST`): it runs the `gh` its thread named,
/// is told there is none where its thread said so or the machine has none, and is refused where the machine has one and the thread named none.
pub fn program() -> Result<PathBuf, Error> {
    #[cfg(any(test, test_support))]
    if let Some(chosen) = super::tests::gh() {
        return chosen.ok_or(Error::GhMissing);
    }
    let found = find_program("gh", &std::env::var("PATH").unwrap_or_default(), &usual_places());
    #[cfg(any(test, test_support))]
    if found.is_some() {
        return Err(Error::GhFailed { code: None, output: REAL_GH_IN_A_TEST.to_string() });
    }
    found.ok_or(Error::GhMissing)
}

/// What `gh` needs of the world: no spinner and no news of updates on a pipe, and the places that `git` is in, which it
/// runs itself.
pub(super) fn world() -> Vec<(&'static str, String)> {
    let path = with_usual_places(&std::env::var("PATH").unwrap_or_default());
    vec![("GH_NO_UPDATE_NOTIFIER", "1".into()), ("GH_SPINNER_DISABLED", "1".into()), ("PATH", path)]
}

pub(super) fn gh(root: &Path, args: &[&str], input: Option<&[u8]>, patience: Duration) -> Result<Ran, Error> {
    if !root.is_dir() {
        return Err(Error::NotARepo);
    }
    let program = program()?;
    let world = world();
    let envs: Vec<(&str, &str)> = world.iter().map(|(key, value)| (*key, value.as_str())).collect();
    run(&program, root, args, &envs, input, patience).map_err(|problem| trouble(problem, patience, Error::GhMissing))
}

/// Why `gh` failed, from what it said. The order matters: the words that say there is no GitHub remote also tell to run
/// `gh auth login`.
pub fn failure(ran: &Ran) -> Error {
    let said = ran.said();
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    if has(&["none of the git remotes", "no git remotes found", "known github host"]) {
        Error::NoGithubRemote
    } else if has(&["not a git repository"]) {
        Error::NotARepo
    } else if ran.code == Some(4)
        || has(&["gh auth login", "not logged in", "http 401", "bad credentials", "authentication required"])
    {
        Error::GhNotSignedIn
    } else if let Some(why) = super::network::unreachable_of(&String::from_utf8_lossy(&ran.stderr)) {
        // The network, GitHub's servers or its rate limit, told by the SHAPE of what `gh` printed on its error stream (`network.rs`): the words
        // that `Offline` had, `error connecting to` and the rest, are lines of that kind, and a bare word is no longer enough (fix132 r5, F17).
        Error::GhUnreachable { why, output: said }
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
    /// The commit that the branch stood at on GitHub when this was read (`headRefOid`; empty where `gh` did not say, and in a reading that an
    /// older Cursio kept). A merge is asked of the commit that a person was shown (`pr_merge`'s `seen_head`), so that a push that came after
    /// is not merged under what they looked at.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub head_sha: String,
    pub checks: Checks,
}

// ---- what holds a pull request back ------------------------------------------------

/// What keeps a pull request from being merged from here, in the order that a person is told: the first is the one a card says.
/// A pull request that nothing holds back is open, and its checks have passed (or it has none), and it merges cleanly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Hold {
    /// It is merged already: there is nothing left to merge.
    Merged,
    /// It was closed without being merged.
    Closed,
    /// Checks failed or were cancelled: how many, and which.
    Failing { count: usize, names: Vec<String> },
    /// Checks are not done: how many of how many.
    Pending { running: usize, total: usize },
    /// It conflicts with the branch it goes into.
    Conflicts,
    /// A reviewer asked for changes.
    ChangesRequested,
    /// The branch asks for a review that nobody has given yet.
    ReviewRequired,
    /// It is a draft.
    Draft,
    /// GitHub has not worked out yet whether it merges cleanly.
    Unsure,
    /// A check says something that is not known, which is not taken for a pass.
    Unclear,
}

/// How many names of failing checks a sentence lists before it says how many more there are.
const NAMES_SAID: usize = 3;

impl Hold {
    /// What it is, as one plain sentence; `base` is the branch the pull request goes into.
    pub fn says(&self, base: &str) -> String {
        match self {
            Hold::Merged => "It is merged already.".to_string(),
            Hold::Closed => "It was closed without being merged.".to_string(),
            Hold::Failing { count, names } => {
                let verb = if *count == 1 { "check is" } else { "checks are" };
                let mut which: Vec<String> = names.iter().take(NAMES_SAID).cloned().collect();
                if names.len() > NAMES_SAID {
                    which.push(format!("and {} more", names.len() - NAMES_SAID));
                }
                let which = if which.is_empty() { String::new() } else { format!(": {}", which.join(", ")) };
                format!("{count} {verb} failing{which}.")
            }
            Hold::Pending { total: 1, .. } => "The check is still running.".to_string(),
            Hold::Pending { running, total } => format!("{running} of {total} checks are still running."),
            Hold::Conflicts => format!("It conflicts with {base}."),
            Hold::ChangesRequested => "A reviewer asked for changes.".to_string(),
            Hold::ReviewRequired => "It needs a review first.".to_string(),
            Hold::Draft => "It is a draft.".to_string(),
            Hold::Unsure => "GitHub has not worked out yet whether it merges cleanly.".to_string(),
            Hold::Unclear => "GitHub did not say how a check stands.".to_string(),
        }
    }
}

impl Pr {
    /// Everything that keeps it from being merged from here now; empty when nothing does. A merged or a closed pull request has
    /// just that one thing, and the rest of what it says is no longer of use.
    pub fn holds(&self) -> Vec<Hold> {
        match self.state {
            PrState::Merged => return vec![Hold::Merged],
            PrState::Closed => return vec![Hold::Closed],
            PrState::Open => {}
        }
        let mut holds = Vec::new();
        match self.checks.summary {
            Summary::Failing(count) => {
                let failed = |check: &&Check| matches!(check.state, CheckState::Failed | CheckState::Cancelled);
                let names = self.checks.items.iter().filter(failed).map(|check| check.name.clone()).collect();
                holds.push(Hold::Failing { count, names });
            }
            Summary::Pending(running) => holds.push(Hold::Pending { running, total: self.checks.items.len() }),
            Summary::Unknown => holds.push(Hold::Unclear),
            Summary::Passing | Summary::None => {}
        }
        if self.mergeable == Mergeable::Conflicting {
            holds.push(Hold::Conflicts);
        }
        match self.review {
            Some(Review::ChangesRequested) => holds.push(Hold::ChangesRequested),
            Some(Review::Required) => holds.push(Hold::ReviewRequired),
            Some(Review::Approved) | None => {}
        }
        if self.draft {
            holds.push(Hold::Draft);
        }
        // GitHub that has not said is a reason only when nothing else is: the answer comes in a moment, and a card that
        // is held back for a real reason has no use for a second, vaguer one.
        if self.mergeable == Mergeable::Unknown && holds.is_empty() {
            holds.push(Hold::Unsure);
        }
        holds
    }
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
    head_ref_oid: Option<String>,
    #[serde(default)]
    base_ref_name: Option<String>,
    #[serde(default)]
    status_check_rollup: Option<Vec<RawCheck>>,
}

/// A check run has a name, a status and, once it is done, a conclusion; a status context that a service reported has a
/// context and a state.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct RawCheck {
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
pub(super) fn checks_of(raw: &[RawCheck]) -> Checks {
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
        head_sha: text(&raw.head_ref_oid),
        checks: checks_of(raw.status_check_rollup.as_deref().unwrap_or(&[])),
    })
}

// ---- asking ------------------------------------------------------------------------

/// The pull request of the branch the project is on, with its checks: none when the branch has none.
pub fn pr_for_branch(root: &Path) -> Result<Option<Pr>, Error> {
    // While a rebase goes git has `HEAD` on a commit and `gh` has no branch to go by (`could not determine current branch`): it is asked for the branch that the rebase will put back, by name.
    let rebasing = crate::disk::git_folder(root).and_then(|git| crate::disk::rebasing_branch(&git)).filter(|name| super::branch_name(name));
    let mut args = vec!["pr", "view"];
    args.extend(rebasing.as_deref());
    args.extend(["--json", FIELDS]);
    let ran = gh(root, &args, None, VIEW)?;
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
        return Err(Error::BadName { name: crate::graphemes::head(base, 200).to_string() });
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

/// Merges pull request `number` on GitHub as ONE squashed commit, and does nothing else: the branch and the worktree stay, nothing is
/// forced, and `gh` is never given an option that goes round what protects the branch (no `--admin`; and when GitHub refuses a squash
/// no other way of merging is tried: its own words are given back for the person to read).
///
/// A merge moves a branch of the project on GitHub, so it is made only of the branch's OWN pull request and only when nothing holds it
/// back. GitHub is asked again just before (a check may have turned red since the card was drawn), and a number that is not the one of
/// this folder's branch, a pull request that is not open, a draft, checks that fail or still run, a conflict and a review that is waited
/// for are refused here, before `gh` is run to merge. The person's yes is the caller's: a window asks in a sheet, and `cursio git pr
/// merge` is refused without `--yes`.
///
/// `seen_head` is the commit of the pull request that the person was shown (`Pr::head_sha` of what the sheet or the loop read): the merge is
/// made of that commit only. A pull request that has a newer one by now is refused with `Error::HeadMoved` before `gh` is run, and `gh` is
/// given `--match-head-commit` so that a push in the moment between our look and its merge is refused by GitHub too. With none (a reading
/// that has no commit in it) it is as it was: whatever the pull request is at is merged. Only the start of a commit's name need be given
/// (7 to 64 hex digits): `gh` is handed the whole of it, as GitHub says it.
///
/// The message of the commit is GitHub's own, made of the commits of the pull request; `pr_merge_with` is the merge that leaves a line out of it.
pub fn pr_merge(root: &Path, number: u64, seen_head: Option<&str>) -> Result<(), Error> {
    pr_merge_with(root, number, seen_head, MergeAs::default())
}

/// `pr_merge`, with what is done to the message of the commit (`MergeAs`): where it says that the agent's line is left out and a commit of the pull request has one, GitHub is given a message that
/// is made of the commits without it. Every other word of the merge, and every refusal before it, is `pr_merge`'s.
pub fn pr_merge_with(root: &Path, number: u64, seen_head: Option<&str>, how: MergeAs) -> Result<(), Error> {
    // A test that merges names its own `gh` (`Place::fake_gh`, `use_gh_in_tests`): whatever is first on the path of whoever runs the
    // tests could be the real one, signed in, and is never asked to merge.
    #[cfg(any(test, test_support))]
    if super::tests::gh().is_none() {
        return Err(Error::GhMissing);
    }
    let own = pr_for_branch(root)?.ok_or(Error::NoSuchItem { number })?;
    if own.number != number {
        return Err(Error::NotItsOwn { number });
    }
    // Before the holds: a pull request that has a new commit is also pending again, and "a new commit landed" is what a person needs to hear.
    let matching = match seen_head {
        None => None,
        // What is no commit's name matches none, and is never given to `gh` as a word of its own.
        Some(seen) if !is_commit_id(seen) => return Err(Error::HeadMoved),
        // A reading that has no commit (an older `gh`): GitHub is the one that matches it.
        Some(seen) if own.head_sha.is_empty() => Some(seen.to_string()),
        Some(seen) if own.head_sha.to_lowercase().starts_with(&seen.to_lowercase()) => Some(own.head_sha.clone()),
        Some(_) => return Err(Error::HeadMoved),
    };
    if let Some(hold) = own.holds().first() {
        return Err(Error::NotReady { why: hold.says(&own.base) });
    }
    let number = number.to_string();
    // After every refusal above: the message is asked for only of a merge that is going to be made.
    let message = if how.drop_agent_line { merge_line::message_for(root, &number)? } else { None };
    let args = merge_line::merge_args(&number, matching.as_deref(), message.is_some());
    let ran = gh(root, &args, message.as_deref().map(str::as_bytes), CREATE)?;
    if ran.ok() {
        return Ok(());
    }
    // GitHub's own refusal of a head that moved after our look says it in its words: it is the same thing, and is told the same way.
    if matching.is_some() && ran.said().to_lowercase().contains("head branch was modified") {
        return Err(Error::HeadMoved);
    }
    Err(failure(&ran))
}

/// Takes the pull request of this folder's branch out of draft (`draft` false, `gh pr ready`) or puts it back in draft (`draft` true, `gh pr
/// ready --undo`), and gives the pull request as it stands after. It is made only of the branch's OWN pull request and only while that is open
/// (GitHub changes neither a merged nor a closed one), and GitHub is asked first: a pull request that is in the state asked for already is given
/// back as it is and `gh` is not run, so a second press, or a change that was made on the web a moment ago, is no error. Nothing else of the pull
/// request is touched: no reviewer is asked, no branch moves.
pub fn pr_ready(root: &Path, number: u64, draft: bool) -> Result<Pr, Error> {
    // Like a merge, this changes a pull request on GitHub: a test names its own `gh` and is never run against the first one on the path.
    #[cfg(any(test, test_support))]
    if super::tests::gh().is_none() {
        return Err(Error::GhMissing);
    }
    let own = pr_for_branch(root)?.ok_or(Error::NoSuchItem { number })?;
    if own.number != number {
        return Err(Error::NotChanged { why: format!("#{number} is not the pull request of this branch.") });
    }
    match own.state {
        PrState::Merged => return Err(Error::NotChanged { why: Hold::Merged.says(&own.base) }),
        PrState::Closed => return Err(Error::NotChanged { why: Hold::Closed.says(&own.base) }),
        PrState::Open => {}
    }
    if own.draft == draft {
        return Ok(own);
    }
    let named = number.to_string();
    let mut args = vec!["pr", "ready", named.as_str()];
    if draft {
        args.push("--undo");
    }
    let ran = gh(root, &args, None, CREATE)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    // What GitHub says it is now; where that cannot be read just then, what was asked is what it is.
    let now = pr_for_branch(root).ok().flatten().filter(|now| now.number == number);
    Ok(now.unwrap_or(Pr { draft, ..own }))
}

/// Changes the title, the description or both of the pull request of this folder's branch (`gh pr edit`), and gives the pull request as it stands after. A part that is `None` is left as it
/// is; a description that is empty takes the description away. Like `pr_ready` it is made only of the branch's OWN pull request and only while that is open, GitHub is asked first, and each
/// refusal is told in words before `gh` is run to change anything. Nothing else of the pull request is touched: no label, no reviewer, no base, no draft state. The description goes in on
/// standard input, so that none of its words is ever taken for an option, and the title is joined to its flag for the same reason.
pub fn pr_edit(root: &Path, number: u64, title: Option<&str>, body: Option<&str>) -> Result<Pr, Error> {
    // Like a merge, this changes a pull request on GitHub: a test names its own `gh` and is never run against the first one on the path.
    #[cfg(any(test, test_support))]
    if super::tests::gh().is_none() {
        return Err(Error::GhMissing);
    }
    let title = title.map(str::trim);
    if title == Some("") {
        return Err(Error::EmptyTitle);
    }
    if title.is_none() && body.is_none() {
        return Err(Error::NotChanged { why: "There is nothing to change.".to_string() });
    }
    let own = pr_for_branch(root)?.ok_or(Error::NoSuchItem { number })?;
    if own.number != number {
        return Err(Error::NotChanged { why: format!("#{number} is not the pull request of this branch.") });
    }
    match own.state {
        PrState::Merged => return Err(Error::NotChanged { why: Hold::Merged.says(&own.base) }),
        PrState::Closed => return Err(Error::NotChanged { why: Hold::Closed.says(&own.base) }),
        PrState::Open => {}
    }
    let named = number.to_string();
    let flag = title.map(|title| format!("--title={title}"));
    let mut args = vec!["pr", "edit", named.as_str()];
    args.extend(flag.as_deref());
    if body.is_some() {
        args.push("--body-file=-");
    }
    let ran = gh(root, &args, body.map(str::as_bytes), CREATE)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    // What GitHub says it is now; where that cannot be read just then, what was asked is what it is.
    let now = pr_for_branch(root).ok().flatten().filter(|now| now.number == number);
    Ok(now.unwrap_or(Pr { title: title.map_or_else(|| own.title.clone(), str::to_string), ..own }))
}

/// Whether `text` can be the name of a commit, or the start of one: 7 to 64 hex digits and nothing else.
pub(super) fn is_commit_id(text: &str) -> bool {
    (7..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

// ---- an issue or a pull request that someone else wrote ------------------------------

/// What is asked of `gh issue view` and `gh pr view` for one that is to be handed to an agent.
const ITEM_FIELDS: &str = "number,title,body,url,labels,state";
/// The most digits of a number: GitHub's are far below a billion.
const MOST_DIGITS: usize = 9;

/// Whether it is an issue or a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Issue,
    Pull,
}

/// An issue or a pull request as it was written on GitHub. Every word of it is somebody else's: it is data to be read, and a window
/// puts it between markers and says so before an agent is given any of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    pub number: u64,
    pub title: String,
    pub body: String,
    pub url: String,
    pub labels: Vec<String>,
    /// How it stands on GitHub, in lower case (`open`, `closed`, `merged`); empty where `gh` did not say (an older `cursio` on a computer).
    #[serde(default)]
    pub state: String,
}

/// An issue or a pull request as a person names it: by its number (`123`, `#123`) or by its address on GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// What the address says it is; none for a bare number, which is either.
    pub kind: Option<ItemKind>,
    pub number: u64,
    /// What `gh` is given: the number, or the address as it is rebuilt from the parts that were understood (nothing else of what was
    /// typed after it goes along), so that it can never be taken for an option.
    pub arg: String,
}

/// The words of a person for an issue or a pull request, taken apart; why not, in a line, when they are not one.
pub fn named(text: &str) -> Result<Named, String> {
    const SAY: &str = "Say it by its number (123) or by its address on GitHub (https://github.com/owner/repo/issues/123)";
    let text = text.trim();
    let bare = text.strip_prefix('#').unwrap_or(text);
    if !bare.is_empty() && bare.len() <= MOST_DIGITS && bare.bytes().all(|byte| byte.is_ascii_digit()) {
        return match bare.parse::<u64>() {
            Ok(number) if number > 0 => Ok(Named { kind: None, number, arg: number.to_string() }),
            _ => Err("There is no issue or pull request 0".to_string()),
        };
    }
    let rest = text.strip_prefix("https://").ok_or_else(|| SAY.to_string())?;
    // The address ends where its path does: what follows `?` or `#` (a comment's anchor) is not a part of it.
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').collect();
    let clean = |part: &str| !part.is_empty() && part.len() <= 100 && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    let [host, owner, repo, word, number, ..] = parts.as_slice() else { return Err(SAY.to_string()) };
    let kind = match *word {
        "issues" => ItemKind::Issue,
        "pull" => ItemKind::Pull,
        _ => return Err(SAY.to_string()),
    };
    let digits = !number.is_empty() && number.len() <= MOST_DIGITS && number.bytes().all(|b| b.is_ascii_digit());
    if !(clean(host) && clean(owner) && clean(repo) && digits) || host.starts_with(['-', '.']) || owner.starts_with(['-', '.']) || repo.starts_with(['-', '.']) {
        return Err(SAY.to_string());
    }
    let number: u64 = number.parse().map_err(|_| SAY.to_string())?;
    let word = if kind == ItemKind::Issue { "issues" } else { "pull" };
    Ok(Named { kind: Some(kind), number, arg: format!("https://{host}/{owner}/{repo}/{word}/{number}") })
}

#[derive(Deserialize)]
struct RawItem {
    number: u64,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    labels: Option<Vec<RawLabel>>,
    #[serde(default)]
    state: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawLabel {
    #[serde(default)]
    name: Option<String>,
}

/// What `gh issue view --json ...` or `gh pr view --json ...` printed, as the issue or pull request it is.
pub fn parse_item(printed: &str, kind: ItemKind) -> Result<Item, Error> {
    let raw: RawItem = serde_json::from_str(printed)
        .map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })?;
    Ok(Item {
        kind,
        number: raw.number,
        title: raw.title.unwrap_or_default().trim().to_string(),
        body: raw.body.unwrap_or_default(),
        url: raw.url.unwrap_or_default().trim().to_string(),
        labels: raw.labels.unwrap_or_default().into_iter().filter_map(|label| label.name).map(|name| name.trim().to_string()).filter(|name| !name.is_empty()).collect(),
        state: raw.state.unwrap_or_default().trim().to_ascii_lowercase(),
    })
}

/// The `(owner, name)` of the GitHub repository that a remote's address is, in lower case: `https://github.com/o/r(.git)`,
/// `git@github.com:o/r.git`, `ssh://git@github.com/o/r.git`. None for any other host, and for an address that is not made of the two
/// plain names (a link that GitHub would not tell from another, or that a shell or `gh` could take for something else).
pub fn github_repo_of(address: &str) -> Option<(String, String)> {
    let address = address.trim();
    let path = if let Some(rest) = address.strip_prefix("git@github.com:") {
        rest
    } else {
        let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("ssh://")).or_else(|| address.strip_prefix("git://"))?;
        // `user@` or `user:token@` in front of the host is not a part of the repository.
        let rest = rest.rsplit_once('@').filter(|(before, _)| !before.contains('/')).map_or(rest, |(_, after)| after);
        rest.strip_prefix("github.com/")?
    };
    repo_in_path(path)
}

/// The `(owner, name)` that the path of a repository on GitHub, `owner/name(.git)(/)`, is, in lower case: none for what is not two plain names.
fn repo_in_path(path: &str) -> Option<(String, String)> {
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    let clean = |part: &str| !part.is_empty() && part.len() <= 100 && !part.starts_with(['-', '.']) && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    (clean(owner) && clean(repo)).then(|| (owner.to_ascii_lowercase(), repo.to_ascii_lowercase()))
}

/// One remote of a folder as `cursio git remotes` tells it: the name the project has for it, and the GitHub repository it is (`owner/name` in
/// lower case), none for a remote of another host. The address itself is never told: what stands before an `@` in it (a user, or a token) is
/// for no line of a command and for no window on another computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteRepo {
    pub name: String,
    pub github: Option<String>,
}

impl RemoteRepo {
    /// The GitHub repository as `(owner, name)` in lower case, read again as an address is read: what a program on another computer said is not
    /// taken as it came, and words that are not two plain names are none.
    pub fn repo(&self) -> Option<(String, String)> {
        repo_in_path(self.github.as_deref()?)
    }
}

/// The remotes of a folder, each with the GitHub repository it is (`github_repo_of`, and for a remote that names a host of the ssh
/// configuration, `github_repo_behind_a_name`), in the order of the project's config, a remote that has two addresses once for each of them that
/// differs. No remote says none; a folder that is not a repository says so.
pub fn remotes(root: &Path) -> Result<Vec<RemoteRepo>, Error> {
    // `--get-regexp` ends with 1 when no key matches, which is a project with no remote and not a failure.
    let ran = super::git(root, &["config", "--get-regexp", r"^remote\..*\.url$"], super::QUICK, true, None)?;
    if !ran.ok() && ran.code != Some(1) {
        return Err(super::failure(&ran));
    }
    let mut found: Vec<RemoteRepo> = Vec::new();
    for line in ran.out().lines() {
        let Some((key, address)) = line.split_once(' ') else { continue };
        let Some(name) = key.strip_prefix("remote.").and_then(|key| key.strip_suffix(".url")).filter(|name| !name.is_empty()) else { continue };
        let github = github_repo_of(address).or_else(|| github_repo_behind_a_name(root, address)).map(|(owner, repo)| format!("{owner}/{repo}"));
        let remote = RemoteRepo { name: name.to_string(), github };
        if !found.contains(&remote) {
            found.push(remote);
        }
    }
    if found.is_empty() {
        // A folder that is no repository has no config of its own to read: git is asked what it is, so that it says so.
        super::git_ok(root, &["rev-parse", "--git-dir"], super::QUICK, true, None)?;
    }
    Ok(found)
}

/// The GitHub repositories that the remotes of a folder are, once each: what a link to an issue or a pull request has to be of to be the
/// project's own. No remote, no git and a folder that is not a repository say none.
pub fn github_repos(root: &Path) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for remote in remotes(root).unwrap_or_default() {
        if let Some(repo) = remote.repo()
            && !found.contains(&repo)
        {
            found.push(repo);
        }
    }
    found
}

// ---- a remote that is the name of a host of the ssh configuration ---------------------------------

/// What came of asking `ssh -G` which host a name stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asked {
    /// It printed the settings it would connect with (the text; see `hostname_of`).
    Printed(String),
    /// It ran and refused the name.
    Refused,
    /// It could not be started, or did not answer in time: nothing is known, and it is asked again the next time.
    Failed,
}

/// The host that what `ssh -G NAME` printed says the name stands for, in lower case: the value of its `hostname` line (`ssh` prints a key in lower
/// case, then a blank, then its value; a name that the configuration has no entry for stands for itself). None where there is no such line, as in
/// the usage that `ssh` prints when it refuses.
fn hostname_of(printed: &str) -> Option<String> {
    printed.lines().find_map(|line| {
        let (key, value) = line.trim().split_once(char::is_whitespace)?;
        key.eq_ignore_ascii_case("hostname").then(|| value.trim().to_ascii_lowercase())
    })
}

/// Whether `host` is a name that `ssh` can be asked about: letters, digits, dots, hyphens and underscores, more than one of them (git takes `c:` for
/// a drive), and not beginning with a hyphen (`ssh` would take it for an option) or a dot.
fn is_a_name_for_ssh(host: &str) -> bool {
    host.len() > 1 && host.len() <= 253 && !host.starts_with(['-', '.']) && host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The name of an ssh host and the path after it, in the address of a remote that is written for ssh with a name and not a literal host:
/// `git@work:org/repo.git` and `ssh://git@work/org/repo.git`. None for any other address, and for a name that `ssh` is not to be asked about.
fn ssh_host_and_path(address: &str) -> Option<(&str, &str)> {
    let address = address.trim();
    let (host, path) = if let Some(rest) = address.strip_prefix("ssh://") {
        // `ssh://[user@]host[:port]/path`
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit_once('@').map_or(authority, |(_, after)| after);
        (host.split_once(':').map_or(host, |(name, _)| name), path)
    } else if address.contains("://") {
        return None;
    } else {
        // `[user@]host:path`: git takes it for ssh when no slash comes before the colon (with one it is a path of the folder).
        let (before, path) = address.split_once(':')?;
        if before.contains('/') {
            return None;
        }
        (before.rsplit_once('@').map_or(before, |(_, after)| after), path)
    };
    (is_a_name_for_ssh(host) && !path.is_empty()).then_some((host, path))
}

/// What `ssh -G` said of each name in each project, kept for as long as the program runs: the configuration is read once for a project. What is
/// kept is what `ssh` said, a refusal too (none); that it could not be asked is not kept (`Asked::Failed`).
type Kept = Mutex<HashMap<(PathBuf, String), Option<String>>>;

/// The host that the ssh configuration makes of `name`, as the project at `root` asks it.
fn host_of_name(root: &Path, name: &str) -> Option<String> {
    static KEPT: LazyLock<Kept> = LazyLock::new(Kept::default);
    let key = (root.to_path_buf(), name.to_string());
    if let Some(kept) = KEPT.lock().ok()?.get(&key) {
        return kept.clone();
    }
    let host = match ssh_settings(root, name) {
        Asked::Printed(printed) => hostname_of(&printed),
        Asked::Refused => None,
        Asked::Failed => return None,
    };
    KEPT.lock().ok()?.insert(key, host.clone());
    host
}

/// The GitHub repository of a remote that is written with the name of a host of the ssh configuration that is github.com there
/// (`git@work:org/repo.git`): none where the name is another host, or `ssh` cannot say. A host that is written out is `github_repo_of`'s.
fn github_repo_behind_a_name(root: &Path, address: &str) -> Option<(String, String)> {
    let (name, path) = ssh_host_and_path(address)?;
    if name.eq_ignore_ascii_case("github.com") || host_of_name(root, name)? != "github.com" {
        return None;
    }
    repo_in_path(path)
}

/// What `ssh -G NAME` says, asked from the folder of the project (a `Match` of the configuration may depend on it). A test builds no `ssh`: it is
/// given what its thread said (`ssh_alias_tests`).
fn ssh_settings(root: &Path, alias: &str) -> Asked {
    #[cfg(any(test, test_support))]
    {
        let _ = root;
        ssh_alias_tests::printed(alias)
    }
    #[cfg(not(any(test, test_support)))]
    {
        // `-T`: no terminal is wanted of it, and the ssh of Windows waits for input on a pipe without that. `--` ends the options: a name is never one.
        let program = crate::remote::program();
        match run(Path::new(&program), root, &["-T", "-G", "--", alias], &[], None, super::QUICK) {
            Ok(ran) if ran.ok() => Asked::Printed(ran.out()),
            Ok(_) => Asked::Refused,
            Err(_) => Asked::Failed,
        }
    }
}

/// One issue or pull request, by what `named` made of what the person said. The arguments are a list and the one that is the address
/// or the number begins with a letter or a digit, so that nothing typed reaches `gh` as an option or through a shell.
fn view_item(root: &Path, kind: &str, named: &Named, which: ItemKind) -> Result<Item, Error> {
    let ran = gh(root, &[kind, "view", &named.arg, "--json", ITEM_FIELDS], None, VIEW)?;
    if !ran.ok() {
        let low = ran.said().to_lowercase();
        return Err(if low.contains("could not resolve to") || low.contains("not found") || low.contains("no pull requests found") {
            Error::NoSuchItem { number: named.number }
        } else {
            failure(&ran)
        });
    }
    let mut item = parse_item(&ran.out(), which)?;
    // A number is the same on both sides of GitHub, and an issue that is a pull request says so by its address.
    if item.url.contains("/pull/") {
        item.kind = ItemKind::Pull;
    }
    Ok(item)
}

/// The issue that `named` names, as GitHub has it.
pub fn issue_view(root: &Path, named: &Named) -> Result<Item, Error> {
    view_item(root, "issue", named, ItemKind::Issue)
}

/// The pull request that `named` names (not the one of the branch: `pr_for_branch`), as GitHub has it.
pub fn pull_view(root: &Path, named: &Named) -> Result<Item, Error> {
    view_item(root, "pr", named, ItemKind::Pull)
}

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod merge_line_tests;

#[cfg(any(test, test_support))]
mod ssh_alias_tests;

#[cfg(test)]
mod repo_env_tests;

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
        // Mended to the NEW fact (fix132 r5, F17): a network that `gh` cannot reach is `GhUnreachable` and says so in its own sentence (`Offline` is
        // git's and keeps the remote's name out of it), and a rate limit is told as one, with the time when `gh` gives it, and no longer as
        // anything `gh` said. The table of the shapes is `network_tests.rs`.
        assert!(matches!(
            failure(&ran(1, "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com")),
            Error::GhUnreachable { why: crate::gitops::Unreachable::Network, .. }
        ));
        assert!(matches!(
            failure(&ran(1, "GraphQL: API rate limit exceeded for user ID 1")),
            Error::GhUnreachable { why: crate::gitops::Unreachable::RateLimit { wait_secs: None }, .. }
        ));
        assert_eq!(Error::GhMissing.to_string(), "gh is not installed");
        assert_eq!(Error::GhNotSignedIn.to_string(), "gh is not signed in: run gh auth login");
        assert_eq!(Error::NoGithubRemote.to_string(), "this folder has no GitHub remote");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_the_first_on_the_path_that_can_be_run() {
        let dir = std::env::temp_dir().join(format!("cursio-gitops-find-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["first", "second", "extra", "plain"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for folder in ["first", "second", "extra"] {
            crate::testkit::stage::executable(&dir.join(folder).join("gh"), "#!/bin/sh\n");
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

    /// The same lookup on a system where a file is a program by its ending and not by a mode (`os_exec::program_names`): a file that has no ending is not the program, as a
    /// file that has no mode to be run is not on a Unix, and the folders of a path are cut at the letter that system uses.
    #[cfg(windows)]
    #[test]
    fn a_program_is_the_first_on_the_path_that_has_an_ending_it_can_be_run_by() {
        let scratch = crate::testkit::scratch::Scratch::new("gitops-find-program");
        let dir = scratch.create().to_path_buf();
        for folder in ["first", "second", "extra", "plain"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for folder in ["first", "second", "extra"] {
            crate::testkit::stage_windows::batch(&dir.join(folder), "gh", "exit /b 0");
        }
        // A file that is not to be run is not the program.
        fs::write(dir.join("plain/gh"), "text").unwrap();
        let (first, second, plain, extra) = (dir.join("first"), dir.join("second"), dir.join("plain"), dir.join("extra"));
        let path = |dirs: &[&Path]| dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>().join(";");
        assert_eq!(find_program("gh", &path(&[&first, &second]), &[]), Some(first.join("gh.cmd")), "first on the path is run, by the ending it has");
        assert_eq!(find_program("gh", &path(&[&plain, &second, &first]), &[]), Some(second.join("gh.cmd")));
        assert_eq!(find_program("gh", &format!(";{}", first.display()), &[]), Some(first.join("gh.cmd")), "an empty place is skipped");
        assert_eq!(find_program("gh", &path(&[&plain]), &[extra.display().to_string()]), Some(extra.join("gh.cmd")), "then the usual places");
        assert_eq!(find_program("gh", &path(&[&plain]), &[]), None);
        assert_eq!(find_program("gh-not-here", &path(&[&first]), &[]), None);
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
    fn while_a_rebase_goes_gh_is_asked_for_the_branch_by_name_and_otherwise_as_ever() {
        let Some((place, repo)) = project("ghrebase") else { return };
        place.write(&repo, "a.txt", "a");
        place.save(&repo, "one");
        place.gh_says(&view("OPEN", false, "MERGEABLE", "APPROVED", &rollup(&[green("build")])), "", 0);
        let asked = |place: &Place| {
            place.gh_forget();
            assert!(pr_for_branch(&repo).unwrap().is_some());
            place.gh_args().concat()
        };
        let by_name = ["pr", "view", "feature/pill", "--json", FIELDS];
        let as_ever = ["pr", "view", "--json", FIELDS];
        let state = repo.join(".git/rebase-merge");
        // On a branch: nothing is named, and a state folder that was left behind does not make it so.
        assert_eq!(asked(&place), as_ever);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("head-name"), "refs/heads/feature/pill\n").unwrap();
        assert_eq!(asked(&place), as_ever, "HEAD is on a branch: gh finds it itself");
        // On a commit because the rebase waits: the branch that it will put back is the one asked for.
        place.git(&repo, &["checkout", "-q", "--detach"]);
        assert_eq!(asked(&place), by_name);
        // A rebase that began on a commit, and a name that git would take for an option, name no branch.
        for head_name in ["detached HEAD\n", "refs/heads/-f\n"] {
            std::fs::write(state.join("head-name"), head_name).unwrap();
            assert_eq!(asked(&place), as_ever, "{head_name:?}");
        }
        // No rebase, on a commit: as ever.
        std::fs::remove_dir_all(&state).unwrap();
        assert_eq!(asked(&place), as_ever);
    }

    #[test]
    fn the_address_of_a_remote_says_which_github_repository_it_is_or_none() {
        let of = |address: &str| github_repo_of(address).map(|(owner, repo)| format!("{owner}/{repo}"));
        for address in [
            "https://github.com/Acme/Widgets.git",
            "https://github.com/acme/widgets",
            "https://github.com/acme/widgets/",
            "https://user:token@github.com/acme/widgets.git",
            "git@github.com:acme/widgets.git",
            "ssh://git@github.com/acme/widgets.git",
            "git://github.com/acme/widgets.git",
        ] {
            assert_eq!(of(address).as_deref(), Some("acme/widgets"), "{address}");
        }
        for address in [
            "",
            "https://gitlab.com/acme/widgets.git",
            "https://github.com.evil.example/acme/widgets.git",
            "git@gitlab.com:acme/widgets.git",
            "https://github.com/acme",
            "https://github.com/acme/widgets/extra",
            "https://github.com/-acme/widgets",
            "https://github.com/acme/wid gets",
            "https://github.com/acme/widgets@weird",
            "/Users/me/code/widgets",
            "file:///tmp/widgets.git",
        ] {
            assert_eq!(of(address), None, "{address}");
        }
    }

    #[test]
    fn the_github_repositories_of_a_folder_are_those_of_its_remotes_once_each() {
        let Some((place, repo)) = project("ghrepos") else { return };
        assert!(github_repos(&repo).is_empty(), "no remote, no repository");
        place.git(&repo, &["remote", "add", "origin", "https://github.com/Acme/Widgets.git"]);
        place.git(&repo, &["remote", "add", "fork", "git@github.com:me/widgets.git"]);
        place.git(&repo, &["remote", "add", "again", "https://github.com/acme/widgets"]);
        place.git(&repo, &["remote", "add", "lab", "https://gitlab.com/acme/widgets.git"]);
        assert_eq!(github_repos(&repo), [("acme".to_string(), "widgets".to_string()), ("me".to_string(), "widgets".to_string())]);
        assert!(github_repos(&place.dir.join("not-here")).is_empty(), "a folder that is not there has none");
    }

    #[test]
    fn the_remotes_of_a_folder_are_told_by_name_with_the_repository_each_is_and_never_by_address() {
        let Some((place, repo)) = project("ghremotes") else { return };
        assert_eq!(remotes(&repo), Ok(Vec::new()), "a project with no remote has none to tell");
        place.git(&repo, &["remote", "add", "origin", "https://user:s3cret-token@github.com/Acme/Widgets.git"]);
        place.git(&repo, &["remote", "add", "lab", "https://gitlab.com/acme/widgets.git"]);
        place.git(&repo, &["remote", "add", "my.fork", "git@github.com:me/widgets.git"]);
        place.git(&repo, &["remote", "add", "again", "https://github.com/acme/widgets"]);
        let told = remotes(&repo).unwrap();
        let of = |name: &str, github: Option<&str>| RemoteRepo { name: name.to_string(), github: github.map(str::to_string) };
        assert_eq!(
            told,
            [of("origin", Some("acme/widgets")), of("lab", None), of("my.fork", Some("me/widgets")), of("again", Some("acme/widgets"))],
            "in the order of the config, a name with a dot in it whole, and a remote that is not on GitHub with none"
        );
        let said = serde_json::to_string(&told).unwrap();
        assert!(!said.contains("s3cret") && !said.contains('@') && !said.contains("https"), "no address is told, nor what stands before an `@` in one: {said}");
        let (acme, me) = (("acme".to_string(), "widgets".to_string()), ("me".to_string(), "widgets".to_string()));
        assert_eq!(told.iter().map(RemoteRepo::repo).collect::<Vec<_>>(), [Some(acme.clone()), None, Some(me.clone()), Some(acme.clone())]);
        assert_eq!(github_repos(&repo), [acme, me], "the repositories are those, once each");
        let plain = place.dir.join("plain");
        fs::create_dir_all(&plain).unwrap();
        assert_eq!(remotes(&plain), Err(Error::NotARepo), "a folder that is no repository says so and does not say that it has no remote");
        assert_eq!(remotes(&place.dir.join("not-here")), Err(Error::NotARepo));
    }

    #[test]
    fn a_repository_that_another_computer_names_is_read_again_and_words_that_are_not_two_plain_names_are_none() {
        let said = |github: Option<&str>| RemoteRepo { name: "origin".to_string(), github: github.map(str::to_string) }.repo();
        assert_eq!(said(Some("Acme/Widgets")), Some(("acme".to_string(), "widgets".to_string())));
        for odd in ["", "acme", "acme/", "/widgets", "acme/widgets/extra", "evil.example/x@y/z", "-acme/widgets", "acme/wid gets", "acme/widgets?x=1", "https://github.com/acme/widgets"] {
            assert_eq!(said(Some(odd)), None, "{odd:?}");
        }
        assert_eq!(said(None), None);
    }

    #[test]
    fn what_gh_prints_of_the_state_of_an_item_is_kept_in_lower_case_and_missing_is_empty() {
        let issue = parse_item(r#"{"number":12,"title":"t","state":"OPEN"}"#, ItemKind::Issue).unwrap();
        assert_eq!(issue.state, "open");
        let merged = parse_item(r#"{"number":7,"title":"t","state":" MERGED "}"#, ItemKind::Pull).unwrap();
        assert_eq!(merged.state, "merged");
        let older = parse_item(r#"{"number":3,"title":"t"}"#, ItemKind::Pull).unwrap();
        assert_eq!(older.state, "", "an older answer has none");
        let from_a_computer: Item = serde_json::from_str(r#"{"kind":"issue","number":1,"title":"t","body":"","url":"u","labels":[]}"#).unwrap();
        assert_eq!(from_a_computer.state, "", "and a server that does not say it is still read");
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

    fn named_ok(text: &str) -> Named {
        named(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
    }

    #[test]
    fn an_issue_or_pull_request_is_named_by_its_number_or_its_address_and_by_nothing_else() {
        assert_eq!(named_ok("123"), Named { kind: None, number: 123, arg: "123".into() });
        assert_eq!(named_ok("  #45 "), Named { kind: None, number: 45, arg: "45".into() });
        let issue = named_ok("https://github.com/o/r/issues/7");
        assert_eq!((issue.kind, issue.number, issue.arg.as_str()), (Some(ItemKind::Issue), 7, "https://github.com/o/r/issues/7"));
        // What follows the number (a page of it, a comment's anchor, a query) is not carried along: the address is rebuilt.
        let pull = named_ok("https://github.com/o/r/pull/12/files?diff=split#discussion_r5");
        assert_eq!((pull.kind, pull.number, pull.arg.as_str()), (Some(ItemKind::Pull), 12, "https://github.com/o/r/pull/12"));
        assert_eq!(named_ok("https://ghe.example.com/team/tool-x/issues/3").arg, "https://ghe.example.com/team/tool-x/issues/3");
        for bad in [
            "", "   ", "0", "#0", "-1", "--web", "-h", "12a", "1 2", "1234567890", "#", "issue 4", "http://github.com/o/r/issues/1",
            "https://github.com/o/r/issues/", "https://github.com/o/r/issues/x", "https://github.com/o/r/discussions/4",
            "https://github.com/o/issues/4", "https://-evil/o/r/issues/4", "https://github.com/-o/r/issues/4",
            "https://github.com/o/r r/issues/4", "https://github.com/o/r/issues/4\nsecond line", "$(touch x)", "`id`", "4; ls",
            "ftp://github.com/o/r/issues/4", "https://github.com/o/../issues/4",
        ] {
            assert!(named(bad).is_err(), "{bad:?} is not a name for an issue or a pull request");
        }
    }

    const ISSUE: &str = r#"{"body":"It crashes when the file is empty.\n\nSteps: open it.","labels":[{"color":"d73a4a","description":"Something is broken","id":"L1","name":"bug"},{"name":"  "},{"id":"L2","name":"help wanted"}],"number":12,"title":"  Crash on an empty file ","url":"https://github.com/o/r/issues/12"}"#;

    #[test]
    fn what_gh_prints_for_an_issue_is_read_with_its_labels_and_with_the_fields_that_are_missing() {
        let item = parse_item(ISSUE, ItemKind::Issue).unwrap();
        assert_eq!((item.kind, item.number, item.title.as_str()), (ItemKind::Issue, 12, "Crash on an empty file"));
        assert_eq!(item.body, "It crashes when the file is empty.\n\nSteps: open it.", "the body is as it was written");
        assert_eq!((item.url.as_str(), item.labels.as_slice()), ("https://github.com/o/r/issues/12", ["bug".to_string(), "help wanted".to_string()].as_slice()));
        let bare = parse_item(r#"{"number":3,"title":null,"body":null,"labels":null}"#, ItemKind::Pull).unwrap();
        assert_eq!((bare.kind, bare.number, bare.title.as_str(), bare.body.as_str(), bare.url.as_str(), bare.labels.len()), (ItemKind::Pull, 3, "", "", "", 0));
        assert!(matches!(parse_item("not json", ItemKind::Issue), Err(Error::GhFailed { .. })));
        assert!(matches!(parse_item(r#"{"title":"no number"}"#, ItemKind::Issue), Err(Error::GhFailed { .. })));
    }

    #[test]
    fn an_issue_and_a_pull_request_are_asked_of_gh_as_arguments_and_what_goes_wrong_is_said_in_a_line() {
        let Some((place, repo)) = project("ghitem") else { return };
        place.gh_says(ISSUE, "", 0);
        let item = issue_view(&repo, &named_ok("12")).unwrap();
        assert_eq!((item.kind, item.number), (ItemKind::Issue, 12));
        assert_eq!(place.gh_args(), [vec!["issue", "view", "12", "--json", "number,title,body,url,labels,state"]]);
        place.gh_forget();
        let pull = pull_view(&repo, &named_ok("https://github.com/o/r/pull/12?x=1")).unwrap();
        assert_eq!((pull.kind, pull.number), (ItemKind::Pull, 12));
        assert_eq!(place.gh_args(), [vec!["pr", "view", "https://github.com/o/r/pull/12", "--json", "number,title,body,url,labels,state"]]);

        place.gh_says("", "GraphQL: Could not resolve to an issue or pull request with the number of 99. (repository.issue)", 1);
        let missing = issue_view(&repo, &named_ok("99")).unwrap_err();
        assert_eq!(missing, Error::NoSuchItem { number: 99 });
        assert_eq!(missing.to_string(), "GitHub has no issue or pull request #99 for this project");
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(issue_view(&repo, &named_ok("1")), Err(Error::GhNotSignedIn));
        place.gh_says("", "none of the git remotes configured for this repository point to a known GitHub host", 1);
        assert_eq!(pull_view(&repo, &named_ok("1")), Err(Error::NoGithubRemote));
        place.no_gh();
        assert_eq!(issue_view(&repo, &named_ok("1")), Err(Error::GhMissing));
        assert_eq!(pull_view(&place.dir.join("not-here"), &named_ok("1")), Err(Error::NotARepo));
    }
}
