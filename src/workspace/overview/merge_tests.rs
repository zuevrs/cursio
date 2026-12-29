//! Merge on a card: when a task that is done is offered it, the line the card says before and after, and that a poll that was out while
//! the merge was made does not give the button back.

use super::super::board::{self, Act, Cached, Counted, Glance, Inputs, PrView, Reading, Standing, offer};
use super::*;
use crate::gitops::{Check, CheckState, Checks, Mergeable, Pr, PrState, Review};
use std::collections::HashMap;

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.to_string(), state, workflow: None, url: None }
}

/// A pull request with five checks that have passed, which merges cleanly: the one that is ready.
fn ready() -> Pr {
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

fn with_checks(states: &[(&str, CheckState)]) -> Pr {
    Pr { checks: Checks::of(states.iter().map(|(name, state)| check(name, *state)).collect()), ..ready() }
}

/// The card of a task that is done whose pull request is `pr`, as the Board works it out.
fn card(pr: Option<&Pr>, task: bool) -> Glance {
    let cached = Cached { counted: Some(Counted::default()), task, pr: pr.map(PrView::of) };
    let input = Inputs {
        repo: true,
        branch: None,
        cached: &cached,
        asked: None,
        doing: None,
        last: Some("Fixed the parser, all tests pass."),
        look: None,
        note: None,
        can_stop: false,
        stop: None,
    };
    Glance::of(Column::IdleDone, &input)
}

fn buttons(glance: &Glance) -> Vec<&'static str> {
    glance.offer.acts().map(Act::label).collect()
}

#[test]
fn done_cards_open_unready_pulls_and_only_offer_merge_on_ready_tasks() {
    let pending = with_checks(&[("build", CheckState::Pending)]);
    let primary = |pr: &Pr, task| card(Some(pr), task).visible_offer(Column::IdleDone).card_actions(false).1;
    assert_eq!(primary(&pending, true), Some(Act::Ship));
    assert_eq!(primary(&ready(), false), Some(Act::Ship));
    assert_eq!(primary(&ready(), true), Some(Act::Merge));
}

#[test]
fn a_task_that_is_done_whose_pull_request_is_ready_has_merge_and_nothing_says_why_not() {
    let glance = card(Some(&ready()), true);
    assert_eq!(buttons(&glance), ["Open", "Merge"]);
    // Nothing waits, so the card keeps the agent's own last words.
    assert_eq!(glance.told.as_deref(), Some("Fixed the parser, all tests pass."));
    // A pull request with no checks at all that merges cleanly is ready too: there is nothing to wait for.
    let none = Pr { checks: Checks::of(Vec::new()), ..ready() };
    assert_eq!(buttons(&card(Some(&none), true)), ["Open", "Merge"]);
    // Approved is ready; skipped checks do not hold it back.
    let approved = Pr { review: Some(Review::Approved), ..with_checks(&[("a", CheckState::Passed), ("b", CheckState::Skipped)]) };
    assert_eq!(buttons(&card(Some(&approved), true)), ["Open", "Merge"]);
}

