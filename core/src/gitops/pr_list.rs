//! The one reader of `gh pr list`, for the questions that are asked GitHub of the pull requests of a project: which of them GitHub merged, for the clean-up of a merged Task's Worktree (`merged.rs`),
//! where the pull request of each branch stands, for the list of sessions (`pulls.rs`), and which are new, for the Automations that wait on GitHub (`pr_events.rs`, which the session server asks too). The command line,
//! the way what `gh` printed is read, and what a `gh` that is missing, not signed in, or in a folder with no GitHub remote is told as are here, once: a reader says which pull requests it wants and which fields of each,
//! and makes what it needs of the rows.

use super::gh::{RawCheck, VIEW, failure, gh};
use super::{Error, Ran};
use serde::Deserialize;
use std::path::Path;

/// How many of the newest pull requests are read: one that is older than these has nothing said of it.
const NEWEST: &str = "200";

/// What a reader asks of `gh pr list`: the pull requests in this state (`open`, `merged` or `all`) and these fields of each (`--json`), narrowed by what `gh` itself understands
/// (`--author @me`, `--search review-requested:@me`: GitHub says who `@me` is, so nobody's name is read or sent from here), or not narrowed at all (`&[]`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Ask {
    pub state: &'static str,
    pub fields: &'static str,
    pub narrow: &'static [&'static str],
}

/// How `gh` is run: with the words that come after its name, and what it came to. The `gh` of this machine in the folder of a project is `here`; a test gives another.
pub(super) type RunGh<'a> = &'a dyn Fn(&[&str]) -> Result<Ran, Error>;

/// A pull request as `gh pr list --json` prints it, with every field that either reader asks for: a field that was not asked for is not there, and reads as nothing.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Row {
    pub number: u64,
    pub head_ref_name: Option<String>,
    pub head_ref_oid: Option<String>,
    pub base_ref_name: Option<String>,
    pub merged_at: Option<String>,
    pub state: Option<String>,
    pub is_draft: bool,
    pub is_cross_repository: bool,
    pub url: Option<String>,
    /// The checks of the commit the pull request stands at, as `gh pr view` lists them too (read by `gh::checks_of`).
    pub status_check_rollup: Option<Vec<RawCheck>>,
}

/// The rows that `gh pr list --json` printed. What is not a list is told, not made into none.
pub(super) fn read(printed: &str) -> Result<Vec<Row>, Error> {
    serde_json::from_str(printed).map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })
}

/// What `gh pr list` printed of the newest pull requests that `ask` says, to be read with `read`: `gh` is run once, and what it says when it cannot answer is
/// told as it is everywhere (`failure`).
pub(super) fn printed(ask: Ask, run: RunGh) -> Result<String, Error> {
    let mut words = vec!["pr", "list", "--state", ask.state, "--limit", NEWEST];
    words.extend(ask.narrow);
    words.extend(["--json", ask.fields]);
    let ran = run(words.as_slice())?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    Ok(ran.out())
}

/// The `gh` of this machine, run in the project that `root` is in (any worktree of it).
pub(super) fn here(root: &Path) -> impl Fn(&[&str]) -> Result<Ran, Error> + '_ {
    move |args| gh(root, args, None, VIEW)
}

#[cfg(test)]
mod tests {
    use super::super::{merged, pulls};
    use super::*;
    use std::cell::RefCell;

    /// One pull request as `gh pr list --json` prints it when every field is asked for.
    fn one(number: u64, head: &str, state: &str, merged_at: Option<&str>) -> String {
        let at = merged_at.map_or("null".to_string(), |at| format!("\"{at}\""));
        format!(
            r#"{{"number":{number},"headRefName":"{head}","headRefOid":"{number:040x}","baseRefName":"main","mergedAt":{at},"state":"{state}","isDraft":false,"isCrossRepository":false,"url":"https://github.com/o/r/pull/{number}"}}"#
        )
    }

    /// A `gh` that says what it was made to say whatever it is asked, and keeps the words it was run with.
    struct StandIn {
        code: i32,
        out: String,
        err: String,
        calls: RefCell<Vec<String>>,
    }

    impl StandIn {
        fn says(code: i32, out: &str, err: &str) -> StandIn {
            StandIn { code, out: out.to_string(), err: err.to_string(), calls: RefCell::new(Vec::new()) }
        }

        fn run(&self, words: &[&str]) -> Result<Ran, Error> {
            self.calls.borrow_mut().push(words.join(" "));
            Ok(Ran { code: Some(self.code), signal: None, stdout: self.out.clone().into_bytes(), stderr: self.err.clone().into_bytes(), cut: false })
        }
    }

    #[test]
    fn both_readers_get_the_same_rows_from_the_same_gh_and_a_gh_that_cannot_answer_is_told_the_same_way_to_both() {
        let list = format!(
            "[{},{},{}]",
            one(12, "cursio/fix-login", "MERGED", Some("2026-10-29T08:30:00Z")),
            one(13, "cursio/wip", "OPEN", None),
            one(9, "cursio/old", "CLOSED", None)
        );
        let gh = StandIn::says(0, &list, "");
        let merged_rows = merged::merged_by(&|words| gh.run(words)).unwrap();
        let pull_rows = pulls::pulls_by(&|words| gh.run(words)).unwrap();
        let merged_ones: Vec<(u64, &str)> = merged_rows.iter().map(|one| (one.number, one.head.as_str())).collect();
        let pull_ones: Vec<(u64, &str)> = pull_rows.iter().filter(|one| one.state == pulls::PullState::Merged).map(|one| (one.number, one.head.as_str())).collect();
        assert_eq!(merged_ones, [(12, "cursio/fix-login")], "the clean-up has the merged one");
        assert_eq!(pull_ones, merged_ones, "and the list of sessions has the same row: the same number and the same branch");
        assert_eq!(pull_rows.iter().map(|one| one.number).collect::<Vec<_>>(), [12, 13, 9], "the rest of what it holds is of every state, as the second reader asks for");
        let calls = gh.calls.borrow();
        assert_eq!(calls.len(), 2, "one run of gh for each question: {calls:?}");
        assert!(calls.iter().all(|call| call.starts_with("pr list --state ") && call.contains(" --limit 200 --json ")), "one command line for both: {calls:?}");
        // What is not a list is told by both, and not made into none.
        let broken = StandIn::says(0, "{}", "");
        assert!(matches!(merged::merged_by(&|words| broken.run(words)), Err(Error::GhFailed { .. })));
        assert!(matches!(pulls::pulls_by(&|words| broken.run(words)), Err(Error::GhFailed { .. })));
        // A gh that cannot answer is told in the same words to both: not signed in, no GitHub remote, and no gh at all.
        let signed_out = StandIn::says(4, "", "To get started with GitHub CLI, please run:  gh auth login");
        assert!(matches!(merged::merged_by(&|words| signed_out.run(words)), Err(Error::GhNotSignedIn)));
        assert!(matches!(pulls::pulls_by(&|words| signed_out.run(words)), Err(Error::GhNotSignedIn)));
        let no_remote = StandIn::says(1, "", "none of the git remotes configured for this repository point to a known GitHub host");
        assert!(matches!(merged::merged_by(&|words| no_remote.run(words)), Err(Error::NoGithubRemote)));
        assert!(matches!(pulls::pulls_by(&|words| no_remote.run(words)), Err(Error::NoGithubRemote)));
        assert!(matches!(merged::merged_by(&|_| Err(Error::GhMissing)), Err(Error::GhMissing)));
        assert!(matches!(pulls::pulls_by(&|_| Err(Error::GhMissing)), Err(Error::GhMissing)));
    }
}
