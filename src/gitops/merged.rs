//! The pull requests that GitHub merged, for the clean-up of a merged Task's Worktree (`worktree::clean`, b872): one question to `gh` for all the
//! Tasks of a project, with the branch of each, the commit that branch stood at, and when GitHub merged it. The window alone asks it, so the
//! headless server (which has no window to clean from) does not have it.

use super::Error;
use super::gh::{VIEW, failure, gh};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What is asked of `gh pr list` for a clean-up: the branch of each merged pull request, the commit it stood at, and when GitHub merged it.
const MERGED_FIELDS: &str = "number,headRefName,headRefOid,baseRefName,mergedAt";

/// How many of the newest merged pull requests are read. A Task whose pull request is older than these is not cleaned by itself: it stays.
const MERGED_NEWEST: &str = "200";

/// A pull request that GitHub merged, as far as a clean-up needs it (`merged_pulls`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merged {
    pub number: u64,
    /// The branch it came from, and the one it went into.
    pub head: String,
    pub base: String,
    /// The commit the branch stood at when it was merged (`headRefOid`): what the merge took. A branch that has a commit this does not have,
    /// has work after the merge.
    pub head_sha: String,
    /// When GitHub merged it, in Unix seconds.
    pub at: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawMerged {
    number: u64,
    head_ref_name: Option<String>,
    head_ref_oid: Option<String>,
    base_ref_name: Option<String>,
    merged_at: Option<String>,
}

/// A word of what `gh` printed, without the blanks round it, and none when it is empty.
fn word(value: &Option<String>) -> Option<String> {
    Some(value.as_deref().unwrap_or("").trim().to_string()).filter(|value| !value.is_empty())
}

/// What `gh pr list --state merged --json ...` printed, as the pull requests it says. One that lacks its branch, its commit or a time that can be
/// read is left out: a clean-up that cannot say when, or what, is not told a guess.
pub fn parse_merged(printed: &str) -> Result<Vec<Merged>, Error> {
    let raw: Vec<RawMerged> = serde_json::from_str(printed)
        .map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })?;
    Ok(raw
        .into_iter()
        .filter_map(|one| {
            let (head, head_sha) = (word(&one.head_ref_name)?, word(&one.head_ref_oid)?);
            let at = crate::limits::rfc3339(&word(&one.merged_at)?)?;
            Some(Merged { number: one.number, head, base: word(&one.base_ref_name).unwrap_or_default(), head_sha, at })
        })
        .collect())
}

/// The newest merged pull requests of the project that `root` is in (any worktree of it): one question to GitHub for all the Tasks of the project.
pub fn merged_pulls(root: &Path) -> Result<Vec<Merged>, Error> {
    let ran = gh(root, &["pr", "list", "--state", "merged", "--limit", MERGED_NEWEST, "--json", MERGED_FIELDS], None, VIEW)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    parse_merged(&ran.out())
}

