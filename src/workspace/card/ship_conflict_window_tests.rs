//! The chip of a pull request in the head of the Changes panel and the popover of its checks, for a pull request that conflicts with its base
//! (`fix45_pr_conflict_light`; the light, the words and the conflict itself are `ship_conflict_tests.rs`, one level up). The study
//! `research10_branch_card` drew the fault in its third state: a green dot, `all checks passed`, and a popover of five green checks with nothing
//! about the conflict that the Board says in so many words.
//!
//! GPUI's test platform draws no pixels that a test can read, so the dot is read from the part that the chip is made with (`chip_dot`, as
//! `rail_ui/run_chip_tests.rs` reads the chip of a run) and the pictures of the real window are the scene's, from the Mac mini. What the window
//! itself does is read here as a person meets it: a click on the chip, and the controls that the next frame drew.

use super::*;
use crate::gitops::{Check, Checks, Mergeable, Pr, PrState, Review};
use crate::theme::schemes;
use crate::workspace::card::scene_tests::settle;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Fill, StyleRefinement, TestAppContext};

const PASSED: CheckState = CheckState::Passed;

/// An open pull request #15 into `main` whose checks have the states `states`, as GitHub last said whether it merges.
fn open(mergeable: Mergeable, states: &[CheckState]) -> Pr {
    let items = states.iter().enumerate().map(|(ix, state)| Check { name: format!("check {ix}"), state: *state, workflow: Some("ci".into()), url: None }).collect();
    Pr {
        number: 15,
        state: PrState::Open,
        url: "https://github.com/example/alpha/pull/15".into(),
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

/// What a part was told, to read it back.
fn told(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

#[test]
fn the_dot_of_the_chip_of_a_pull_request_that_conflicts_is_the_amber_of_checks_that_run_and_not_the_green_of_one_that_merges() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        let dot = |pr: &Pr| told(chip_dot(pr, None, theme)).background;
        // The study's third state: five checks that passed, and GitHub says CONFLICTING.
        // b116 mended this pin to the new fact: a dot is a DOT, so the amber is `waiting` and the green is `done` (the tokens for dots, which
        // the chip has where the Branch view has a plan), and no longer `warn` and `ok`, the pair for WORDS that said a state here before.
        let conflicting = open(Mergeable::Conflicting, &[PASSED; 5]);
        assert_eq!(dot(&conflicting), Some(Fill::from(theme.waiting)), "{name}: five checks passed and a conflict");
        assert_ne!(dot(&conflicting), Some(Fill::from(theme.done)), "{name}: it is not the green of a pull request that merges");
        assert_eq!(dot(&conflicting), dot(&open(Mergeable::Yes, &[PASSED, CheckState::Pending])), "{name}: the amber of checks that run");
        // What it was before is still what it is for the others: green merges, red fails (a conflict does not hide a failed check).
        assert_eq!(dot(&open(Mergeable::Yes, &[PASSED; 5])), Some(Fill::from(theme.done)), "{name}: a pull request that merges cleanly");
        assert_eq!(dot(&open(Mergeable::Conflicting, &[PASSED, CheckState::Failed])), Some(Fill::from(theme.danger)), "{name}: a failed check and a conflict");
    }
}

/// One dot for one state (b116): where the Branch view has no plan the chip paints the pull request's own light, and where it has one the tone
/// of the whole state (`branch_dot`, which also paints the chip over the field of a Thread). For every state that the two ways both read the
/// same way the dot is the same colour, whichever way the window happens to have: a person whose Thread is shown beside the panel and one whose
/// is not look at one pull request. Since b206 (`pr_dot_colour`) there is ONE rule for what the dot says (`branch_view::pr_tone`, which
/// `ship::light_of` reads), so the states that the two ways used to read differently (a merged pull request, one with no checks or with a
/// check that is not known, a draft, one that waits for a review, one that GitHub has not worked out) are in the table too, and
/// `pr_tone_tests.rs` says what each of them comes to.
#[test]
fn the_dot_of_the_chip_is_the_same_colour_with_a_plan_and_without_one_for_a_state_that_both_ways_read_alike() {
    let alike = [
        ("checks that run", open(Mergeable::Yes, &[PASSED, CheckState::Pending])),
        ("five checks that passed and a conflict", open(Mergeable::Conflicting, &[PASSED; 5])),
        ("a failed check", open(Mergeable::Yes, &[PASSED, CheckState::Failed])),
        ("a failed check and a conflict", open(Mergeable::Conflicting, &[PASSED, CheckState::Failed])),
        ("five checks that passed and a clean merge", open(Mergeable::Yes, &[PASSED; 5])),
        ("one that is merged", Pr { state: PrState::Merged, ..open(Mergeable::Yes, &[PASSED; 5]) }),
        ("one that is closed", Pr { state: PrState::Closed, ..open(Mergeable::Yes, &[PASSED; 5]) }),
        ("one with no checks", open(Mergeable::Yes, &[])),
        ("one whose check is not known", open(Mergeable::Yes, &[CheckState::Unknown])),
        ("a draft whose checks passed", Pr { draft: true, ..open(Mergeable::Yes, &[PASSED; 5]) }),
        ("one that waits for a review", Pr { review: Some(Review::Required), ..open(Mergeable::Yes, &[PASSED; 5]) }),
        ("one that GitHub has not worked out", open(Mergeable::Unknown, &[PASSED; 5])),
    ];
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for (what, pr) in &alike {
            let said = crate::workspace::card::branch_view::chip(Some(&Ok(Some(pr.clone()))), None).expect("a pull request has a chip");
            let tone = said.tone.unwrap_or_else(|| panic!("{}: the chip of {what} has a dot", scheme.name));
            let without_plan = told(chip_dot(pr, None, theme)).background;
            assert_eq!(
                without_plan,
                Some(Fill::from(crate::chat_ui::branch_dot(tone, theme))),
                "{}: {what}: the dot without a plan is the dot of the tone {tone:?} that the plan gives it",
                scheme.name
            );
            assert_eq!(without_plan, told(chip_dot(pr, Some(tone), theme)).background, "{}: {what}: with the plan's tone it is the same dot", scheme.name);
        }
    }
}

