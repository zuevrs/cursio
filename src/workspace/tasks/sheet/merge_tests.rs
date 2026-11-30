//! What the sheet before a merge says, line by line, in each state it has; and what the question of an archive says of a task whose pull
//! request GitHub merged. The words are the owner's (the mock of `design10_board_card_acts`), so each is pinned whole.

use super::super::{archive_mode, archive_risky, archive_words_for};
use super::*;
use crate::gitops::{Check, Checks, Mergeable, Pr, PrState, Review};

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.to_string(), state, workflow: None, url: None }
}

/// The pull request of the mock: five checks that passed, which merges cleanly into main.
fn open_pr() -> Pr {
    let checks = ["build", "test", "clippy", "docs", "lint"].map(|name| check(name, CheckState::Passed));
    Pr {
        number: 12,
        state: PrState::Open,
        url: "https://github.com/o/r/pull/12".to_string(),
        title: "Fix the parser".to_string(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/fix-parser".to_string(),
        base: "main".to_string(),
        checks: Checks::of(checks.to_vec()),
        head_sha: String::new(),
    }
}

fn state(changed: usize, alone: usize, ahead: usize) -> worktree::State {
    worktree::State { branch: Some("cursio/fix-parser".to_string()), base: "main".to_string(), changed, ahead, alone, merged: false, ..Default::default() }
}

fn looked(pr: Option<Pr>, state: worktree::State) -> Result<MergeFacts, String> {
    Ok(MergeFacts { pr, state })
}

fn view(pr: Pr, state: worktree::State) -> MergeView {
    merge_view(Some(&looked(Some(pr), state)), "cursio/fix-parser", false)
}

fn said(view: &MergeView) -> Vec<&str> {
    view.lines.iter().map(|(words, _)| words.as_str()).collect()
}

#[test]
fn a_pull_request_that_is_ready_says_what_will_happen_and_its_button_works() {
    let sheet = view(open_pr(), state(0, 0, 3));
    assert_eq!(sheet.title, "Merge #12 into main?");
    assert_eq!(
        said(&sheet),
        [
            "Fix the parser",
            "All 5 checks passed, and it merges cleanly into main.",
            "3 commits of cursio/fix-parser go into main on GitHub as one commit (squash). It is never forced.",
            "The branch and the worktree stay. main in your folder is behind until you pull.",
        ]
    );
    assert_eq!((sheet.button.as_str(), sheet.ready), ("Merge into main", true));
    // The words that tell what is good are told so, and nothing in it is a warning when nothing is wrong.
    assert!(sheet.lines.iter().all(|(_, how)| matches!(how, Line::Plain | Line::Good)));
    // One commit, one check, none.
    let one = view(Pr { checks: Checks::of(vec![check("build", CheckState::Passed)]), ..open_pr() }, state(0, 0, 1));
    assert_eq!(said(&one)[1], "Its one check passed, and it merges cleanly into main.");
    assert_eq!(said(&one)[2], "1 commit of cursio/fix-parser goes into main on GitHub as one commit (squash). It is never forced.");
    let none = view(Pr { checks: Checks::of(Vec::new()), ..open_pr() }, state(0, 0, 0));
    assert_eq!(said(&none)[1], "It has no checks to wait for, and it merges cleanly into main.");
    assert_eq!(said(&none)[2], "The commits of cursio/fix-parser go into main on GitHub as one commit (squash). It is never forced.");
    // The base is the pull request's own.
    let into_dev = view(Pr { base: "develop".to_string(), ..open_pr() }, state(0, 0, 3));
    assert_eq!((into_dev.title.as_str(), into_dev.button.as_str()), ("Merge #12 into develop?", "Merge into develop"));
    assert!(said(&into_dev)[3].starts_with("The branch and the worktree stay. develop in your folder is behind"));
}

#[test]
fn commits_after_the_last_push_and_files_not_committed_are_said_in_a_line_each_and_do_not_hold_the_button() {
    // Five commits, two of them never pushed: three are in the pull request, and the two are said to be out of it.
    let sheet = view(open_pr(), state(3, 2, 5));
    let lines = said(&sheet);
    assert!(lines[2].starts_with("3 commits of cursio/fix-parser go into main"), "{lines:?}");
    assert!(lines.contains(&"2 commits after the last push are not in it."), "{lines:?}");
    assert!(lines.contains(&"3 files in the worktree are not committed."), "{lines:?}");
    assert!(sheet.ready, "the person may want exactly this, and the pull request is what GitHub has");
    assert!(sheet.lines.iter().filter(|(words, _)| words.contains("not in it") || words.contains("not committed")).all(|(_, how)| matches!(how, Line::Warning)));
    let single = view(open_pr(), state(1, 1, 4));
    assert!(said(&single).contains(&"1 commit after the last push is not in it."));
    assert!(said(&single).contains(&"1 file in the worktree is not committed."));
    // Nothing of the kind is said when nothing is the case.
    assert!(!said(&view(open_pr(), state(0, 0, 3))).iter().any(|words| words.contains("last push") || words.contains("not committed")));
}

#[test]
fn each_thing_that_holds_the_pull_request_back_is_a_line_of_its_own_and_holds_the_button() {
    let with = |change: fn(&mut Pr)| {
        let mut pr = open_pr();
        change(&mut pr);
        view(pr, state(0, 0, 3))
    };
    let pending = with(|pr| pr.checks = Checks::of(["a", "b", "c", "d", "e"].map(|name| check(name, if name < "c" { CheckState::Passed } else { CheckState::Pending })).to_vec()));
    let failing = with(|pr| pr.checks = Checks::of(vec![check("build", CheckState::Passed), check("clippy", CheckState::Failed)]));
    let cases: Vec<(&str, MergeView, &str)> = vec![
        ("checks that run", pending, "Not yet: 3 of 5 checks are still running."),
        ("a check that fails", failing, "Not yet: 1 check is failing: clippy. Fix it, and push."),
        ("a conflict", with(|pr| pr.mergeable = Mergeable::Conflicting), "Not yet: it conflicts with main. Open the tab, resolve the conflicts and push."),
        ("a draft", with(|pr| pr.draft = true), "Not yet: it is a draft."),
        ("a review that is awaited", with(|pr| pr.review = Some(Review::Required)), "Not yet: it needs a review first."),
        ("a review that asked for changes", with(|pr| pr.review = Some(Review::ChangesRequested)), "Not yet: a reviewer asked for changes."),
        ("GitHub has not worked it out", with(|pr| pr.mergeable = Mergeable::Unknown), "Not yet: GitHub has not worked out yet whether it merges cleanly."),
        ("merged already", with(|pr| pr.state = PrState::Merged), "#12 is merged already: nothing is left to merge."),
        ("closed", with(|pr| pr.state = PrState::Closed), "#12 was closed without being merged, so there is nothing to merge."),
    ];
    for (why, sheet, line) in cases {
        assert_eq!(sheet.title, "Merge #12 into main?", "{why}");
        assert_eq!(said(&sheet).first().copied(), Some("Fix the parser"), "{why}");
        assert!(said(&sheet).contains(&line), "{why}: {:?}", said(&sheet));
        assert!(!sheet.ready, "{why}: the button is held");
        assert_eq!(sheet.button, "Merge into main", "{why}: it says what it would do, dimmed");
        assert!(!said(&sheet).iter().any(|words| words.contains("go into main on GitHub")), "{why}: nothing says it is about to be merged");
    }
    // Several things at once are a line each, in the order a person is told (checks, a conflict, a review, a draft).
    let both = with(|pr| {
        pr.checks = Checks::of(vec![check("clippy", CheckState::Failed)]);
        pr.mergeable = Mergeable::Conflicting;
    });
    let lines = said(&both);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[1].starts_with("Not yet: 1 check is failing") && lines[2].starts_with("Not yet: it conflicts with main."), "{lines:?}");
}

