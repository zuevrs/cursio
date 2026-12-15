//! What the Branch view says, as data: the four states of the chip and its words, when there is no chip, the one button of each state and
//! that `Merge` is never there while anything holds the pull request back.

use super::*;
use crate::gitops::{Check, CheckState, Checks, Error, Graph, Mergeable, Review};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.into(), state, workflow: None, url: None }
}

fn pr(number: u64, checks: Vec<Check>) -> Pr {
    Pr {
        number,
        state: PrState::Open,
        url: format!("https://example.invalid/p/{number}"),
        title: "Rename parse to read".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/rename".into(),
        base: "main".into(),
        checks: Checks::of(checks),
        head_sha: String::new(),
    }
}

fn five(state: CheckState, running: usize) -> Vec<Check> {
    (0..5).map(|ix| check(&format!("job {ix}"), if ix < running { state } else { CheckState::Passed })).collect()
}

/// A graph as the CLI prints it (the types of its rows are not named outside `gitops`, so a test says what the JSON says): each row is its
/// commit, how long ago it was written, its lane and whether it is where the lanes parted.
fn graph_from(rows: &[(&str, &str, i64, &str, bool)], earlier: usize, capped: bool) -> Graph {
    let rows: Vec<Value> = rows
        .iter()
        .map(|(oid, subject, ago, lane, fork)| {
            json!({ "oid": oid, "short": oid.chars().take(7).collect::<String>(), "subject": subject, "author": "A", "time": NOW - ago,
                    "lane": lane, "parents": [], "refs": [], "fork": fork })
        })
        .collect();
    serde_json::from_value(json!({ "base": "main", "branch": "cursio/rename", "rows": rows, "earlier": earlier, "capped": capped })).unwrap()
}

/// Two commits of his, two of the base's, and the commit where they parted.
fn graph() -> Graph {
    graph_from(
        &[
            ("aaa1111", "Rename the parser entry points", 22 * 60, "branch", false),
            ("bbb2222", "Fix whitespace in the lexer", 58 * 60, "branch", false),
            ("ccc3333", "Merge pull request 14", 3600, "base", false),
            ("ddd4444", "Rework the token stream", 2 * 3600, "base", false),
            ("eee5555", "Start of it", 3 * 3600, "base", true),
        ],
        0,
        false,
    )
}

/// A graph with nothing of the branch's own: the folder is on its base.
fn bare() -> Graph {
    serde_json::from_value(json!({ "base": "main", "branch": null, "rows": [], "earlier": 0 })).unwrap()
}

/// A file that clashes, and the commit of the base that made the clash.
fn clash(path: &str, hunks: usize, by: &str) -> Value {
    json!({ "path": path, "hunks": hunks, "by": { "oid": by, "short": by, "subject": "x", "author": "A", "time": NOW - 100 } })
}

fn conflicts_with(files: Vec<Value>, many: bool) -> Probe {
    let hunks: u64 = files.iter().map(|file| file["hunks"].as_u64().unwrap()).sum();
    serde_json::from_value(json!({ "state": "conflicts", "base": "main", "files": files, "hunks": hunks, "many": many })).unwrap()
}

fn conflicts(files: Vec<Value>) -> Probe {
    conflicts_with(files, false)
}

fn ok_pr(pr: Pr) -> Result<Option<Pr>, Error> {
    Ok(Some(pr))
}

fn words(chip: Option<BranchChip>) -> (String, Option<Tone>) {
    let chip = chip.expect("a chip");
    (chip.words, chip.tone)
}

