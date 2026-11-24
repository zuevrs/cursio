//! The state of the pull request of each branch of a project, for the list of sessions: one question to `gh` for all the branches of a project, with the
//! state of each pull request (open, draft, merged or closed). The window alone asks it, so the headless server (which has no list to show it in) does
//! not have it.

use super::Error;
use super::gh::{VIEW, failure, gh};
use serde::Deserialize;
use std::path::Path;

/// What is asked of `gh pr list`: the number, the branch it came from, where it stands, whether it is a draft, whether it comes from another repository
/// (a fork), and where it is on GitHub (its link, for the line of a session's menu that copies it).
const FIELDS: &str = "number,headRefName,state,isDraft,isCrossRepository,url";

/// How many of the newest pull requests, of any state, are read. A branch whose pull request is older than these has no state to show.
const NEWEST: &str = "200";

/// Where a pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PullState {
    Open,
    /// Open, and not ready for review.
    Draft,
    Merged,
    /// Closed without being merged.
    Closed,
}

/// A pull request, as far as the list of sessions needs it (`project_pulls`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub number: u64,
    /// The branch it came from.
    pub head: String,
    pub state: PullState,
    /// Where it is on GitHub, as `gh` printed it: none where `gh` did not say (an older one) or said nothing.
    pub url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawPull {
    number: u64,
    head_ref_name: Option<String>,
    state: Option<String>,
    is_draft: bool,
    is_cross_repository: bool,
    url: Option<String>,
}

/// What `gh pr list --state all --json ...` printed, as the pull requests it says. One that lacks its branch, or says a state that is not one of the four, is
/// left out, and so is one that comes from a fork: a branch of a fork is called what its owner likes (`main`, most often), and a session that is on `main`
/// here has no pull request because of that.
pub fn parse_pulls(printed: &str) -> Result<Vec<Pull>, Error> {
    let raw: Vec<RawPull> =
        serde_json::from_str(printed).map_err(|problem| Error::GhFailed { code: None, output: format!("what gh printed could not be read: {problem}") })?;
    Ok(raw
        .into_iter()
        .filter_map(|one| {
            if one.is_cross_repository {
                return None;
            }
            let head = one.head_ref_name.as_deref()?.trim().to_string();
            if head.is_empty() {
                return None;
            }
            let state = match one.state.as_deref()?.trim().to_ascii_uppercase().as_str() {
                "OPEN" if one.is_draft => PullState::Draft,
                "OPEN" => PullState::Open,
                "MERGED" => PullState::Merged,
                "CLOSED" => PullState::Closed,
                _ => return None,
            };
            Some(Pull { number: one.number, head, state, url: one.url.map(|url| url.trim().to_string()).filter(|url| !url.is_empty()) })
        })
        .collect())
}

/// The newest pull requests of the project that `root` is in (any worktree of it), of every state: one question to GitHub for all its branches.
pub fn project_pulls(root: &Path) -> Result<Vec<Pull>, Error> {
    let ran = gh(root, &["pr", "list", "--state", "all", "--limit", NEWEST, "--json", FIELDS], None, VIEW)?;
    if !ran.ok() {
        return Err(failure(&ran));
    }
    parse_pulls(&ran.out())
}