#[test]
fn a_task_that_has_no_pull_request_is_told_that_cursio_merges_only_a_pull_request() {
    let sheet = merge_view(Some(&looked(None, state(0, 0, 3))), "cursio/fix-parser", false);
    assert_eq!(sheet.title, "Merge cursio/fix-parser into main?");
    assert_eq!(
        said(&sheet),
        ["cursio/fix-parser has no pull request, and Cursio merges only a pull request.", "Ship it first: the Changes panel makes the pull request."]
    );
    assert!(!sheet.ready);
}

#[test]
fn while_it_looks_and_when_it_could_not_the_sheet_says_so_and_holds_the_button() {
    let looking = merge_view(None, "cursio/fix-parser", false);
    assert_eq!(said(&looking), ["Looking at the pull request\u{2026}"]);
    assert!(!looking.ready);
    let failed = merge_view(Some(&Err("gh said: not signed in".to_string())), "cursio/fix-parser", false);
    assert_eq!(said(&failed), ["The pull request did not load: gh said: not signed in"]);
    assert!(!failed.ready && matches!(failed.lines[0].1, Line::Bad));
}

#[test]
fn while_github_is_asked_the_button_says_merging_and_is_not_one_to_press_again() {
    let facts = looked(Some(open_pr()), state(0, 0, 3));
    let waiting = merge_view(Some(&facts), "cursio/fix-parser", true);
    assert_eq!((waiting.button.as_str(), waiting.ready), ("Merging\u{2026}", false));
    assert_eq!(waiting.title, "Merge #12 into main?");
}

