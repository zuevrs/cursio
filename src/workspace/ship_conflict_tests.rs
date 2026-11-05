//! A pull request that conflicts with its base is not shown as one that is fine (`fix45_pr_conflict_light`). The study `research10_branch_card`
//! drew the fault: the chip in the head of the Changes panel had a green dot and the tooltip `#15 open, all checks passed` for a pull request
//! that GitHub says is `CONFLICTING`, while the Board's card said `Conflicts with main: it cannot be merged yet`. The dot, the line of the tooltip
//! and the words over the list of the checks now go by `Pr::holds`, the one list of what keeps a pull request from being merged, which the
//! Board's Merge reads too. What the chip and its popover draw of it is in `card/ship_conflict_tests.rs`.

use super::*;
use gitops::{Hold, Mergeable, PrState, Review};

const PASSED: (&str, CheckState) = ("build", CheckState::Passed);
const FAILED: (&str, CheckState) = ("test", CheckState::Failed);
const RUNNING: (&str, CheckState) = ("deny", CheckState::Pending);
const UNKNOWN: (&str, CheckState) = ("lint", CheckState::Unknown);

/// A pull request #12 into `main` with the checks `items`, as GitHub last said whether it merges.
fn pull(state: PrState, mergeable: Mergeable, items: &[(&str, CheckState)]) -> gitops::Pr {
    let items = items.iter().map(|(name, state)| Check { name: name.to_string(), state: *state, workflow: None, url: None }).collect();
    gitops::Pr {
        number: 12,
        state,
        url: "https://github.com/o/r/pull/12".into(),
        title: "Rename parse to read_rows".into(),
        draft: false,
        mergeable,
        review: None,
        head: "cursio/rename-api".into(),
        base: "main".into(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

/// One row of `OPEN`: what the case says of itself, its checks, what GitHub says of whether it merges, the dot it must get and its tooltip's line.
type OpenCase = (&'static str, &'static [(&'static str, CheckState)], Mergeable, Light, &'static str);

/// An open pull request for each pair of what its checks come to and what GitHub says of whether it merges: the dot of its chip and the line
/// of its tooltip. Failing checks stay red, a conflict makes everything else amber (also when there are no checks or one that is not known),
/// and GitHub that has not worked it out yet (`Mergeable::Unknown`) is amber where nothing else holds the pull request back (`Hold::Unsure`,
/// `checking for conflicts` in the Branch view). b206 (`pr_dot_colour`, one rule for the dot) mended the two rows of that kind to the new
/// fact: they were green and grey, because this chip did not read what GitHub had not said and the Branch view did.
const OPEN: [OpenCase; 15] = [
    ("every check passed", &[PASSED], Mergeable::Yes, Light::Green, "#12 open, all checks passed"),
    ("every check passed", &[PASSED], Mergeable::Conflicting, Light::Amber, "#12 open, conflicts with main, all checks passed"),
    ("every check passed", &[PASSED], Mergeable::Unknown, Light::Amber, "#12 open, all checks passed"),
    ("a check failed", &[PASSED, FAILED], Mergeable::Yes, Light::Red, "#12 open, 1 check failing"),
    ("a check failed", &[PASSED, FAILED], Mergeable::Conflicting, Light::Red, "#12 open, conflicts with main, 1 check failing"),
    ("a check failed", &[PASSED, FAILED], Mergeable::Unknown, Light::Red, "#12 open, 1 check failing"),
    ("a check runs", &[PASSED, RUNNING], Mergeable::Yes, Light::Amber, "#12 open, 1 check running"),
    ("a check runs", &[PASSED, RUNNING], Mergeable::Conflicting, Light::Amber, "#12 open, conflicts with main, 1 check running"),
    ("a check runs", &[PASSED, RUNNING], Mergeable::Unknown, Light::Amber, "#12 open, 1 check running"),
    ("there are no checks", &[], Mergeable::Yes, Light::Grey, "#12 open, no checks"),
    ("there are no checks", &[], Mergeable::Conflicting, Light::Amber, "#12 open, conflicts with main, no checks"),
    ("there are no checks", &[], Mergeable::Unknown, Light::Amber, "#12 open, no checks"),
    ("a check says what is not known", &[UNKNOWN], Mergeable::Yes, Light::Grey, "#12 open, what the checks say is not known"),
    ("a check says what is not known", &[UNKNOWN], Mergeable::Conflicting, Light::Amber, "#12 open, conflicts with main, what the checks say is not known"),
    ("a check says what is not known", &[UNKNOWN], Mergeable::Unknown, Light::Grey, "#12 open, what the checks say is not known"),
];

#[test]
fn the_dot_of_a_pull_request_that_conflicts_is_amber_whatever_its_checks_say_unless_one_failed_and_then_it_is_red() {
    for (checks, items, mergeable, light, _) in OPEN {
        let pr = pull(PrState::Open, mergeable, items);
        assert_eq!(light_of(&pr), light, "{checks}, GitHub says {mergeable:?}: the dot");
    }
}

#[test]
fn the_tooltip_of_a_pull_request_says_the_conflict_first_and_then_what_the_checks_come_to() {
    for (checks, items, mergeable, _, said) in OPEN {
        let pr = pull(PrState::Open, mergeable, items);
        assert_eq!(pr_said(&pr), said, "{checks}, GitHub says {mergeable:?}: the line");
    }
}

#[test]
fn the_pull_request_of_the_studys_third_state_is_amber_and_says_that_it_conflicts() {
    // `C-s3-wide-dark.png` of the study: five checks that passed and a pull request that GitHub says is CONFLICTING.
    let five = ["build", "test (macos)", "test (linux)", "clippy", "deny"].map(|name| (name, CheckState::Passed));
    let pr = pull(PrState::Open, Mergeable::Conflicting, &five);
    assert_eq!(pr.checks.summary, Summary::Passing);
    assert_eq!(light_of(&pr), Light::Amber, "it was green");
    assert_eq!(pr_said(&pr), "#12 open, conflicts with main, all checks passed", "it said `#12 open, all checks passed`");
    // One that merges cleanly is what green is for, and its line is what it was.
    let clean = pull(PrState::Open, Mergeable::Yes, &five);
    assert_eq!((light_of(&clean), pr_said(&clean).as_str()), (Light::Green, "#12 open, all checks passed"));
}

#[test]
fn a_pull_request_that_is_over_has_no_conflict_to_say_whatever_github_still_says_of_it() {
    // MENDED (b206, `pr_dot_colour`): a merged pull request is `done`, so its dot is green (it was the grey of every pull request that is over,
    // here and nowhere else: the Branch view's dot was `done`); a closed one stays the quiet grey. Neither has a conflict to say.
    for (state, over, light) in [(PrState::Merged, "merged", Light::Green), (PrState::Closed, "closed", Light::Grey)] {
        for mergeable in [Mergeable::Yes, Mergeable::Conflicting, Mergeable::Unknown] {
            let pr = pull(state, mergeable, &[PASSED]);
            assert_eq!(light_of(&pr), light, "{over}, GitHub says {mergeable:?}");
            assert!(!conflicts_with_base(&pr), "{over}, GitHub says {mergeable:?}: nothing is left to merge");
            assert_eq!(pr_said(&pr), format!("#12 {over}, all checks passed"), "{over}, GitHub says {mergeable:?}");
        }
    }
    // Its failing checks do not make it red either.
    assert_eq!(light_of(&pull(PrState::Closed, Mergeable::Conflicting, &[FAILED])), Light::Grey);
}

#[test]
fn a_draft_that_conflicts_says_both() {
    let draft = gitops::Pr { draft: true, ..pull(PrState::Open, Mergeable::Conflicting, &[PASSED, RUNNING]) };
    assert_eq!(pr_said(&draft), "#12 draft, conflicts with main, 1 check running");
    assert_eq!(light_of(&draft), Light::Amber);
    let green = gitops::Pr { draft: true, ..pull(PrState::Open, Mergeable::Conflicting, &[PASSED]) };
    assert_eq!(light_of(&green), Light::Amber, "a draft whose checks passed is not mergeable either");
}

#[test]
fn the_conflict_names_the_branch_the_pull_request_goes_into_and_says_main_when_it_was_not_told() {
    let into_develop = gitops::Pr { base: "develop".into(), ..pull(PrState::Open, Mergeable::Conflicting, &[PASSED]) };
    assert_eq!(pr_said(&into_develop), "#12 open, conflicts with develop, all checks passed");
    assert_eq!(conflict_said(&into_develop), "Conflicts with develop: it cannot be merged yet");
    let unsaid = gitops::Pr { base: String::new(), ..pull(PrState::Open, Mergeable::Conflicting, &[PASSED]) };
    assert_eq!(pr_said(&unsaid), "#12 open, conflicts with main, all checks passed");
    assert_eq!(conflict_said(&unsaid), "Conflicts with main: it cannot be merged yet");
}

#[test]
fn the_sentence_of_a_conflict_is_the_words_of_the_boards_card() {
    // `overview/merge_tests.rs` pins the same line for the card of a task that is done, which says it through `conflict_said` now.
    assert_eq!(conflict_said(&pull(PrState::Open, Mergeable::Conflicting, &[PASSED])), "Conflicts with main: it cannot be merged yet");
}

#[test]
fn only_an_open_pull_request_that_github_says_conflicts_conflicts_whatever_else_holds_it_back() {
    let reviews = [None, Some(Review::Approved), Some(Review::ChangesRequested), Some(Review::Required)];
    for draft in [false, true] {
        for review in reviews {
            for items in [&[PASSED][..], &[PASSED, FAILED], &[PASSED, RUNNING], &[]] {
                let with = |mergeable| gitops::Pr { draft, review, ..pull(PrState::Open, mergeable, items) };
                let said = format!("draft {draft}, review {review:?}, {items:?}");
                assert!(conflicts_with_base(&with(Mergeable::Conflicting)), "{said}");
                assert!(!conflicts_with_base(&with(Mergeable::Yes)), "{said}");
                assert!(!conflicts_with_base(&with(Mergeable::Unknown)), "{said}");
            }
        }
    }
}

#[test]
fn the_chip_is_never_green_for_a_pull_request_that_has_a_conflict_among_what_holds_its_merge_back() {
    // The one list is `Pr::holds`, which the Board's Merge goes by: whatever the checks, the draft or the review, a pull request with
    // `Hold::Conflicts` among its holds has no green dot.
    for draft in [false, true] {
        for mergeable in [Mergeable::Yes, Mergeable::Conflicting, Mergeable::Unknown] {
            for items in [&[PASSED][..], &[PASSED, FAILED], &[PASSED, RUNNING], &[], &[UNKNOWN]] {
                let pr = gitops::Pr { draft, ..pull(PrState::Open, mergeable, items) };
                if light_of(&pr) == Light::Green {
                    assert!(!pr.holds().contains(&Hold::Conflicts), "green with a conflict: draft {draft}, {mergeable:?}, {items:?}");
                }
            }
        }
    }
}