#[test]
fn the_chip_has_four_states_each_in_a_few_words_and_a_dot_that_says_whether_it_waits() {
    let graph = Ok(graph());
    // No pull request yet, and commits of his own to make one of: the offer, with no dot (it is not a state).
    assert_eq!(words(chip(Some(&Ok(None)), Some(&graph))), ("Create pull request".to_string(), None));
    // Checks running: how many of them, not how many there are.
    let running = ok_pr(pr(13, five(CheckState::Pending, 2)));
    assert_eq!(words(chip(Some(&running), Some(&graph))), ("#13 \u{b7} 2 checks running".to_string(), Some(Tone::Waiting)));
    let one = ok_pr(pr(13, vec![check("build", CheckState::Pending)]));
    assert_eq!(words(chip(Some(&one), Some(&graph))).0, "#13 \u{b7} 1 check running");
    // Conflicts name the base the pull request goes into.
    let clashing = ok_pr(Pr { mergeable: Mergeable::Conflicting, ..pr(15, five(CheckState::Passed, 0)) });
    assert_eq!(words(chip(Some(&clashing), Some(&graph))), ("#15 \u{b7} conflicts with main".to_string(), Some(Tone::Waiting)));
    let elsewhere = ok_pr(Pr { mergeable: Mergeable::Conflicting, base: "release".into(), ..pr(15, Vec::new()) });
    assert_eq!(words(chip(Some(&elsewhere), Some(&graph))).0, "#15 \u{b7} conflicts with release");
    // Nothing holds it back: green.
    let ready = ok_pr(pr(12, five(CheckState::Passed, 0)));
    assert_eq!(words(chip(Some(&ready), Some(&graph))), ("#12 \u{b7} ready to merge".to_string(), Some(Tone::Done)));
}

#[test]
fn the_chip_says_the_first_thing_that_holds_it_back_and_the_other_states_have_words_too() {
    let graph = Ok(graph());
    let say = |pr: Pr| words(chip(Some(&ok_pr(pr)), Some(&graph)));
    assert_eq!(say(pr(14, five(CheckState::Failed, 1))), ("#14 \u{b7} 1 check failing".to_string(), Some(Tone::Danger)));
    assert_eq!(say(pr(14, five(CheckState::Failed, 3))).0, "#14 \u{b7} 3 checks failing");
    // A failure comes before a conflict in the order of `Pr::holds`, and the chip says the first.
    assert_eq!(say(Pr { mergeable: Mergeable::Conflicting, ..pr(14, five(CheckState::Failed, 2)) }).0, "#14 \u{b7} 2 checks failing");
    assert_eq!(say(Pr { review: Some(Review::ChangesRequested), ..pr(16, Vec::new()) }).0, "#16 \u{b7} changes requested");
    assert_eq!(say(Pr { review: Some(Review::Required), ..pr(16, Vec::new()) }).0, "#16 \u{b7} needs a review");
    // A draft waits for nothing from him: b206 (`pr_dot_colour`) mended its dot to the quiet grey (it was amber).
    assert_eq!(say(Pr { draft: true, ..pr(17, Vec::new()) }), ("#17 \u{b7} draft".to_string(), Some(Tone::Quiet)));
    assert_eq!(say(Pr { mergeable: Mergeable::Unknown, ..pr(18, Vec::new()) }).0, "#18 \u{b7} checking for conflicts");
    assert_eq!(say(Pr { state: PrState::Merged, ..pr(12, Vec::new()) }), ("#12 \u{b7} merged".to_string(), Some(Tone::Done)));
    assert_eq!(say(Pr { state: PrState::Closed, ..pr(12, Vec::new()) }), ("#12 \u{b7} closed".to_string(), Some(Tone::Quiet)));
}

#[test]
fn there_is_no_chip_where_nothing_is_known_or_github_could_not_be_asked_or_the_branch_has_nothing_of_its_own() {
    let graph = Ok(graph());
    // Nothing asked yet.
    assert_eq!(chip(None, Some(&graph)), None);
    // Every way that GitHub cannot be asked: no repository, no `gh`, no login, no remote, no git, and the rest. The panel says why.
    for error in [
        Error::NotARepo,
        Error::GhMissing,
        Error::GhNotSignedIn,
        Error::NoGithubRemote,
        Error::NoGit,
        Error::Failed { code: Some(1), output: "boom".into() },
        Error::Offline { output: "no network".into() },
    ] {
        let said: Result<Option<Pr>, Error> = Err(error.clone());
        assert_eq!(chip(Some(&said), Some(&graph)), None, "{error:?}");
        // And not even the offer to make a pull request, which could not be made.
        assert_eq!(chip(Some(&said), None), None);
    }
    // No pull request, and nothing to make one of: the folder is on its base, or the graph was not read, or could not be.
    assert_eq!(chip(Some(&Ok(None)), None), None);
    assert_eq!(chip(Some(&Ok(None)), Some(&Ok(bare()))), None);
    assert_eq!(chip(Some(&Ok(None)), Some(&Err(Error::NotARepo))), None);
    // On a branch, with only the base's commits to show: it has nothing of its own either.
    let theirs = graph_from(&[("ccc3333", "Merge", 10, "base", true)], 0, false);
    assert_eq!(chip(Some(&Ok(None)), Some(&Ok(theirs))), None);
}