/// The pull request of `branch` that came last: a branch name that was used again has more than one, and the highest number is the newest.
pub fn pull_of<'a>(list: &'a [Pull], branch: &str) -> Option<&'a Pull> {
    list.iter().filter(|one| one.head == branch).max_by_key(|one| one.number)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::tests::Place;
    use super::*;

    fn one(number: u64, head: &str, state: &str, draft: bool) -> String {
        format!(r#"{{"number":{number},"headRefName":"{head}","state":"{state}","isDraft":{draft},"isCrossRepository":false}}"#)
    }

    #[test]
    fn what_gh_prints_is_read_as_the_four_states_and_an_open_one_that_is_a_draft_is_a_draft() {
        let printed = format!(
            "[{},{},{},{}]",
            one(7, "feat/open", "OPEN", false),
            one(8, "feat/draft", "OPEN", true),
            one(5, "feat/merged", "MERGED", false),
            one(3, "feat/closed", "CLOSED", false)
        );
        let list = parse_pulls(&printed).unwrap();
        let states: Vec<(u64, PullState)> = list.iter().map(|pull| (pull.number, pull.state)).collect();
        assert_eq!(states, [(7, PullState::Open), (8, PullState::Draft), (5, PullState::Merged), (3, PullState::Closed)]);
        assert_eq!(list[0].head, "feat/open");
        assert_eq!(parse_pulls("[]").unwrap(), Vec::new());
    }

    #[test]
    fn a_pull_request_with_no_branch_an_unknown_state_or_from_a_fork_is_left_out_and_not_guessed_at() {
        let printed = r#"[
            {"number":1,"headRefName":"","state":"OPEN"},
            {"number":2,"state":"OPEN"},
            {"number":3,"headRefName":"a","state":"WAITING"},
            {"number":4,"headRefName":"b"},
            {"number":5,"headRefName":"main","state":"OPEN","isCrossRepository":true},
            {"number":6,"headRefName":" c ","state":"open"}
        ]"#;
        let list = parse_pulls(printed).unwrap();
        assert_eq!(list.iter().map(|pull| pull.number).collect::<Vec<_>>(), [6]);
        assert_eq!((list[0].head.as_str(), list[0].state), ("c", PullState::Open), "trimmed, and the word is read in any case");
        // What is not a list is told, not made into none.
        assert!(parse_pulls("not json").is_err() && parse_pulls("{}").is_err());
    }

    #[test]
    fn the_newest_pull_request_of_a_branch_is_the_one_with_the_highest_number_and_a_name_is_taken_whole() {
        let list = parse_pulls(&format!("[{},{},{}]", one(9, "feat/again", "OPEN", false), one(2, "feat/again", "CLOSED", false), one(4, "feat/other", "MERGED", false))).unwrap();
        assert_eq!(pull_of(&list, "feat/again").map(|pull| pull.number), Some(9), "the order gh lists them in is not the order of their making");
        assert_eq!(pull_of(&list, "feat/other").map(|pull| pull.state), Some(PullState::Merged));
        assert_eq!(pull_of(&list, "feat/never"), None);
        assert_eq!(pull_of(&list, "feat/agai"), None, "the whole name, never a part of it");
    }

    #[test]
    fn the_link_of_a_pull_request_is_kept_as_gh_printed_it_and_a_missing_or_empty_one_is_none() {
        let printed = r#"[
            {"number":1,"headRefName":"a","state":"OPEN","url":" https://github.com/o/r/pull/1 "},
            {"number":2,"headRefName":"b","state":"OPEN"},
            {"number":3,"headRefName":"c","state":"OPEN","url":"  "}
        ]"#;
        let list = parse_pulls(printed).unwrap();
        assert_eq!(list[0].url.as_deref(), Some("https://github.com/o/r/pull/1"), "trimmed, and nothing made of it");
        assert_eq!(list[1].url, None, "an older gh, or a field that is not there");
        assert_eq!(list[2].url, None, "an empty link is none");
    }

    #[cfg(unix)]
    #[test]
    fn the_question_to_gh_is_one_list_of_the_newest_of_every_state_and_a_gh_that_says_no_is_told_in_its_own_words() {
        let Some(place) = Place::new("project_pulls") else { return };
        place.fake_gh();
        let repo = place.repo("project");
        place.gh_says(&format!("[{}]", one(12, "feat/login", "MERGED", false)), "", 0);
        let list = project_pulls(&repo).unwrap();
        assert_eq!(list.len(), 1);
        let calls = place.gh_args();
        assert_eq!(calls.len(), 1, "one question for the whole project: {calls:?}");
        assert_eq!(
            calls[0],
            ["pr", "list", "--state", "all", "--limit", "200", "--json", "number,headRefName,state,isDraft,isCrossRepository,url"],
            // Mended to the new fact (b3718): the link is asked for too, in the same one question.
            "every state, the newest 200, and the link of each, in one question"
        );
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert!(matches!(project_pulls(&repo), Err(Error::GhNotSignedIn)), "not signed in is told as it is everywhere");
        place.gh_says("", "none of the git remotes configured for this repository point to a known GitHub host", 1);
        assert!(matches!(project_pulls(&repo), Err(Error::NoGithubRemote)));
        place.no_gh();
        assert!(matches!(project_pulls(&repo), Err(Error::GhMissing)));
        crate::gitops::forget_gh_in_tests();
    }
}