#[test]
fn what_stays_after_the_merge_is_said_as_it_is_with_the_cleaning_off_and_with_it_on_for_a_day_or_a_week() {
    let facts = looked(Some(open_pr()), state(0, 0, 3));
    let last = |days: u32| merge_view_for(Some(&facts), "cursio/fix-parser", false, days).lines.last().map(|(words, _)| words.clone()).expect("a last line");
    // Off, which is what a config says unless the setting was turned on (b872): the words that were always there, in the sheet and in the line at the foot.
    assert_eq!(last(0), "The branch and the worktree stay. main in your folder is behind until you pull.");
    assert_eq!(view(open_pr(), state(0, 0, 3)).lines.last().map(|(words, _)| words.as_str()), Some(last(0).as_str()), "the sheet that knows nothing of the setting is the sheet with it off");
    let merged = Pr { state: PrState::Merged, ..open_pr() };
    assert_eq!(merged_told(12, Some(&merged), 0), "#12 was merged into main. The branch and the worktree stay until you archive the task.");
    // On, the worktree is not said to stay for good: it is cleaned away after the days, and only where nothing in it would be lost; the branch stays either way.
    assert_eq!(last(7), "The branch stays. The worktree is cleaned away 7 days after the merge if nothing in it would be lost. main in your folder is behind until you pull.");
    assert_eq!(last(1), "The branch stays. The worktree is cleaned away 1 day after the merge if nothing in it would be lost. main in your folder is behind until you pull.");
    assert_eq!(
        merged_told(12, Some(&merged), 7),
        "#12 was merged into main. The branch stays. The worktree stays for 7 days, or until you archive the task, and is then cleaned away if nothing in it would be lost."
    );
    assert!(merged_told(12, Some(&merged), 1).contains("stays for 1 day, or until"), "{}", merged_told(12, Some(&merged), 1));
    // The two lines that are not about what stays do not change with the setting.
    assert_eq!(merged_told(12, None, 7), merged_told(12, None, 0));
    assert_eq!(merged_told(12, Some(&open_pr()), 7), merged_told(12, Some(&open_pr()), 0));
}