fn facts<'a>(pr: &'a Result<Option<Pr>, Error>, graph: &'a Result<Graph, Error>, probe: Option<&'a Result<Probe, Error>>, merge_door: bool) -> Facts<'a> {
    Facts { pr: Some(pr), graph: Some(graph), probe, merge_door, now: NOW }
}

#[test]
fn a_pull_request_with_nothing_against_it_has_the_one_button_merge_where_the_board_can_merge_and_none_where_it_cannot() {
    let (ready, graph) = (ok_pr(pr(12, five(CheckState::Passed, 0))), Ok(graph()));
    let plan = plan(&facts(&ready, &graph, None, true), None).unwrap();
    assert_eq!(plan.verdict, Verdict { words: "ready".into(), tone: Tone::Done, conflicts: None });
    assert_eq!(plan.foot, Some(Foot { words: String::new(), tone: Tone::Done, button: Some(Button::Merge) }));
    assert_eq!(plan.tone, Tone::Done);
    assert_eq!(plan.checks, None, "all green: no line about the checks");
    // A folder that is not a Task's has no sheet that merges: no button, and no foot.
    let plan = super::plan(&facts(&ready, &graph, None, false), None).unwrap();
    assert_eq!(plan.foot, None);
}

#[test]
fn merge_is_never_the_button_while_anything_holds_the_pull_request_back() {
    let graph = Ok(graph());
    let held = [
        pr(1, five(CheckState::Pending, 2)),
        pr(2, five(CheckState::Failed, 1)),
        Pr { mergeable: Mergeable::Conflicting, ..pr(3, Vec::new()) },
        Pr { review: Some(Review::ChangesRequested), ..pr(4, Vec::new()) },
        Pr { review: Some(Review::Required), ..pr(5, Vec::new()) },
        Pr { draft: true, ..pr(6, Vec::new()) },
        Pr { mergeable: Mergeable::Unknown, ..pr(7, Vec::new()) },
        Pr { state: PrState::Merged, ..pr(8, Vec::new()) },
        Pr { state: PrState::Closed, ..pr(9, Vec::new()) },
        Pr { checks: Checks { summary: Summary::Unknown, items: vec![check("x", CheckState::Unknown)] }, ..pr(10, Vec::new()) },
    ];
    for held in held {
        let number = held.number;
        let said = ok_pr(held);
        // With the door open: the button that is there is never `Merge`.
        let plan = plan(&facts(&said, &graph, None, true), None).unwrap();
        assert!(plan.foot.as_ref().is_none_or(|foot| foot.button != Some(Button::Merge)), "#{number}: {:?}", plan.foot);
    }
}

#[test]
fn while_the_checks_run_there_is_no_button_and_the_checks_line_says_how_many_of_how_many() {
    let (running, graph) = (ok_pr(pr(13, five(CheckState::Pending, 2))), Ok(graph()));
    let plan = plan(&facts(&running, &graph, None, true), None).unwrap();
    assert_eq!(plan.verdict.words, "waiting for checks");
    assert_eq!(plan.checks, Some("2 of 5 running".to_string()));
    assert_eq!(plan.foot, None);
    assert_eq!(plan.tone, Tone::Waiting);
    // Conflicts while they run: the line is there, and still no button.
    let both = ok_pr(Pr { mergeable: Mergeable::Conflicting, ..pr(13, five(CheckState::Pending, 2)) });
    let plan = super::plan(&facts(&both, &graph, None, true), None).unwrap();
    assert!(plan.foot.as_ref().is_some_and(|foot| foot.button.is_none()), "{:?}", plan.foot);
}

#[test]
fn the_checks_line_has_no_word_that_agrees_with_how_many_run_or_fail() {
    // Of one check, `1 of 4 running` was said in the plural in Russian: the line is said so that no verb has to agree with the count.
    let line_of = |state: CheckState| {
        move |count: usize| {
            let checks = (0..count + 3).map(|ix| check(&format!("job {ix}"), if ix < count { state } else { CheckState::Passed })).collect();
            checks_line(&pr(1, checks)).expect("a pull request with checks that are not green has a line about them")
        }
    };
    crate::testkit::small::the_words_ignore_the_count(line_of(CheckState::Pending));
    crate::testkit::small::the_words_ignore_the_count(line_of(CheckState::Failed));
}