/// The pull request of `branch` that was merged last: a branch name that was used again has more than one, and the newest is the one that says
/// when the work of this branch went in.
pub fn merged_of<'a>(list: &'a [Merged], branch: &str) -> Option<&'a Merged> {
    list.iter().filter(|one| one.head == branch).max_by_key(|one| one.at)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::tests::Place;
    use super::*;

    fn one(number: u64, head: &str, at: &str) -> String {
        format!(r#"{{"number":{number},"headRefName":"{head}","headRefOid":"{:040x}","baseRefName":"main","mergedAt":"{at}"}}"#, number)
    }

    #[test]
    fn what_gh_prints_for_the_merged_pull_requests_is_read_with_the_time_of_each_merge() {
        let printed = format!("[{},{}]", one(12, "cursio/fix-login", "2026-10-29T08:30:00Z"), one(15, "cursio/docs", "2026-11-01T00:00:00+03:00"));
        let list = parse_merged(&printed).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].number, list[0].head.as_str(), list[0].base.as_str()), (12, "cursio/fix-login", "main"));
        assert_eq!(list[0].head_sha, format!("{:040x}", 12));
        assert_eq!(list[0].at, crate::limits::rfc3339("2026-10-29T08:30:00Z").unwrap());
        assert_eq!(list[1].at, crate::limits::rfc3339("2026-10-31T21:00:00Z").unwrap(), "an offset is the same moment");
        assert_eq!(parse_merged("[]").unwrap(), Vec::new());
    }

    #[test]
    fn a_pull_request_with_no_branch_no_commit_or_no_readable_time_is_left_out_and_not_guessed_at() {
        let printed = r#"[
            {"number":1,"headRefName":"","headRefOid":"abc","mergedAt":"2026-10-29T08:30:00Z"},
            {"number":2,"headRefName":"cursio/a","headRefOid":"","mergedAt":"2026-10-29T08:30:00Z"},
            {"number":3,"headRefName":"cursio/b","headRefOid":"abc","mergedAt":""},
            {"number":4,"headRefName":"cursio/c","headRefOid":"abc","mergedAt":"yesterday"},
            {"number":5,"headRefName":"cursio/d","headRefOid":"abc","mergedAt":null},
            {"number":6,"headRefName":" cursio/e ","headRefOid":" abc ","mergedAt":"2026-10-29T08:30:00Z"}
        ]"#;
        let list = parse_merged(printed).unwrap();
        assert_eq!(list.iter().map(|one| one.number).collect::<Vec<_>>(), [6]);
        assert_eq!((list[0].head.as_str(), list[0].head_sha.as_str(), list[0].base.as_str()), ("cursio/e", "abc", ""), "trimmed");
        // What is not a list is told, not made into none.
        assert!(parse_merged("not json").is_err() && parse_merged("{}").is_err());
    }

    #[test]
    fn the_newest_merge_of_a_branch_is_the_one_that_says_when_and_a_branch_that_was_never_merged_has_none() {
        let list = parse_merged(&format!(
            "[{},{},{}]",
            one(3, "cursio/again", "2026-10-01T00:00:00Z"),
            one(9, "cursio/again", "2026-11-01T00:00:00Z"),
            one(5, "cursio/other", "2026-11-02T00:00:00Z")
        ))
        .unwrap();
        assert_eq!(merged_of(&list, "cursio/again").map(|one| one.number), Some(9), "a name that was used again: the newest merge");
        assert_eq!(merged_of(&list, "cursio/other").map(|one| one.number), Some(5));
        assert_eq!(merged_of(&list, "cursio/never"), None);
        assert_eq!(merged_of(&list, "cursio/agai"), None, "the whole name, never a part of it");
    }

    #[cfg(unix)]
    #[test]
    fn the_question_to_gh_is_one_list_of_the_newest_merged_and_a_gh_that_says_no_is_told_in_its_own_words() {
        let Some(place) = Place::new("merged_pulls") else { return };
        place.fake_gh();
        let repo = place.repo("project");
        place.gh_says(&format!("[{}]", one(12, "cursio/fix-login", "2026-10-29T08:30:00Z")), "", 0);
        let list = merged_pulls(&repo).unwrap();
        assert_eq!(list.len(), 1);
        let calls = place.gh_args();
        assert_eq!(calls.len(), 1, "one question for the whole project: {calls:?}");
        assert_eq!(
            calls[0],
            ["pr", "list", "--state", "merged", "--limit", "200", "--json", "number,headRefName,headRefOid,baseRefName,mergedAt"],
            "the merged ones, the newest 200, and nothing else"
        );
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert!(matches!(merged_pulls(&repo), Err(Error::GhNotSignedIn)), "not signed in is told as it is everywhere");
        place.gh_says("", "none of the git remotes configured for this repository point to a known GitHub host", 1);
        assert!(matches!(merged_pulls(&repo), Err(Error::NoGithubRemote)));
        place.no_gh();
        assert!(matches!(merged_pulls(&repo), Err(Error::GhMissing)));
        crate::gitops::forget_gh_in_tests();
    }
}