#[test]
fn the_question_of_an_archive_is_calm_for_a_task_whose_pull_request_github_merged_and_is_as_it_was_for_one_that_is_not() {
    // The branch is not an ancestor of main after a squash, and once GitHub deleted it there and git forgot it, its commits are only here.
    let (words, how) = archive_words_for(&state(0, 3, 3), false, Some(12));
    assert_eq!(words, "Merged into main as #12. 3 commits of cursio/fix-parser are only here, and it keeps them.");
    assert!(matches!(how, Line::Good));
    assert_eq!(archive_words_for(&state(0, 1, 1), false, Some(12)).0, "Merged into main as #12. 1 commit of cursio/fix-parser is only here, and it keeps it.");
    assert_eq!(archive_words_for(&state(0, 0, 3), false, Some(12)).0, "Merged into main as #12. Nothing is lost: cursio/fix-parser keeps its commits.");
    assert!(archive_words_for(&state(0, 0, 3), true, Some(12)).0.ends_with("An agent is working in it and will be stopped."));
    // Without GitHub's word the words are the old ones, with the warning.
    let (words, how) = archive_words_for(&state(0, 3, 3), false, None);
    assert_eq!(words, "3 commits exist only here; cursio/fix-parser keeps them.");
    assert!(matches!(how, Line::Warning));
    // What is not committed is lost whatever GitHub merged, and a branch that git itself finds merged says its own words.
    assert_eq!(archive_words_for(&state(2, 0, 3), false, Some(12)).0, "2 uncommitted files will be lost.");
    let in_main = worktree::State { merged: true, ..state(0, 0, 0) };
    assert_eq!(archive_words_for(&in_main, false, Some(12)).0, "All of it is in main: the branch goes too.");
}

#[test]
fn only_uncommitted_files_are_a_risk_for_a_merged_pull_request_and_only_it_lets_commits_that_no_remote_has_go_with_force() {
    assert!(archive_risky(&state(0, 2, 2), None));
    assert!(!archive_risky(&state(0, 2, 2), Some(12)), "GitHub has the work");
    assert!(archive_risky(&state(1, 0, 0), Some(12)), "a file that is not committed is lost whatever GitHub merged");
    assert!(archive_risky(&state(1, 0, 0), None));
    assert!(!archive_risky(&state(0, 0, 3), None));
    assert_eq!(archive_mode(false, &state(0, 0, 3), None), Mode::Remove);
    assert_eq!(archive_mode(false, &state(0, 2, 2), Some(12)), Mode::Merged, "Remove refuses commits that no remote has; the merge says they are in (it was Force, b4546)");
    assert_eq!(archive_mode(false, &state(0, 2, 2), None), Mode::Remove, "without GitHub's word git is left to refuse");
    assert_eq!(archive_mode(false, &state(1, 2, 2), Some(12)), Mode::Remove, "never Force over files that are not committed, unless the person pressed it");
    assert_eq!(archive_mode(true, &state(1, 0, 0), None), Mode::Force);
}

/// What the window asks of git when the person presses the plain button on a task whose pull request GitHub merged. The look at the question is older than the command that the person gave to run before
/// the removal and than whatever an agent writes meanwhile, and `Force` takes everything that is in the folder at that moment: it is the person's own word (the red button, `force`) and nothing else's.
/// What the merge forgives is `Mode::Merged`, which asks git without `--force` (b4546).
#[test]
fn only_the_button_that_says_anyway_is_force_and_what_a_merged_pull_request_forgives_is_the_mode_that_git_checks() {
    for changed in 0..2 {
        for alone in 0..3 {
            for unread in [false, true] {
                for merged_pr in [None, Some(12)] {
                    let state = worktree::State { unread, ..state(changed, alone, alone) };
                    assert_ne!(archive_mode(false, &state, merged_pr), Mode::Force, "{state:?} {merged_pr:?}");
                    assert_eq!(archive_mode(true, &state, merged_pr), Mode::Force, "the person's word is Force, whatever the look said: {state:?} {merged_pr:?}");
                }
            }
        }
    }
    assert_eq!(archive_mode(false, &state(0, 2, 2), Some(12)), Mode::Merged);
}
