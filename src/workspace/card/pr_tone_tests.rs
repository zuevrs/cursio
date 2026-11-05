//! One rule for the colour of a pull request's dot (`pr_dot_colour`, b206). The chip over the field of a Thread, the head of the Branch view and the
//! chip of the Changes panel (which draws `ship::light_of` where the branch has no plan to read) were coloured by two rules that agreed for a failed
//! check, running checks and a conflict and parted for a merged pull request, one with no checks or with checks that are not known, a draft, one that
//! waits for a review and one that GitHub has not yet worked out. They all read `pr_tone` now. Each row of the table is a test of its own; the comment
//! over it says what the panel and what the Branch view said before, so a reader sees what moved (`report.md` has the same table).
//!
//! The colours (his form of 2026-10-27, `pr_dot_colour`): a draft, a pull request that has no checks and one whose checks are not known are the QUIET
//! grey (the faint ink that an idle thing has; they wait for nothing from him); running checks, a review that is waited for, a conflict and GitHub
//! that has not yet said whether it merges are `waiting`; a merged pull request is `done`, and so is one whose checks passed that nothing holds back;
//! a failed check is `danger`; a closed pull request is the quiet grey.

use super::*;
use crate::gitops::{Check, CheckState, Checks, Mergeable, Review};
use crate::theme::{Theme, schemes};
use crate::workspace::ship::{Light, light_of};
use CheckState::{Failed, Passed, Pending, Unknown};

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.into(), state, workflow: None, url: None }
}

