//! The quiet line of the Branch view that says whether the pull request is a draft, and its one button (`DraftRow`): which state has which
//! button, where there is no line at all, and that the line never takes the place of the foot's own button.

use super::*;
use crate::gitops::{Checks, Error, Mergeable};
use serde_json::json;

const NOW: i64 = 1_800_000_000;

fn pr(draft: bool, state: PrState) -> Pr {
    Pr {
        number: 21,
        state,
        url: "https://example.invalid/p/21".into(),
        title: "Keep going after a parse error".into(),
        draft,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/fix-parser".into(),
        base: "main".into(),
        checks: Checks::of(Vec::new()),
        head_sha: String::new(),
    }
}

/// One commit of the branch's own, and the commit where it left `main`.
fn graph() -> Graph {
    let row = |oid: &str, subject: &str, lane: &str, fork: bool| {
        json!({ "oid": oid, "short": oid, "subject": subject, "author": "A", "time": NOW - 600, "lane": lane, "parents": [], "refs": [], "fork": fork })
    };
    let rows = vec![row("aaa1111", "Keep going", "branch", false), row("ccc3333", "Start", "base", true)];
    serde_json::from_value(json!({ "base": "main", "branch": "cursio/fix-parser", "rows": rows, "earlier": 0, "capped": false })).unwrap()
}

fn plan_for(pr: &Result<Option<Pr>, Error>, probe: Option<&Result<Probe, Error>>, merge_door: bool) -> Plan {
    let graph = Ok(graph());
    plan(&Facts { pr: Some(pr), graph: Some(&graph), probe, merge_door, now: NOW }, None).expect("a plan")
}

fn row_of(pr: Pr) -> Option<DraftRow> {
    plan_for(&Ok(Some(pr)), None, false).draft
}

#[test]
fn an_open_draft_offers_mark_ready_and_an_open_pull_request_that_is_ready_for_review_offers_back_to_draft() {
    assert_eq!(row_of(pr(true, PrState::Open)), Some(DraftRow { words: "Draft", button: Button::MarkReady, busy: false }));
    assert_eq!(row_of(pr(false, PrState::Open)), Some(DraftRow { words: "Ready for review", button: Button::BackToDraft, busy: false }));
}

#[test]
fn a_merged_or_a_closed_pull_request_has_no_draft_line_whatever_its_draft_flag_says() {
    for state in [PrState::Merged, PrState::Closed] {
        for draft in [false, true] {
            assert_eq!(row_of(pr(draft, state)), None, "{state:?}, draft {draft}");
        }
    }
}

#[test]
fn there_is_no_draft_line_where_there_is_no_pull_request_or_github_could_not_be_asked() {
    let none = plan_for(&Ok(None), None, false);
    assert!(none.foot.is_some() && none.draft.is_none(), "the offer to make one is there, and no draft line: {none:?}");
    for error in [Error::GhMissing, Error::GhNotSignedIn, Error::NoGithubRemote] {
        let said = plan_for(&Err(error.clone()), None, false);
        assert_eq!(said.draft, None, "{error:?}");
    }
}

#[test]
fn the_draft_line_is_apart_from_the_foot_and_never_takes_the_place_of_its_button() {
    // A draft that clashes with its base: the foot still has the one thing to do with that, and the draft line its own.
    let clashing: Result<Probe, Error> = Ok(serde_json::from_value(json!({
        "state": "conflicts", "base": "main", "hunks": 1, "many": false,
        "files": [{ "path": "a.txt", "hunks": 1, "sides": [{ "line": 1, "branch": "two", "base": "three" }] }],
    }))
    .unwrap());
    let both = plan_for(&Ok(Some(Pr { mergeable: Mergeable::Conflicting, ..pr(true, PrState::Open) })), Some(&clashing), false);
    assert_eq!(both.foot.as_ref().and_then(|foot| foot.button), Some(Button::ResolveConflicts));
    assert_eq!(both.draft.as_ref().map(|row| row.button), Some(Button::MarkReady));
    // A draft with nothing else to say has no foot, as before: the line is not made into one.
    assert_eq!(plan_for(&Ok(Some(pr(true, PrState::Open))), None, true).foot, None);
    // A pull request that nothing holds back keeps its Merge, and can still be sent back to draft.
    let ready = plan_for(&Ok(Some(pr(false, PrState::Open))), None, true);
    assert_eq!(ready.foot.as_ref().and_then(|foot| foot.button), Some(Button::Merge));
    assert_eq!(ready.draft.as_ref().map(|row| row.button), Some(Button::BackToDraft));
}

#[test]
fn the_line_is_counted_in_the_height_that_the_list_under_the_block_is_laid_out_by() {
    let with = plan_for(&Ok(Some(pr(true, PrState::Open))), None, false);
    let mut without = with.clone();
    without.draft = None;
    assert!(height(&with) > height(&without), "the list under the block would stand under the line");
    assert!(card_height(&with) > card_height(&without), "and so would the card of the popover be too short for it");
}

#[test]
fn every_button_has_its_own_name_for_a_script_and_the_two_of_the_draft_line_say_what_they_do() {
    let all = [Button::CreatePullRequest, Button::ResolveConflicts, Button::Merge, Button::MarkReady, Button::BackToDraft];
    let mut names: Vec<&str> = all.iter().map(|button| button.probe()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len(), "{names:?}");
    assert_eq!((Button::MarkReady.label(), Button::BackToDraft.label()), ("Mark ready", "Back to draft"));
}