#[test]
fn the_line_over_the_checks_is_the_boards_words_in_warn_and_only_for_a_pull_request_that_conflicts() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        let line = conflict_line(&open(Mergeable::Conflicting, &[PASSED; 5]), theme).unwrap_or_else(|| panic!("{name}: a pull request that conflicts has its line"));
        assert_eq!(told(line).text.color, Some(theme.warn), "{name}: the colour of a state said in words, and not the dot's `waiting`");
        for (what, pr) in [
            ("one that merges cleanly", open(Mergeable::Yes, &[PASSED; 5])),
            ("one that GitHub has not worked out", open(Mergeable::Unknown, &[PASSED; 5])),
            ("one that is merged", Pr { state: PrState::Merged, ..open(Mergeable::Conflicting, &[PASSED; 5]) }),
        ] {
            assert!(conflict_line(&pr, theme).is_none(), "{name}: {what} has no line");
        }
    }
}

/// The window of the test platform with one pane and the panel of the files open at the right, and `pr` as what GitHub last said of the branch.
/// The panel follows the folder that it already follows and has no tree, so nothing here asks git or GitHub (a poll would put what it found in
/// the place of `pr`, and a panel that goes to look for the folder of the pane builds a tree of it and starts again), and a click on the chip
/// is the click that a person makes, which asks for nothing either.
fn panel_with(cx: &mut TestAppContext, pr: Pr) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.prs.last = Some(Ok(Some(pr)));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    // The panel comes in over 200 ms of the motion clock, and its head has the chip only at the width it has when it is all there.
    settle(cx, handle);
    let (panels, has_pr) = view.read_with(cx, |ws, _| (ws.describe_panels(), ws.files.card.ship.pr().is_some()));
    assert!(has_pr, "the panel was told of the pull request and does not have it after the first frames; {panels}");
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_click_on_the_chip_of_a_pull_request_that_conflicts_opens_the_checks_with_one_line_about_the_conflict_over_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel_with(cx, open(Mergeable::Conflicting, &[PASSED; 5]));
    let head = spots(cx, handle, "ship-");
    let panels = view.read_with(cx, |ws, _| ws.describe_panels());
    let panel = spots(cx, handle, "files-");
    assert!(
        head.contains_key("ship-chip"),
        "the chip is in the head of the panel; what is drawn of it: {:?}, of the panel: {:?}; {panels}",
        head.keys().collect::<Vec<_>>(),
        panel.keys().collect::<Vec<_>>()
    );
    assert!(!head.contains_key("ship-ci-conflict"), "the checks are not open: there is no line yet");
    click(cx, handle, "ship-", "ship-chip");
    assert!(view.read_with(cx, |ws, _| ws.files.card.ship.chip), "a click on the chip opens the checks");
    let popover = spots(cx, handle, "ship-ci");
    let line = popover.get("ship-ci-conflict").unwrap_or_else(|| panic!("the popover has the line of the conflict; what is drawn: {:?}", popover.keys().collect::<Vec<_>>()));
    let first = popover.get("ship-ci-check-0").expect("the first of the five checks is drawn");
    assert!(popover.contains_key("ship-ci-check-4"), "all five checks are listed under it");
    // ONE line, over the list of the checks and not among them or under them: its bottom edge is above the top of the first check.
    assert!(line[1] + line[3] <= first[1] + 0.5, "the line {line:?} is over the first check {first:?}");
    assert!(line[3] > 0.0 && line[2] > 0.0, "the line has room: {line:?}");
    // And no button with it: the popover has the controls that it had (the five checks, when GitHub was asked, Refresh and Open) and the line, and the row that opens the sheet where the
    // pull request is edited, which the popover has for every pull request since it can be edited in the window (this list follows that new row).
    let names: Vec<&str> = popover.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "ship-ci-check-0",
            "ship-ci-check-1",
            "ship-ci-check-2",
            "ship-ci-check-3",
            "ship-ci-check-4",
            "ship-ci-checked",
            "ship-ci-conflict",
            "ship-ci-edit",
            "ship-ci-open",
            "ship-ci-refresh"
        ]
    );
}

#[gpui_kit::test]
fn the_popover_of_a_pull_request_that_merges_cleanly_has_no_line_about_a_conflict(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel_with(cx, open(Mergeable::Yes, &[PASSED; 5]));
    assert!(spots(cx, handle, "ship-").contains_key("ship-chip"), "the chip is in the head of the panel");
    click(cx, handle, "ship-", "ship-chip");
    let popover = spots(cx, handle, "ship-ci");
    assert!(popover.contains_key("ship-ci-check-0"), "the checks are open; what is drawn: {:?}", popover.keys().collect::<Vec<_>>());
    assert!(!popover.contains_key("ship-ci-conflict"), "it merges: nothing is said of a conflict");
}

#[gpui_kit::test]
fn a_pull_request_that_fails_and_conflicts_has_its_failed_check_and_the_line_too(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel_with(cx, open(Mergeable::Conflicting, &[PASSED, PASSED, CheckState::Failed]));
    click(cx, handle, "ship-", "ship-chip");
    let drawn = spots(cx, handle, "ship-");
    assert!(drawn.contains_key("ship-ci-conflict"), "the conflict is said whatever the checks say; what is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
    assert!(drawn.contains_key("ship-check-send-2"), "the button of the failed check is where it was; what is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
}