#[test]
fn merge_is_never_offered_while_something_holds_the_pull_request_back() {
    // Mended to the new fact: what a pull request waits for is told in the words of the chip of the Changes panel (`hold_words`) with a capital where the line begins, no longer in
    // words of the Board's own (`Checks: 2 of 3 running`, `Waiting for a review`, `A draft`, `Waiting for checks`).
    let holding: Vec<(&str, Pr, Vec<&str>, Option<&str>)> = vec![
        (
            "checks that run",
            with_checks(&[("build", CheckState::Passed), ("test", CheckState::Pending), ("clippy", CheckState::Pending)]),
            vec!["Open"],
            Some("2 checks running"),
        ),
        ("one check that runs", with_checks(&[("build", CheckState::Pending)]), vec!["Open"], Some("1 check running")),
        // A red check keeps its own button, Fix CI, and its own words.
        ("a check that fails", with_checks(&[("build", CheckState::Passed), ("clippy", CheckState::Failed)]), vec!["Open", "Fix CI"], Some("Failing: clippy")),
        ("a cancelled check", with_checks(&[("build", CheckState::Cancelled)]), vec!["Open", "Fix CI"], None),
        ("a conflict", Pr { mergeable: Mergeable::Conflicting, ..ready() }, vec!["Open"], Some("Conflicts with main")),
        ("a draft", Pr { draft: true, ..ready() }, vec!["Open"], Some("Draft")),
        ("a review that is awaited", Pr { review: Some(Review::Required), ..ready() }, vec!["Open"], Some("Needs a review")),
        (
            "a review that asked for changes",
            Pr { review: Some(Review::ChangesRequested), ..ready() },
            vec!["Open", "Fix review"],
            Some("Changes requested on #12"),
        ),
        ("GitHub has not worked it out", Pr { mergeable: Mergeable::Unknown, ..ready() }, vec!["Open"], Some("Checking for conflicts")),
        ("a check GitHub did not word", with_checks(&[("build", CheckState::Unknown)]), vec!["Open"], Some("A check is unclear")),
        // A pull request that was closed has nothing to merge, and the task is Archive's as it was.
        ("closed", Pr { state: PrState::Closed, ..ready() }, vec!["Open", "Archive"], None),
    ];
    for (why, pr, expected, line) in holding {
        let glance = card(Some(&pr), true);
        assert_eq!(buttons(&glance), expected, "{why}");
        assert!(!buttons(&glance).contains(&"Merge"), "{why}");
        if let Some(line) = line {
            assert_eq!(glance.told.as_deref(), Some(line), "{why}");
        }
    }
}

#[test]
fn a_task_with_no_pull_request_keeps_its_archive_button() {
    assert_eq!(buttons(&card(None, true)), ["Open", "Archive"]);
}

