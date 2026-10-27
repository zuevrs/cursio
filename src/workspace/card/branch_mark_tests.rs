//! The mark before `Into main` (b109): every verdict that a plan can have gives exactly one of the five marks, by what the verdict SAYS (a
//! pull request that waits for its checks is a ring, one that conflicts is a disc with `!`, one that fails is a disc in the red), the mark has
//! the colour that the dot had (the token of the verdict's tone, so that the Light look reads as it did), and what is drawn on a disc can be
//! read on it in both looks.

use super::*;
use crate::theme::Theme;

/// What the plan says of a branch that has `pr` (or none, or none that could be asked) and the probe `probe`: the words of its verdict and the
/// mark of that verdict. The graph is the usual one, the Board's door is open.
fn marked(pr: Result<Option<Pr>, Error>, probe: Option<Result<Probe, Error>>) -> (String, Mark) {
    let graph = Ok(graph());
    let plan = plan(&facts(&pr, &graph, probe.as_ref(), true), Some("gh is not signed in.")).expect("a plan");
    let mark = mark(&plan.verdict, &plan.base);
    (plan.verdict.words, mark)
}

/// A verdict as the plan made it (its words and its mark), and the words and the mark that it is said to have.
type Said = ((String, Mark), (&'static str, Mark));

fn clashing_pr(base: &str) -> Pr {
    Pr { mergeable: Mergeable::Conflicting, base: base.into(), ..pr(15, five(CheckState::Passed, 0)) }
}

#[test]
fn each_verdict_the_plan_can_have_is_marked_by_what_it_says_and_none_has_two() {
    let table: Vec<Said> = vec![
        // Nothing holds it back, or it is done: a disc in `done` with a check.
        (marked(ok_pr(pr(12, five(CheckState::Passed, 0))), None), ("ready", Mark::Ready)),
        (marked(ok_pr(Pr { state: PrState::Merged, ..pr(12, Vec::new()) }), None), ("merged", Mark::Ready)),
        (marked(Ok(None), Some(Ok(Probe::Clean { base: "main".into() }))), ("merges cleanly", Mark::Ready)),
        // A pull request that is closed, a branch that was not looked at: a ring in the faint ink.
        (marked(ok_pr(Pr { state: PrState::Closed, ..pr(12, Vec::new()) }), None), ("closed without merging", Mark::Quiet)),
        (marked(Ok(None), None), ("not checked", Mark::Quiet)),
        // A draft waits for nothing from him: b206 (`pr_dot_colour`) mended its row to the new fact (it was a ring in `waiting`, and so was
        // the unclear check below), the quiet grey of every dot.
        (marked(ok_pr(Pr { draft: true, ..pr(17, Vec::new()) }), None), ("draft", Mark::Quiet)),
        // The checks run or something else is waited for: a ring in `waiting`.
        (marked(ok_pr(pr(13, five(CheckState::Pending, 2))), None), ("waiting for checks", Mark::Waiting)),
        (marked(ok_pr(Pr { review: Some(Review::ChangesRequested), ..pr(16, Vec::new()) }), None), ("changes requested", Mark::Waiting)),
        (marked(ok_pr(Pr { review: Some(Review::Required), ..pr(16, Vec::new()) }), None), ("needs a review", Mark::Waiting)),
        // The words of this one say `conflicts` and it is not one: GitHub has not yet looked.
        (marked(ok_pr(Pr { mergeable: Mergeable::Unknown, ..pr(18, Vec::new()) }), None), ("checking for conflicts", Mark::Waiting)),
        (
            marked(ok_pr(Pr { checks: Checks { summary: Summary::Unknown, items: vec![check("x", CheckState::Unknown)] }, ..pr(19, Vec::new()) }), None),
            ("a check is unclear", Mark::Quiet),
        ),
        // Checks that fail: a disc in the red with `!`, one or more.
        (marked(ok_pr(pr(14, five(CheckState::Failed, 3))), None), ("3 checks failing", Mark::Failing)),
        (marked(ok_pr(pr(14, five(CheckState::Failed, 1))), None), ("1 check failing", Mark::Failing)),
        // Conflicts: a disc in `waiting` with `!`, GitHub's word alone (it names the base it is told) or counted by the probe.
        (marked(ok_pr(clashing_pr("main")), None), ("conflicts with main", Mark::Conflicts)),
        (marked(ok_pr(clashing_pr("release")), None), ("conflicts with release", Mark::Conflicts)),
        (marked(ok_pr(clashing_pr("main")), Some(Ok(conflicts(vec![clash("src/a.rs", 1, "ccc3333")])))), ("1 conflict", Mark::Conflicts)),
        (
            marked(ok_pr(clashing_pr("main")), Some(Ok(conflicts(vec![clash("src/a.rs", 1, "ccc3333"), clash("src/b.rs", 2, "ddd4444")])))),
            ("3 conflicts", Mark::Conflicts),
        ),
        (marked(ok_pr(clashing_pr("main")), Some(Ok(conflicts_with(vec![clash("src/a.rs", 1, "ccc3333")], true)))), ("many conflicts", Mark::Conflicts)),
        (marked(Ok(None), Some(Ok(conflicts(vec![clash("src/a.rs", 2, "ccc3333")])))), ("2 conflicts", Mark::Conflicts)),
        // Where GitHub could not be asked the verdict is the branch's own, and so is its mark.
        (marked(Err(Error::GhNotSignedIn), None), ("not checked", Mark::Quiet)),
        (marked(Err(Error::GhNotSignedIn), Some(Ok(Probe::Clean { base: "main".into() }))), ("merges cleanly", Mark::Ready)),
    ];
    for ((words, got), (said, want)) in &table {
        assert_eq!((words.as_str(), got), (*said, want), "the verdict `{said}`");
    }
    // Each of the five is what some verdict is marked with, so none of them is dead.
    for each in [Mark::Ready, Mark::Conflicts, Mark::Failing, Mark::Waiting, Mark::Quiet] {
        assert!(table.iter().any(|((_, got), _)| *got == each), "no verdict has {each:?}");
    }
}

#[test]
fn a_verdict_that_names_a_place_is_a_conflict_and_one_that_only_has_the_word_in_it_is_not() {
    let waiting = |words: &str, conflicts: Option<usize>| Verdict { words: words.into(), tone: Tone::Waiting, conflicts };
    assert_eq!(mark(&waiting("conflicts with main", None), "main"), Mark::Conflicts);
    assert_eq!(mark(&waiting("3 conflicts", Some(3)), "main"), Mark::Conflicts);
    // The words name the base the plan names: another base's words are not these.
    assert_eq!(mark(&waiting("conflicts with main", None), "release"), Mark::Waiting);
    assert_eq!(mark(&waiting("checking for conflicts", None), "main"), Mark::Waiting);
    // The tone decides the rest, whatever the words are.
    assert_eq!(mark(&Verdict { words: "x".into(), tone: Tone::Danger, conflicts: Some(1) }, "main"), Mark::Failing);
    assert_eq!(mark(&Verdict { words: "x".into(), tone: Tone::Done, conflicts: None }, "main"), Mark::Ready);
    assert_eq!(mark(&Verdict { words: "x".into(), tone: Tone::Quiet, conflicts: None }, "main"), Mark::Quiet);
}

#[test]
fn the_mark_has_the_colour_of_the_dot_it_replaces_and_its_check_and_its_bang_can_be_read_on_it_in_both_looks() {
    use crate::theme::{Appearance, contrast};
    for (look, theme, least) in [("light", Theme::new(Appearance::Light), 3.0), ("dark", Theme::new(Appearance::Dark), 2.4)] {
        for (tone, mark) in [(Tone::Done, Mark::Ready), (Tone::Waiting, Mark::Conflicts), (Tone::Danger, Mark::Failing)] {
            let disc = crate::chat_ui::branch_dot(tone, theme);
            // The tokens of the dots, whose contrast as dots was settled: the discs are the same colours.
            let (done, waiting, danger) = (theme.done, theme.waiting, theme.danger);
            assert_eq!(disc, match tone { Tone::Done => done, Tone::Danger => danger, _ => waiting }, "{look}: {mark:?} is the colour of its dot");
            // What is drawn on the disc is what the window draws on a colour (`widgets::on_tint`), and reads at 3 to 1 in the Light look,
            // where the discs are deep, and at 2.4 to 1 (the window's own bar for a picture) in the dark one, where they are light.
            let ink = crate::widgets::on_tint(disc);
            assert!(contrast(ink, disc) >= least, "{look}: the ink of {mark:?} reads at {:.2} to 1 on its disc", contrast(ink, disc));
        }
    }
}