#[test]
fn conflicts_have_one_button_that_fills_the_line_of_the_agent_and_the_count_and_the_tint_of_the_base_commits_that_clash() {
    let clashing = ok_pr(Pr { mergeable: Mergeable::Conflicting, ..pr(15, five(CheckState::Passed, 0)) });
    let graph = Ok(graph());
    let probe = Ok(conflicts(vec![clash("src/a.rs", 1, "ccc3333"), clash("src/b.rs", 2, "ddd4444")]));
    let plan = plan(&facts(&clashing, &graph, Some(&probe), true), None).unwrap();
    // Mended to the owner's picture: the title first, then the number in a fainter ink (it was `#15 Rename parse to read` in one piece).
    assert_eq!(plan.head, Head { title: "Rename parse to read".into(), number: Some("#15".into()), state: "Open" });
    assert_eq!(plan.base, "main", "the verdict row says `Into main` at its left");
    assert_eq!(plan.verdict, Verdict { words: "3 conflicts".into(), tone: Tone::Waiting, conflicts: Some(3) });
    assert_eq!(plan.foot, Some(Foot { words: String::new(), tone: Tone::Waiting, button: Some(Button::ResolveConflicts) }));
    assert_eq!(plan.checks, Some("5 of 5 checks passed".to_string()), "something is not green, so the checks are told");
    // Two commits of his on his lane; the base's commits that made the clash are tinted with the number of places.
    let lanes: Vec<(Lane, Option<usize>)> = plan.rows.iter().map(|line| (line.lane, line.clashes)).collect();
    assert_eq!(lanes, [(Lane::Branch, None), (Lane::Branch, None), (Lane::Base, Some(1)), (Lane::Base, Some(2)), (Lane::Base, None)]);
    assert!(plan.rows[4].fork, "the commit where the lanes parted is marked");
    // The probe is known from the folder, so without it GitHub's word is all there is: no count, and the same button.
    let plain = super::plan(&facts(&clashing, &graph, None, true), None).unwrap();
    assert_eq!(plain.verdict.words, "conflicts with main");
    assert_eq!(plain.verdict.conflicts, None);
    assert_eq!(plain.foot.unwrap().button, Some(Button::ResolveConflicts));
    // One place is `1 conflict`, and a merge with more files than were read says so.
    let one = Ok(conflicts(vec![clash("src/a.rs", 1, "ccc3333")]));
    assert_eq!(super::plan(&facts(&clashing, &graph, Some(&one), true), None).unwrap().verdict.words, "1 conflict");
    let many = Ok(conflicts_with(vec![clash("src/a.rs", 1, "ccc3333")], true));
    assert_eq!(super::plan(&facts(&clashing, &graph, Some(&many), true), None).unwrap().verdict.words, "many conflicts");
}

#[test]
fn a_branch_with_no_pull_request_has_one_button_that_makes_one_or_settles_the_conflicts_first() {
    let (none, graph) = (Ok(None), Ok(graph()));
    let plan = plan(&facts(&none, &graph, None, true), None).unwrap();
    assert_eq!(plan.head, Head { title: "cursio/rename".into(), number: None, state: "No pull request" });
    // Mended to the panel's width: the words share the line with the button, so `2 commits on this branch` (cut to `2 commits o...` at the
    // panel's usual width) is `2 commits`.
    assert_eq!(plan.foot, Some(Foot { words: "2 commits".into(), tone: Tone::Quiet, button: Some(Button::CreatePullRequest) }));
    assert_eq!(plan.tone, Tone::Quiet);
    // What the merge would be, when the probe has said.
    let clean = Ok(Probe::Clean { base: "main".into() });
    let said = super::plan(&facts(&none, &graph, Some(&clean), true), None).unwrap();
    // The row says `Into main` at its left, so the words do not name the base again (they were `merges cleanly with main`).
    assert_eq!(said.verdict, Verdict { words: "merges cleanly".into(), tone: Tone::Done, conflicts: None });
    // Conflicts come first: a pull request is made of a branch that merges.
    let probe = Ok(conflicts(vec![clash("src/a.rs", 2, "ccc3333")]));
    let said = super::plan(&facts(&none, &graph, Some(&probe), true), None).unwrap();
    assert_eq!(said.foot.unwrap().button, Some(Button::ResolveConflicts));
    // The folder on its base has nothing to show.
    assert_eq!(super::plan(&facts(&none, &Ok(bare()), None, true), None), None);
}