#[test]
fn only_a_task_is_offered_merge_and_only_a_task_says_what_it_waits_for() {
    // A tab that is not in a task (the project's own folder, on a branch that has a pull request) has no Merge and keeps the words it had.
    assert_eq!(buttons(&card(Some(&ready()), false)), ["Open"]);
    let pending = with_checks(&[("build", CheckState::Pending)]);
    assert_eq!(card(Some(&pending), false).told.as_deref(), Some("Fixed the parser, all tests pass."));
    // A card that is not in Done or in Review is not a Merge card either: the words of the other columns are what they were.
    let in_column = |column: Column, pr: &Pr, files: usize| {
        let cached = Cached { counted: Some(Counted { files, ..Counted::default() }), task: true, pr: Some(PrView::of(pr)) };
        let input = Inputs {
            repo: true,
            branch: None,
            cached: &cached,
            asked: None,
            doing: None,
            last: Some("Fixed the parser, all tests pass."),
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        Glance::of(column, &input)
    };
    let working = in_column(Column::Working, &pending, 0);
    assert_eq!(working.told.as_deref(), Some("Fixed the parser, all tests pass."));
    assert!(!working.offer.acts().any(|act| act == Act::Merge));
    // A task in Review. An open pull request puts a card there whether or not files are left (`placing.rs`), so the Review card is the one that
    // a task with a pull request that waits or is ready has now (build144_board_follows_pr: this was the other half of this test, which said
    // that a clean task in Review keeps its agent's words and has no Merge: that was true only because such a task lay in Done).
    // Files left: they are committed first, so the card has its own words and Ship, and Merge only after them.
    let left = in_column(Column::ReviewReady, &pending, 2);
    assert_eq!(left.told.as_deref(), Some("Fixed the parser, all tests pass."));
    assert_eq!(buttons(&left), ["Review", "Ship"]);
    assert_eq!(buttons(&in_column(Column::ReviewReady, &ready(), 2)), ["Review", "Ship"], "files are committed before the merge");
    // Nothing left: it says what its pull request waits for, as a task in Done does, and offers Merge once it is ready.
    let waits = in_column(Column::ReviewReady, &pending, 0);
    assert_eq!(waits.told.as_deref(), Some("1 check running"));
    assert_eq!(buttons(&waits), ["Review", "Ship"]);
    assert_eq!(buttons(&in_column(Column::ReviewReady, &ready(), 0)), ["Review", "Merge"]);
    // A pull request that is red keeps the fix, which Merge never takes the place of.
    let red = with_checks(&[("build", CheckState::Failed)]);
    assert_eq!(buttons(&in_column(Column::ReviewReady, &red, 0)), ["Review", "Fix CI"]);
    // A tab that is in no task has no Merge in Review either.
    let cached = Cached { counted: Some(Counted::default()), task: false, pr: Some(PrView::of(&ready())) };
    let input = Inputs {
        repo: true,
        branch: None,
        cached: &cached,
        asked: None,
        doing: None,
        last: None,
        look: None,
        note: None,
        can_stop: false,
        stop: None,
    };
    assert_eq!(buttons(&Glance::of(Column::ReviewReady, &input)), ["Review", "Ship"]);
}

#[test]
fn a_merged_pull_request_is_said_on_the_card_and_its_button_is_archive_again() {
    let merged = Pr { state: PrState::Merged, ..ready() };
    let glance = card(Some(&merged), true);
    assert_eq!(glance.told.as_deref(), Some("Merged into main as #12"));
    assert_eq!(buttons(&glance), ["Open", "Archive"]);
    assert_eq!(glance.pill.as_ref().map(|pill| pill.text()).as_deref(), Some("#12 Merged"));
    // The words follow the pull request's own base.
    let into_dev = Pr { base: "develop".to_string(), ..merged };
    assert_eq!(card(Some(&into_dev), true).told.as_deref(), Some("Merged into develop as #12"));
}

#[test]
fn how_a_pull_request_stands_for_merge_is_sorted_by_what_a_card_does_about_it() {
    assert_eq!(merge_of(&ready()), Merge::Ready);
    assert_eq!(merge_of(&Pr { state: PrState::Merged, ..ready() }), Merge::Merged);
    assert_eq!(merge_of(&Pr { draft: true, ..ready() }), Merge::Waiting);
    assert_eq!(merge_of(&Pr { mergeable: Mergeable::Conflicting, ..ready() }), Merge::Blocked);
    assert_eq!(merge_of(&with_checks(&[("a", CheckState::Failed)])), Merge::Unknown);
    assert_eq!(merge_of(&Pr { state: PrState::Closed, ..ready() }), Merge::Unknown);
    // A conflict and a draft at once: the conflict is what the person has to mend first.
    assert_eq!(merge_of(&Pr { draft: true, mergeable: Mergeable::Conflicting, ..ready() }), Merge::Blocked);
    // Failing checks with a conflict: Fix CI has the card, and says so.
    let both = Pr { mergeable: Mergeable::Conflicting, ..with_checks(&[("a", CheckState::Failed)]) };
    assert_eq!(merge_of(&both), Merge::Unknown);
}

#[test]
fn a_poll_that_was_out_while_the_merge_was_made_does_not_give_the_button_back() {
    let (root, now) = (PathBuf::from("/tmp/merge-task"), Instant::now());
    let mut cache: HashMap<PathBuf, Reading> = HashMap::new();
    let shown = |cache: &HashMap<PathBuf, Reading>| board::cached(cache, &root, Some("cursio/fix-parser"));
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(ready())), now);
    assert_eq!(shown(&cache).pr.map(|pr| pr.merge), Some(Merge::Ready));
    // The merge was made, and the sheet stored what GitHub said when it was asked again.
    let merged = Pr { state: PrState::Merged, ..ready() };
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(merged)), now);
    assert_eq!(board::merged_in(&cache, &root, Some("cursio/fix-parser")), Some(12));
    // A read that left before the merge comes back and says the pull request is open: it is not believed.
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(ready())), now);
    assert_eq!(board::merged_in(&cache, &root, Some("cursio/fix-parser")), Some(12), "a merged pull request stays merged");
    // Another pull request on the same branch is another one, and is what it says.
    let another = Pr { number: 13, ..ready() };
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(another)), now);
    assert_eq!(shown(&cache).pr.map(|pr| (pr.pill.number, pr.merge)), Some((13, Merge::Ready)));
    assert_eq!(board::merged_in(&cache, &root, Some("cursio/fix-parser")), None);
    // A branch that was not asked of has nothing merged, whatever the folder held for another.
    assert_eq!(board::merged_in(&cache, &root, Some("cursio/other")), None);
}