/// Pull request 12 into `main`: open, not a draft, merging cleanly, no review asked for, with a check for each of `states`. A row changes only
/// what it names.
fn open(states: &[CheckState]) -> Pr {
    let items = states.iter().enumerate().map(|(ix, state)| check(&format!("job {ix}"), *state)).collect();
    Pr {
        number: 12,
        state: PrState::Open,
        url: "https://example.invalid/p/12".into(),
        title: "Rename parse to read".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/rename".into(),
        base: "main".into(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

/// What each place that draws the dot of `pr` says it is, as a tone: the rule itself, the chip over the field, the head of the Branch view's block
/// and the light of the chip of the Changes panel.
fn dots(pr: &Pr) -> [Tone; 4] {
    let said: Result<Option<Pr>, crate::gitops::Error> = Ok(Some(pr.clone()));
    let chip = chip(Some(&said), None).and_then(|chip| chip.tone).expect("the chip of a pull request has a dot");
    let plan = with_pull_request(pr, None, None, false, 0).tone;
    let light = match light_of(pr) {
        Light::Green => Tone::Done,
        Light::Amber => Tone::Waiting,
        Light::Red => Tone::Danger,
        Light::Grey => Tone::Quiet,
    };
    [pr_tone(pr), chip, plan, light]
}

/// A row: the pull request, and the one tone that all four places come to.
macro_rules! row {
    ($name:ident, $pr:expr, $tone:expr) => {
        #[test]
        fn $name() {
            let pr = $pr;
            let want: Tone = $tone;
            assert_eq!(dots(&pr), [want; 4], "[rule, chip over the field, head of the Branch view, light of the panel's chip] of {pr:?}");
        }
    };
}

// ---- what the two rules already agreed on ------------------------------------------------------------------------------------

// Before: panel red, Branch view `danger`.
row!(a_failed_check_is_danger, open(&[Passed, Failed]), Tone::Danger);
// Before: panel amber, Branch view `waiting`.
row!(running_checks_are_waiting, open(&[Passed, Pending]), Tone::Waiting);
// Before: panel green, Branch view `done`.
row!(checks_that_passed_with_nothing_holding_it_back_are_done, open(&[Passed, Passed]), Tone::Done);
// Before: panel amber, Branch view `waiting`.
row!(a_conflict_is_waiting, Pr { mergeable: Mergeable::Conflicting, ..open(&[Passed]) }, Tone::Waiting);
// Before: panel red, Branch view `danger` (a failed check is the first hold, and the loudest).
row!(a_conflict_and_a_failed_check_are_danger, Pr { mergeable: Mergeable::Conflicting, ..open(&[Failed]) }, Tone::Danger);
// Before: panel grey, Branch view `quiet`.
row!(a_closed_pull_request_is_the_quiet_grey, Pr { state: PrState::Closed, ..open(&[Passed]) }, Tone::Quiet);
// Before: panel red, Branch view `danger`.
row!(a_draft_whose_check_failed_is_danger, Pr { draft: true, ..open(&[Failed]) }, Tone::Danger);
// Before: panel amber, Branch view `waiting`.
row!(a_draft_whose_checks_run_is_waiting, Pr { draft: true, ..open(&[Pending]) }, Tone::Waiting);
// Before: panel amber, Branch view `waiting`.
row!(a_draft_that_conflicts_is_waiting, Pr { draft: true, mergeable: Mergeable::Conflicting, ..open(&[Passed]) }, Tone::Waiting);

// ---- what was two rules ------------------------------------------------------------------------------------------------------

// Before: panel GREY (a pull request that is over was grey whatever it was), Branch view `done`.
row!(a_merged_pull_request_is_done, Pr { state: PrState::Merged, ..open(&[Passed]) }, Tone::Done);
// Before: panel grey, Branch view `done` (`ready to merge`: nothing holds it back). His rule: a pull request with no checks has nothing to say.
row!(a_pull_request_with_no_checks_is_the_quiet_grey, open(&[]), Tone::Quiet);
// Before: panel grey, Branch view `waiting` (`a check is unclear`).
row!(a_check_that_is_not_known_is_the_quiet_grey, open(&[Unknown]), Tone::Quiet);
// Before: panel GREEN, Branch view `waiting` (`draft`).
row!(a_draft_whose_checks_passed_is_the_quiet_grey, Pr { draft: true, ..open(&[Passed]) }, Tone::Quiet);
// Before: panel grey, Branch view `waiting`.
row!(a_draft_with_no_checks_is_the_quiet_grey, Pr { draft: true, ..open(&[]) }, Tone::Quiet);
// Before: panel grey, Branch view `waiting`.
row!(a_draft_whose_check_is_not_known_is_the_quiet_grey, Pr { draft: true, ..open(&[Unknown]) }, Tone::Quiet);
// Before: panel GREEN (a review was not looked at), Branch view `waiting` (`needs a review`).
row!(a_review_that_is_waited_for_is_waiting, Pr { review: Some(Review::Required), ..open(&[Passed]) }, Tone::Waiting);
// Before: panel GREEN, Branch view `waiting` (`changes requested`).
row!(changes_that_were_asked_for_are_waiting, Pr { review: Some(Review::ChangesRequested), ..open(&[Passed]) }, Tone::Waiting);
// Before: panel amber (a conflict), Branch view `waiting` (its first hold, the unclear check, was `waiting` as every hold but a failure was). The
// unclear check is quiet now, and a conflict that stands beside it is not hidden by it: the loudest hold sets the colour.
row!(a_conflict_beside_a_check_that_is_not_known_is_waiting_and_not_the_quiet_grey, Pr { mergeable: Mergeable::Conflicting, ..open(&[Unknown]) }, Tone::Waiting);
// Before: panel GREEN (it did not read what GitHub had not said), Branch view `waiting` (`checking for conflicts`).
row!(github_not_yet_saying_whether_it_merges_is_waiting, Pr { mergeable: Mergeable::Unknown, ..open(&[Passed]) }, Tone::Waiting);
// Before: panel grey, Branch view `waiting`.
row!(github_not_yet_saying_whether_it_merges_is_waiting_without_checks_too, Pr { mergeable: Mergeable::Unknown, ..open(&[]) }, Tone::Waiting);

// ---- the rule as a whole -----------------------------------------------------------------------------------------------------

#[test]
fn no_pull_request_has_two_colours_whichever_place_draws_it() {
    let sets: [&[CheckState]; 6] = [&[], &[Passed], &[Passed, Failed], &[Passed, Pending], &[Unknown], &[Passed, Unknown]];
    let mut seen = std::collections::BTreeSet::new();
    for state in [PrState::Open, PrState::Merged, PrState::Closed] {
        for draft in [false, true] {
            for mergeable in [Mergeable::Yes, Mergeable::Conflicting, Mergeable::Unknown] {
                for review in [None, Some(Review::Required), Some(Review::ChangesRequested), Some(Review::Approved)] {
                    for states in sets {
                        let pr = Pr { state, draft, mergeable, review, ..open(states) };
                        let dots = dots(&pr);
                        assert!(dots.iter().all(|dot| *dot == dots[0]), "{pr:?}: [rule, chip, head, light] = {dots:?}");
                        seen.insert(format!("{:?}", dots[0]));
                    }
                }
            }
        }
    }
    assert_eq!(seen.len(), 4, "every one of the four tones is what some pull request comes to: {seen:?}");
}

#[test]
fn the_words_of_the_chip_and_its_dot_come_from_the_same_hold() {
    // The first hold of this one is the unclear check, which is quiet; the conflict beside it is what a person can settle, so the chip says it.
    let said: Result<Option<Pr>, crate::gitops::Error> = Ok(Some(Pr { mergeable: Mergeable::Conflicting, ..open(&[Unknown]) }));
    let chip = chip(Some(&said), None).expect("a chip");
    assert_eq!((chip.words.as_str(), chip.tone), ("#12 \u{b7} conflicts with main", Some(Tone::Waiting)));
    // Where the first hold is the loudest, as it always was but for a failure after nothing, nothing moved: a failure comes first and says itself.
    let said: Result<Option<Pr>, crate::gitops::Error> = Ok(Some(Pr { mergeable: Mergeable::Conflicting, draft: true, ..open(&[Failed]) }));
    let chip = chip_of(&said);
    assert_eq!((chip.words.as_str(), chip.tone), ("#12 \u{b7} 1 check failing", Some(Tone::Danger)));
    // A pull request with no checks still says that it is ready: the words are about what holds it back, the dot is about what it has to say.
    let said: Result<Option<Pr>, crate::gitops::Error> = Ok(Some(open(&[])));
    let chip = chip_of(&said);
    assert_eq!((chip.words.as_str(), chip.tone), ("#12 \u{b7} ready to merge", Some(Tone::Quiet)));
}

fn chip_of(said: &Result<Option<Pr>, crate::gitops::Error>) -> BranchChip {
    chip(Some(said), None).expect("a chip")
}

#[test]
fn the_quiet_grey_is_the_faint_ink_that_an_idle_thing_has_in_every_look() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(crate::chat_ui::branch_dot(Tone::Quiet, theme), theme.text_faint, "{}", scheme.name);
        // A draft is that grey, and is not one of the three colours that ask something of him.
        for loud in [Tone::Waiting, Tone::Done, Tone::Danger] {
            assert_ne!(crate::chat_ui::branch_dot(Tone::Quiet, theme), crate::chat_ui::branch_dot(loud, theme), "{}: {loud:?}", scheme.name);
        }
    }
}

#[test]
fn the_loudest_hold_leads_and_the_first_of_equals_does() {
    let failing = Hold::Failing { count: 1, names: vec!["test".into()] };
    // A failure, then what is waited for or settled, then what asks nothing, whatever the order they are listed in.
    assert_eq!(leading(&[Hold::Unclear, Hold::Conflicts]), Some(&Hold::Conflicts));
    assert_eq!(leading(&[Hold::Draft, Hold::ReviewRequired]), Some(&Hold::ReviewRequired));
    assert_eq!(leading(&[Hold::Conflicts, failing.clone()]), Some(&failing));
    // Equals: the first of them, as `Pr::holds` lists them (the checks first).
    assert_eq!(leading(&[Hold::Pending { running: 1, total: 2 }, Hold::Conflicts]), Some(&Hold::Pending { running: 1, total: 2 }));
    assert_eq!(leading(&[Hold::Unclear, Hold::Draft]), Some(&Hold::Unclear));
    assert_eq!(leading(&[]), None);
}