#[test]
fn where_github_could_not_be_asked_the_foot_says_why_and_has_no_button() {
    let (said, graph) = (Err(Error::GhNotSignedIn), Ok(graph()));
    let plan = plan(&facts(&said, &graph, None, true), Some("gh is not signed in.")).unwrap();
    assert_eq!(plan.foot, Some(Foot { words: "gh is not signed in.".into(), tone: Tone::Quiet, button: None }));
    // And with no graph there is nothing to say at all.
    let none: Result<Graph, Error> = Err(Error::NotARepo);
    assert_eq!(super::plan(&facts(&said, &none, None, true), Some("gh is not signed in.")), None);
}

#[test]
fn the_graph_is_at_most_six_rows_and_the_rest_is_counted() {
    let names: Vec<String> = (0..6).map(|ix| format!("{ix:07}")).collect();
    let rows: Vec<(&str, &str, i64, &str, bool)> = names.iter().enumerate().map(|(ix, name)| (name.as_str(), "work", ix as i64 * 60, "branch", false)).collect();
    let big = Ok(graph_from(&rows, 3, false));
    let plan = plan(&facts(&Ok(None), &big, None, true), None).unwrap();
    assert_eq!(plan.rows.len(), 6);
    assert_eq!(plan.earlier, Some("+3 earlier".to_string()));
    assert_eq!(plan.foot.unwrap().words, "9 commits");
    // A log that stopped at its limit says it is more than that.
    let capped = Ok(graph_from(&[("1111111", "work", 1, "branch", false)], 500, true));
    assert_eq!(super::plan(&facts(&Ok(None), &capped, None, true), None).unwrap().earlier, Some("+500+ earlier".to_string()));
}

#[test]
fn the_hover_on_the_count_names_each_file_and_how_many_places() {
    let probe = conflicts(vec![clash("src/a.rs", 1, "ccc3333"), clash("src/b.rs", 2, "ddd4444")]);
    let (title, body) = conflict_tip(&probe).unwrap();
    assert_eq!(title, "3 conflicts with main");
    assert_eq!(body, "src/a.rs (1 place); src/b.rs (2 places)");
    assert_eq!(conflict_tip(&Probe::Clean { base: "main".into() }), None);
}

/// A file that clashes, with the sides of each of its places as the probe reads them.
fn clash_with_sides(path: &str, places: &[(usize, &str, &str)]) -> Value {
    let sides: Vec<Value> = places.iter().map(|(line, branch, base)| json!({ "line": line, "branch": branch, "base": base })).collect();
    json!({ "path": path, "hunks": places.len(), "sides": sides })
}

#[test]
fn the_hover_tells_both_sides_of_each_place_with_its_file_and_line() {
    let probe = conflicts(vec![
        clash_with_sides("src/a.rs", &[(12, "let x = 1;", "let x = 2;")]),
        clash_with_sides("src/b.rs", &[(3, "fn a() {}\nfn b() {}", "")]),
    ]);
    let (title, body) = conflict_tip(&probe).unwrap();
    assert_eq!(title, "2 conflicts with main");
    assert_eq!(
        body,
        "src/a.rs:12 yours \"let x = 1;\" against main \"let x = 2;\"; src/b.rs:3 yours \"fn a() {} / fn b() {}\" against main nothing"
    );
}

#[test]
fn the_hover_fits_its_card_however_many_places_clash_and_says_how_many_it_left_out() {
    let long = "x".repeat(300);
    let files: Vec<Value> = (0..8)
        .map(|ix| clash_with_sides(&format!("some/very/deep/folder/of/a/project/file_{ix}.rs"), &[(10 + ix, &long, &long), (50 + ix, "a", "b")]))
        .collect();
    let (_, body) = conflict_tip(&conflicts(files)).unwrap();
    assert!(body.chars().count() <= 420, "{} characters: {body}", body.chars().count());
    // Three places are told, the other thirteen are counted.
    assert_eq!(body.matches(" yours ").count(), 3, "{body}");
    assert!(body.ends_with("; and 13 more places"), "{body}");
    assert!(body.contains('\u{2026}'), "a long path or side is cut with a mark: {body}");
}

#[path = "branch_mark_tests.rs"]
mod mark_tests;

#[path = "branch_card_tests.rs"]
mod card_tests;

#[path = "branch_line_tests.rs"]
mod line_tests;