#[test]
fn what_the_card_follows_after_a_merge_is_what_github_said_and_not_a_guess() {
    let (root, now) = (PathBuf::from("/tmp/merge-task-two"), Instant::now());
    let mut cache: HashMap<PathBuf, Reading> = HashMap::new();
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(ready())), now);
    // GitHub, asked again, still says it is open (a merge queue): the card does not say merged.
    board::store_asked(&mut cache, root.clone(), "cursio/fix-parser".into(), Ok(Some(ready())), now);
    assert_eq!(board::merged_in(&cache, &root, Some("cursio/fix-parser")), None);
    // The second read failed: what was known stays and the folder is asked again at once.
    board::ask_again(&mut cache, &root);
    let mut plan_cache = cache;
    let due = board::plan(
        &mut plan_cache,
        &[(root.clone(), Some("cursio/fix-parser".to_string()))],
        now,
        board::Slots { count: false, ask: true },
    );
    assert_eq!(due.ask.len(), 1, "the card is asked about again");
}

/// What a standing says of Merge, with nothing else in it: `Default` is the usual card.
#[test]
fn the_default_standing_knows_nothing_of_a_merge() {
    assert_eq!(Standing::default().merge, Merge::Unknown);
    assert_eq!(offer(Column::IdleDone, Standing { task: true, ..Standing::default() }).main, Some(Act::Archive));
}

/// A pull request is told one way: what the card of the Board says that it waits for (or, for checks that fail with no name to give, what is the matter) is what the chip of the Changes panel
/// says of the same pull request, with a capital where a line begins, for checks that run, a draft, a review that is awaited, a check that is not known and GitHub that has not worked out the merge;
/// where nothing is waited for (checks that passed, no checks at all) neither says a word of waiting. In English and in Russian.
#[test]
fn the_card_and_the_changes_panel_tell_a_pull_request_in_the_same_words_in_english_and_in_russian() {
    use crate::i18n::Lang;
    use crate::testkit::i18n::forced;
    use crate::workspace::card::branch_view;

    /// What the chip says of `pr` after its number.
    fn chip_words(pr: &Pr) -> String {
        let read: Result<Option<Pr>, crate::gitops::Error> = Ok(Some(pr.clone()));
        let chip = branch_view::chip(Some(&read), None).expect("a pull request has its chip");
        chip.words.split_once(" \u{b7} ").map(|(_, words)| words.to_string()).expect("the chip is the number, a dot and the words")
    }
    /// What the card of a task says of `pr`: the matter of it, else what it waits for (`trouble_of`).
    fn card_words(pr: &Pr) -> Option<String> {
        let view = PrView::of(pr);
        view.trouble.or(view.merge_line)
    }
    let capital = |words: String| -> String {
        let mut letters = words.chars();
        letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
    };

    // `None`: the pull request waits for nothing, so the card says nothing of waiting and the chip says that it is ready.
    let cases: Vec<(&str, Pr, bool)> = vec![
        ("checks that run", with_checks(&[("build", CheckState::Passed), ("test", CheckState::Pending), ("clippy", CheckState::Pending)]), true),
        ("one check that runs", with_checks(&[("build", CheckState::Pending)]), true),
        ("checks that fail, with no name to give", with_checks(&[("build", CheckState::Cancelled)]), true),
        ("a draft", Pr { draft: true, ..ready() }, true),
        ("a review that is awaited", Pr { review: Some(Review::Required), ..ready() }, true),
        ("a check that is not known", with_checks(&[("build", CheckState::Unknown)]), true),
        ("GitHub has not worked it out", Pr { mergeable: Mergeable::Unknown, ..ready() }, true),
        ("checks that passed", ready(), false),
        ("no checks", Pr { checks: Checks::of(Vec::new()), ..ready() }, false),
    ];
    let mut english: Vec<String> = Vec::new();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        for (at, (why, pr, waits)) in cases.iter().enumerate() {
            let (card, chip) = (card_words(pr), chip_words(pr));
            if *waits {
                assert_eq!(card, Some(capital(chip.clone())), "{lang:?}, {why}: the card says what the chip says");
            } else {
                assert_eq!(card, None, "{lang:?}, {why}: nothing is waited for, so the card says nothing of it");
            }
            // The words are the window's own in the language it speaks, for the chip of a pull request that is ready as much as for the ones that wait.
            match lang {
                Lang::En => english.push(chip),
                Lang::Ru => {
                    assert_ne!(chip, english[at], "{why}: the Russian words are not the English ones");
                    assert!(!chip.chars().any(|letter| letter.is_ascii_alphabetic()), "{why}: no English is left in {chip}");
                }
            }
        }
    }
}
