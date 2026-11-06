//! Where a card lies by what is known of its pull request (`build144_board_follows_pr`, t1, t2, t5): every way the agents of a tab can look,
//! every way its pull request can stand and whether files are left in its folder, as the placing of before and the placing of now; which
//! rows stay and which move; rows made to hurt it; the family of a Manager whose helper's pull request is red; and how often the Board asks
//! GitHub. The table is 7 looks, 8 pull requests and 2 folders, which is 112 rows.

use super::super::board::{Cached, Counted, Glance, Inputs, PrView, Reading, Slots, ask_again, plan, show_to, store_asked};
use super::*;
use crate::gitops::{Check, CheckState, Checks, Error, Mergeable, Pr, PrState, Review, Summary};
use crate::rail::Look;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

// ---- the rows -------------------------------------------------------------------------------------------------------------------------

/// How the agents of a tab look, with what the card says of them (`board_glance`): the one in front is the pane that wants a look most.
struct Agents {
    name: &'static str,
    looks: &'static [Look],
    /// A pane rang or ended while nobody looked.
    attention: bool,
    look: Option<Look>,
    asked: Option<&'static str>,
    doing: Option<&'static str>,
    last: Option<&'static str>,
}

static AGENTS: [Agents; 7] = [
    Agents {
        name: "asking",
        looks: &[Look::Waiting],
        attention: false,
        look: Some(Look::Waiting),
        asked: Some("Needs you: Drop the legacy table?"),
        doing: None,
        last: Some("I read the schema."),
    },
    Agents {
        name: "failed",
        looks: &[Look::Error],
        attention: false,
        look: Some(Look::Error),
        asked: Some("Failed: cargo test: 2 failed"),
        doing: None,
        last: Some("cargo test: 2 failed"),
    },
    Agents { name: "unread", looks: &[Look::Done], attention: true, look: Some(Look::Done), asked: None, doing: None, last: Some("Fixed the parser.") },
    Agents {
        name: "running",
        looks: &[Look::Working],
        attention: false,
        look: Some(Look::Working),
        asked: None,
        doing: Some("Editing src/parse.rs"),
        last: Some("Reading the parser."),
    },
    Agents { name: "done", looks: &[Look::Done], attention: false, look: Some(Look::Done), asked: None, doing: None, last: Some("Fixed the parser.") },
    Agents { name: "idle", looks: &[Look::Idle], attention: false, look: Some(Look::Idle), asked: None, doing: None, last: None },
    Agents { name: "none", looks: &[], attention: false, look: None, asked: None, doing: None, last: None },
];

fn agents(name: &str) -> &'static Agents {
    AGENTS.iter().find(|agents| agents.name == name).unwrap_or_else(|| panic!("no agents called {name}"))
}

/// The two folders of the table: nothing left to commit, and files left.
const FILES: [usize; 2] = [0, 3];

fn files_word(files: usize) -> &'static str {
    if files == 0 { "clean" } else { "files" }
}

/// The eight ways a pull request can stand, as the Board's card tells them.
static PRS: [&str; 8] = ["none", "draft", "pending", "passing", "failing", "changes asked", "merged", "closed"];

fn check(name: &str, state: CheckState) -> Check {
    Check { name: name.to_string(), state, workflow: None, url: None }
}

/// A pull request that is open and not a draft, with five checks that have passed, which merges cleanly: the one that is ready.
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

fn checks_of(states: &[(&str, CheckState)]) -> Checks {
    Checks::of(states.iter().map(|(name, state)| check(name, *state)).collect())
}

fn failing_checks() -> Checks {
    checks_of(&[("ci / clippy", CheckState::Failed), ("ci / test", CheckState::Passed)])
}

/// The pull request of each kind of the table.
fn pr_of(kind: &str) -> Option<Pr> {
    Some(match kind {
        "none" => return None,
        "draft" => Pr { draft: true, checks: Checks::of(Vec::new()), ..ready() },
        "pending" => Pr { checks: checks_of(&[("build", CheckState::Passed), ("test", CheckState::Pending), ("clippy", CheckState::Pending)]), ..ready() },
        "passing" => ready(),
        "failing" => Pr { checks: failing_checks(), ..ready() },
        "changes asked" => Pr { review: Some(Review::ChangesRequested), ..ready() },
        "merged" => Pr { state: PrState::Merged, ..ready() },
        "closed" => Pr { state: PrState::Closed, ..ready() },
        other => panic!("no pull request of the kind {other}"),
    })
}

fn view_of(kind: &str) -> Option<PrView> {
    pr_of(kind).as_ref().map(PrView::of)
}

/// The card of a tab as the Board works it out, in `column`: the facts it keeps of the folder (`files` left to commit) and of the pull request.
fn card(agents: &Agents, pr: Option<&PrView>, files: usize, column: Column, task: bool) -> Glance {
    let cached = Cached { counted: Some(Counted { files, lines: Default::default() }), task, pr: pr.cloned() };
    Glance::of(
        column,
        &Inputs {
            repo: true,
            branch: None,
            cached: &cached,
            asked: agents.asked,
            doing: agents.doing,
            last: agents.last,
            look: agents.look,
            note: None,
            can_stop: column == Column::Working,
            stop: None,
        },
    )
}

/// What a card says under its facts and what it offers, as one line: `Fixed the parser. | Review, Ship`.
fn words(glance: &Glance) -> String {
    let buttons: Vec<&str> = glance.offer.acts().map(Act::label).collect();
    format!("{} | {}", if glance.said.is_empty() { "-" } else { glance.said.as_str() }, buttons.join(", "))
}

fn pill(glance: &Glance) -> String {
    glance.pill.as_ref().map_or_else(|| "no PR".to_string(), |pill| pill.text())
}

/// Every row of the table: the agents, the pull request, the files left, and the tray of before and of now.
fn rows() -> Vec<(&'static Agents, &'static str, usize, Column, Column)> {
    let mut rows = Vec::new();
    for agents in &AGENTS {
        for files in FILES {
            for kind in PRS {
                let pr = view_of(kind);
                let before = classify_tab(agents.looks, agents.attention, files);
                rows.push((agents, kind, files, before, place(agents.looks, agents.attention, files, pr.as_ref())));
            }
        }
    }
    rows
}

// ---- t1: what the placing was ------------------------------------------------------------------------------------------------------------

#[test]
fn classify_tab_places_a_card_by_its_agents_and_its_folder_and_knows_nothing_of_a_pull_request() {
    // (the agents, a folder with nothing to commit, a folder with files left)
    let today = [
        ("asking", Column::NeedsInput, Column::NeedsInput),
        ("failed", Column::NeedsInput, Column::NeedsInput),
        ("unread", Column::NeedsInput, Column::NeedsInput),
        ("running", Column::Working, Column::Working),
        ("done", Column::IdleDone, Column::ReviewReady),
        ("idle", Column::IdleDone, Column::IdleDone),
        ("none", Column::IdleDone, Column::IdleDone),
    ];
    assert_eq!(today.len(), AGENTS.len());
    for (name, clean, files) in today {
        let agents = agents(name);
        assert_eq!(classify_tab(agents.looks, agents.attention, 0), clean, "{name}, nothing to commit");
        assert_eq!(classify_tab(agents.looks, agents.attention, 3), files, "{name}, files left");
    }
}

#[test]
fn before_this_pack_a_red_pull_request_lay_under_done_and_review_and_a_merged_one_under_review_and_these_are_the_cards_that_said_so() {
    // The tray that the agents and the folder alone give, and what the card of that tray says and offers, with the pull request it was given.
    let card_in = |name: &str, files: usize, kind: &str| {
        let (agents, pr) = (agents(name), view_of(kind));
        let column = classify_tab(agents.looks, agents.attention, files);
        let glance = card(agents, pr.as_ref(), files, column, false);
        (column, pill(&glance), words(&glance))
    };
    // A red pull request under Done: the pill is red, the line says what fails and Fix CI is the button, in the tray of what is finished.
    assert_eq!(card_in("done", 0, "failing"), (Column::IdleDone, "#12 Failing".to_string(), "Failing: ci / clippy | Open, Fix CI".to_string()));
    assert_eq!(card_in("done", 0, "changes asked"), (Column::IdleDone, "#12 Passing".to_string(), "Changes requested on #12 | Open, Fix review".to_string()));
    // Under Review with files left: the same words and Review in front of the fix.
    assert_eq!(card_in("done", 3, "failing"), (Column::ReviewReady, "#12 Failing".to_string(), "Failing: ci / clippy | Review, Fix CI".to_string()));
    // A merged or a closed pull request under Review: Ship would make a new one.
    assert_eq!(card_in("done", 3, "merged"), (Column::ReviewReady, "#12 Merged".to_string(), "Fixed the parser. | Review, Ship".to_string()));
    assert_eq!(card_in("done", 3, "closed"), (Column::ReviewReady, "#12 Closed".to_string(), "Fixed the parser. | Review, Ship".to_string()));
    // An open pull request that is ready, with nothing left to commit, under Done.
    assert_eq!(card_in("done", 0, "passing"), (Column::IdleDone, "#12 Passing".to_string(), "Fixed the parser. | Open".to_string()));
    // A draft is placed by the folder, and so is a card with no pull request.
    assert_eq!(card_in("done", 0, "draft").0, Column::IdleDone);
    assert_eq!(card_in("done", 3, "draft").0, Column::ReviewReady);
    // A card in Needs you that failed, or ended unseen, with a red pull request: the pill is red and the line and the button say nothing of it.
    let failed = card(agents("unread"), view_of("failing").as_ref(), 0, Column::NeedsInput, false);
    assert_eq!(pill(&failed), "#12 Failing");
}

// ---- t2: what the placing is --------------------------------------------------------------------------------------------------------------

#[test]
fn a_card_with_no_pull_request_or_a_draft_is_placed_as_it_was_whatever_its_agents_do() {
    for agents in &AGENTS {
        for files in FILES {
            for kind in ["none", "draft"] {
                let pr = view_of(kind);
                assert_eq!(
                    place(agents.looks, agents.attention, files, pr.as_ref()),
                    classify_tab(agents.looks, agents.attention, files),
                    "{} / {} / {kind}",
                    agents.name,
                    files_word(files)
                );
            }
        }
    }
}

#[test]
fn what_asks_and_what_runs_is_placed_by_its_agents_whatever_the_pull_request_says() {
    for name in ["asking", "failed", "unread", "running"] {
        let agents = agents(name);
        let expected = if name == "running" { Column::Working } else { Column::NeedsInput };
        for files in FILES {
            for kind in PRS {
                let pr = view_of(kind);
                assert_eq!(place(agents.looks, agents.attention, files, pr.as_ref()), expected, "{name} / {} / {kind}", files_word(files));
            }
        }
    }
}

#[test]
fn the_rows_that_move_are_these_twenty_four_and_every_other_row_stays_where_it_was() {
    let moved: Vec<String> = rows()
        .into_iter()
        .filter(|(_, _, _, before, now)| before != now)
        .map(|(agents, kind, files, before, now)| format!("{} / {} / {kind}: {} -> {}", agents.name, files_word(files), before.label(), now.label()))
        .collect();
    let expected = [
        "done / clean / pending: Done -> Review",
        "done / clean / passing: Done -> Review",
        "done / clean / failing: Done -> Needs you",
        "done / clean / changes asked: Done -> Needs you",
        "done / files / failing: Review -> Needs you",
        "done / files / changes asked: Review -> Needs you",
        "done / files / merged: Review -> Done",
        "done / files / closed: Review -> Done",
        "idle / clean / pending: Done -> Review",
        "idle / clean / passing: Done -> Review",
        "idle / clean / failing: Done -> Needs you",
        "idle / clean / changes asked: Done -> Needs you",
        "idle / files / pending: Done -> Review",
        "idle / files / passing: Done -> Review",
        "idle / files / failing: Done -> Needs you",
        "idle / files / changes asked: Done -> Needs you",
        "none / clean / pending: Done -> Review",
        "none / clean / passing: Done -> Review",
        "none / clean / failing: Done -> Needs you",
        "none / clean / changes asked: Done -> Needs you",
        "none / files / pending: Done -> Review",
        "none / files / passing: Done -> Review",
        "none / files / failing: Done -> Needs you",
        "none / files / changes asked: Done -> Needs you",
    ];
    assert_eq!(moved, expected);
    assert_eq!(rows().len(), 112);
}

#[test]
fn a_card_at_rest_is_placed_by_its_pull_request_in_the_order_of_the_task() {
    // Said by the pull request alone, as the task words it, and not as `place` is written: a draft or none leaves the card to its folder (only an
    // agent that finished goes to Review for files), an open pull request that is ready or waits is for review whether or not files are left, one
    // that fails or was sent back asks for the person, and one that is over is Done.
    let by_pull_request = |kind: &str, finished_with_files: bool| match kind {
        "none" | "draft" if finished_with_files => Column::ReviewReady,
        "none" | "draft" => Column::IdleDone,
        "pending" | "passing" => Column::ReviewReady,
        "failing" | "changes asked" => Column::NeedsInput,
        "merged" | "closed" => Column::IdleDone,
        other => panic!("no pull request of the kind {other}"),
    };
    for name in ["done", "idle", "none"] {
        let agents = agents(name);
        for files in FILES {
            for kind in PRS {
                let pr = view_of(kind);
                let expected = by_pull_request(kind, name == "done" && files > 0);
                assert_eq!(place(agents.looks, agents.attention, files, pr.as_ref()), expected, "{name} / {} / {kind}", files_word(files));
            }
        }
    }
}

#[test]
fn a_tab_of_several_panes_is_placed_by_the_pane_that_wants_a_look_most_and_then_by_the_pull_request() {
    let red = view_of("failing");
    let green = view_of("passing");
    let merged = view_of("merged");
    // One pane at work: Running, whatever the pull request is.
    assert_eq!(place(&[Look::Done, Look::Working], false, 0, red.as_ref()), Column::Working);
    // One pane that asks: Needs you, also under a merged pull request.
    assert_eq!(place(&[Look::Done, Look::Waiting], false, 3, merged.as_ref()), Column::NeedsInput);
    // Finished panes and an idle one: the pull request.
    assert_eq!(place(&[Look::Done, Look::Idle], false, 0, green.as_ref()), Column::ReviewReady);
    assert_eq!(place(&[Look::Done, Look::Idle], false, 3, merged.as_ref()), Column::IdleDone);
    assert_eq!(place(&[Look::Idle, Look::Done], false, 0, red.as_ref()), Column::NeedsInput);
}

// ---- what a moved card says and offers -----------------------------------------------------------------------------------------------------

#[test]
fn a_card_that_moved_says_what_its_pull_request_says_and_offers_what_its_tray_offers() {
    let at = |name: &str, files: usize, kind: &str| {
        let (agents, pr) = (agents(name), view_of(kind));
        let column = place(agents.looks, agents.attention, files, pr.as_ref());
        let glance = card(agents, pr.as_ref(), files, column, false);
        (column, pill(&glance), words(&glance))
    };
    let said = |column: Column, pill: &str, words: &str| (column, pill.to_string(), words.to_string());
    // A card that was in Needs you for its agent now says what is wrong with its pull request, when its agent has no question, and has the
    // fix that every other card of such a pull request has. What it was asked or what failed still comes first, and a question has Answer.
    assert_eq!(at("unread", 0, "failing"), said(Column::NeedsInput, "#12 Failing", "Failing: ci / clippy | Open, Fix CI"));
    assert_eq!(at("unread", 0, "changes asked"), said(Column::NeedsInput, "#12 Passing", "Changes requested on #12 | Open, Fix review"));
    assert_eq!(at("failed", 0, "failing"), said(Column::NeedsInput, "#12 Failing", "Failed: cargo test: 2 failed | Open, Fix CI"));
    assert_eq!(at("asking", 0, "failing"), said(Column::NeedsInput, "#12 Failing", "Needs you: Drop the legacy table? | Open, Answer"));
    // A finished agent whose pull request is red: the words it had in Done and the fix it had there; with files left, Open instead of Review.
    assert_eq!(at("done", 0, "failing"), said(Column::NeedsInput, "#12 Failing", "Failing: ci / clippy | Open, Fix CI"));
    assert_eq!(at("done", 3, "failing"), said(Column::NeedsInput, "#12 Failing", "Failing: ci / clippy | Open, Fix CI"));
    assert_eq!(at("done", 0, "changes asked"), said(Column::NeedsInput, "#12 Passing", "Changes requested on #12 | Open, Fix review"));
    // An open pull request that waits or passes: Review and Ship, and the agent's own last words.
    assert_eq!(at("done", 0, "passing"), said(Column::ReviewReady, "#12 Passing", "Fixed the parser. | Review, Ship"));
    assert_eq!(at("idle", 0, "pending"), said(Column::ReviewReady, "#12 Pending", "Ready to look over | Review, Ship"));
    assert_eq!(at("none", 3, "passing"), said(Column::ReviewReady, "#12 Passing", "3 files to look over | Review, Ship"));
    // A pull request that is over: Done, with Open alone for a tab that is in no task.
    assert_eq!(at("done", 3, "merged"), said(Column::IdleDone, "#12 Merged", "Fixed the parser. | Open"));
    assert_eq!(at("done", 3, "closed"), said(Column::IdleDone, "#12 Closed", "Fixed the parser. | Open"));
    // What a card of the first tray had before this pack: no word of its pull request and no fix, though the pill was red.
    let before = card(agents("unread"), None, 0, Column::NeedsInput, false);
    assert_eq!(words(&before), "Fixed the parser. | Open");
}

#[test]
fn a_task_in_review_is_a_merge_card_once_its_folder_has_nothing_left_to_commit() {
    let task_at = |name: &str, files: usize, kind: &str| {
        let (agents, pr) = (agents(name), view_of(kind));
        let column = place(agents.looks, agents.attention, files, pr.as_ref());
        (column, words(&card(agents, pr.as_ref(), files, column, true)))
    };
    // Ready and nothing left: Merge, in front of the pull request's page that Ship opens.
    assert_eq!(task_at("done", 0, "passing"), (Column::ReviewReady, "Fixed the parser. | Review, Merge".to_string()));
    // Files left: they are committed first, so Ship, and the card says what it said.
    assert_eq!(task_at("done", 3, "passing"), (Column::ReviewReady, "Fixed the parser. | Review, Ship".to_string()));
    // Checks that run: the card says what it waits for, as a task in Done did, and has no Merge yet.
    assert_eq!(task_at("done", 0, "pending"), (Column::ReviewReady, "Waiting for checks: 2 of 3 still running | Review, Ship".to_string()));
    // Merged: Done, and Archive is the button again.
    assert_eq!(task_at("done", 0, "merged"), (Column::IdleDone, "Merged into main as #12 | Open, Archive".to_string()));
    // Red: the person is called, and Fix CI is the button in front of Merge, which a red pull request never has.
    assert_eq!(task_at("done", 0, "failing"), (Column::NeedsInput, "Failing: ci / clippy | Open, Fix CI".to_string()));
}

// ---- t5: rows made to hurt it ------------------------------------------------------------------------------------------------------------------

#[test]
fn hostile_pull_requests_place_a_card_by_what_is_known_and_never_by_a_guess() {
    let done = agents("done");
    let at = |files: usize, pr: &PrView| place(done.looks, done.attention, files, Some(pr));
    // No checks at all: nothing waits and nothing fails, and an open pull request is for review.
    let no_checks = PrView::of(&Pr { checks: Checks::of(Vec::new()), ..ready() });
    assert_eq!(pill(&card(done, Some(&no_checks), 0, Column::ReviewReady, false)), "#12 Open");
    assert_eq!(at(0, &no_checks), Column::ReviewReady);
    // A summary that says failing and names none of the checks (a list that was cut, a kind that is not known): failing all the same.
    let nameless = PrView::of(&Pr { checks: Checks { summary: Summary::Failing(2), items: Vec::new() }, ..ready() });
    assert_eq!((nameless.trouble.as_deref(), nameless.ci_failed), (Some("2 checks failing"), true));
    assert_eq!(at(0, &nameless), Column::NeedsInput);
    assert_eq!(words(&card(done, Some(&nameless), 0, Column::NeedsInput, false)), "2 checks failing | Open, Fix CI");
    // A merged pull request that is also a draft: merged is merged.
    let merged_draft = PrView::of(&Pr { state: PrState::Merged, draft: true, ..ready() });
    assert!(merged_draft.draft && !merged_draft.open);
    assert_eq!(at(0, &merged_draft), Column::IdleDone);
    assert_eq!(at(3, &merged_draft), Column::IdleDone);
    // A closed pull request whose checks failed and whose review asked for changes is not one to fix (`PrView::of` says so)...
    let closed_red = PrView::of(&Pr { state: PrState::Closed, checks: failing_checks(), review: Some(Review::ChangesRequested), ..ready() });
    assert_eq!((closed_red.ci_failed, closed_red.sent_back, closed_red.open), (false, false, false));
    assert_eq!(at(0, &closed_red), Column::IdleDone);
    assert_eq!(at(3, &closed_red), Column::IdleDone);
    // ...and a reading that says otherwise, made by hand, does not call the person either.
    let by_hand = PrView { ci_failed: true, sent_back: true, ..closed_red.clone() };
    assert_eq!(at(0, &by_hand), Column::IdleDone);
    assert_eq!(at(3, &by_hand), Column::IdleDone);
    // A draft that is red or was sent back is nobody's to review or fix yet: the card lies where its folder puts it.
    let draft_red = PrView::of(&Pr { draft: true, checks: failing_checks(), review: Some(Review::ChangesRequested), ..ready() });
    assert!(draft_red.draft && draft_red.ci_failed && draft_red.sent_back);
    assert_eq!(at(0, &draft_red), Column::IdleDone);
    assert_eq!(at(3, &draft_red), Column::ReviewReady);
    // A pull request that is open, ready and merges with a conflict says its own words, and the card is in review for it.
    let conflict = PrView::of(&Pr { mergeable: Mergeable::Conflicting, ..ready() });
    assert_eq!(at(0, &conflict), Column::ReviewReady);
}

#[test]
fn whatever_combination_of_facts_a_pull_request_has_a_card_lies_where_the_order_of_the_task_puts_it() {
    let base = PrView::of(&ready());
    for bits in 0..16u8 {
        let pr = PrView { open: bits & 1 != 0, draft: bits & 2 != 0, ci_failed: bits & 4 != 0, sent_back: bits & 8 != 0, ..base.clone() };
        for agents in &AGENTS {
            for files in FILES {
                let by_agents = classify_tab(agents.looks, agents.attention, files);
                let placed = place(agents.looks, agents.attention, files, Some(&pr));
                let facts = format!("{} / {} / open {} draft {} red {} sent back {}", agents.name, files_word(files), pr.open, pr.draft, pr.ci_failed, pr.sent_back);
                if matches!(by_agents, Column::NeedsInput | Column::Working) {
                    assert_eq!(placed, by_agents, "what asks or runs is placed by the agents: {facts}");
                } else if !pr.open {
                    assert_eq!(placed, Column::IdleDone, "a pull request that is over: {facts}");
                } else if pr.draft {
                    assert_eq!(placed, by_agents, "a draft places nothing: {facts}");
                } else if pr.ci_failed || pr.sent_back {
                    assert_eq!(placed, Column::NeedsInput, "red or sent back: {facts}");
                } else {
                    assert_eq!(placed, Column::ReviewReady, "open: {facts}");
                }
            }
        }
    }
}

/// A tab as `board_layout` hands it to `lay_out`: where its agents and its pull request put it.
fn tab(looks: &[Look], attention: bool, files: usize, pr: Option<&PrView>, head: Option<usize>) -> Placed {
    Placed { column: place(looks, attention, files, pr), plain: place(looks, false, files, pr), stand: stand_of(looks, attention), head, shell: false }
}

#[test]
fn a_helper_whose_pull_request_is_red_calls_for_the_person_from_under_its_managers_card_that_works() {
    let (working, done) = ([Look::Working], [Look::Done]);
    let red = view_of("failing");
    let manager = tab(&working, false, 0, None, None);
    // Before: the helper is Done with a red pill, the family stands in Working and nothing calls for the person.
    let helper_then = Placed { column: classify_tab(&done, false, 0), plain: classify_tab(&done, false, 0), stand: stand_of(&done, false), head: Some(0), shell: false };
    let then = lay_out(&[manager, helper_then]);
    assert_eq!((then.own.clone(), then.calls.clone()), (vec![Column::Working, Column::IdleDone], vec![false, false]));
    assert_eq!(Alerts::of(&then), Alerts { asking: 0, review: 0 });
    // Now: the helper's card is the one that is in Needs you, and the Manager's card is Running by its own agent. The pull request is the
    // helper's and not the Manager's (it is the pull request of the branch of the helper's folder).
    let helper = tab(&done, false, 0, red.as_ref(), Some(0));
    let laid = lay_out(&[manager, helper]);
    assert_eq!(laid.own, [Column::Working, Column::NeedsInput]);
    assert_eq!(laid.calls, [false, true], "the helper calls for the person and the Manager does not");
    assert_eq!(laid.needs(), 1);
    assert_eq!(laid.by_col[0], [0, 1], "the family stands in the first tray, its head first, as it does for a helper that asks");
    assert_eq!(laid.by_state[0], [1], "the List has the helper under Needs you...");
    assert_eq!(laid.by_state[1], [0], "...and the Manager under Running");
    assert_eq!(Alerts::of(&laid), Alerts { asking: 1, review: 0 });
    // The Manager's own pull request does not call for it while it works.
    let manager_red = tab(&working, false, 0, red.as_ref(), None);
    let helper_quiet = tab(&done, false, 0, None, Some(0));
    let quiet = lay_out(&[manager_red, helper_quiet]);
    assert_eq!((quiet.own.clone(), quiet.calls.clone()), (vec![Column::Working, Column::IdleDone], vec![false, false]));
    assert_eq!(Alerts::of(&quiet), Alerts { asking: 0, review: 0 });
}

#[test]
fn a_helper_with_a_red_pull_request_calls_for_the_person_beside_a_manager_that_asks() {
    let (waiting, done, unread) = ([Look::Waiting], [Look::Done], [Look::Done]);
    let manager = tab(&waiting, false, 0, None, None);
    // Beside a Manager that asks, a helper that did no more than end unseen travels with it and is not one more call.
    let ended = tab(&unread, true, 0, None, Some(0));
    assert_eq!(lay_out(&[manager, ended]).calls, [true, false]);
    // One whose pull request is red is a call of its own: the Manager asks a question, and the helper's pull request fails.
    let red = view_of("failing");
    let helper = tab(&done, false, 0, red.as_ref(), Some(0));
    let laid = lay_out(&[manager, helper]);
    assert_eq!(laid.calls, [true, true]);
    assert_eq!(laid.needs(), 2);
    assert_eq!(Alerts::of(&laid), Alerts { asking: 2, review: 0 });
}

#[test]
fn the_bar_counts_by_the_same_function_as_the_trays_a_card_in_review_is_one_to_review() {
    let done = [Look::Done];
    let (green, red, merged) = (view_of("passing"), view_of("failing"), view_of("merged"));
    let of = |pr: Option<&PrView>| Alerts::of(&lay_out(&[tab(&done, false, 0, pr, None)]));
    assert_eq!(of(None), Alerts { asking: 0, review: 0 });
    assert_eq!(of(red.as_ref()), Alerts { asking: 1, review: 0 });
    assert_eq!(of(green.as_ref()), Alerts { asking: 0, review: 1 });
    assert_eq!(of(merged.as_ref()), Alerts { asking: 0, review: 0 });
    // Words and number of the badge follow: red is urgent, ready to review is the quieter one.
    assert_eq!(of(red.as_ref()).badge().as_deref(), Some("1"));
    assert!(of(red.as_ref()).urgent() && !of(green.as_ref()).urgent());
    assert_eq!(of(green.as_ref()).words(), "1 to review");
}

// ---- t3: how often the Board asks GitHub ---------------------------------------------------------------------------------------------------

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

/// How many pull requests the Board sends for at `at`, for the one folder it has (the slot to ask is free; the slot to count is not wanted).
fn asks_at(cache: &mut HashMap<PathBuf, Reading>, want: &[(PathBuf, Option<String>)], at: Instant) -> usize {
    plan(cache, want, at, Slots { count: false, ask: true }).ask.len()
}

#[test]
fn a_pull_request_is_asked_again_no_faster_than_the_watcher_says_and_a_failure_makes_it_longer() {
    let root = PathBuf::from("/tmp/cursio-placing-pace");
    let want = vec![(root.clone(), Some("feature".to_string()))];
    let mut cache: HashMap<PathBuf, Reading> = HashMap::new();
    let (t0, branch) = (Instant::now(), "feature".to_string());
    // The first ask goes at once, and none goes while it is out.
    assert_eq!(asks_at(&mut cache, &want, t0), 1);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(1)), 0);
    // Checks that run: again after 15 seconds, and not a second before.
    store_asked(&mut cache, root.clone(), branch.clone(), Ok(pr_of("pending")), t0 + secs(2));
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(2 + 14)), 0);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(2 + 15)), 1);
    // Checks that are done: after two minutes.
    store_asked(&mut cache, root.clone(), branch.clone(), Ok(pr_of("passing")), t0 + secs(20));
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(20 + 119)), 0);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(20 + 120)), 1);
    // A failure that may mend is waited out twice as long, and the next one twice as long again.
    let offline = || Err(Error::Offline { output: "no network".to_string() });
    store_asked(&mut cache, root.clone(), branch.clone(), offline(), t0 + secs(200));
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(200 + 239)), 0);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(200 + 240)), 1);
    store_asked(&mut cache, root.clone(), branch.clone(), offline(), t0 + secs(440));
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(440 + 479)), 0);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(440 + 480)), 1);
    // One that waiting does not mend (no sign-in) is waited out at the longest: half an hour.
    store_asked(&mut cache, root.clone(), branch.clone(), Err(Error::GhNotSignedIn), t0 + secs(920));
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(920 + 1799)), 0);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(920 + 1800)), 1);
}

#[test]
fn nothing_is_asked_while_the_window_cannot_be_seen_and_the_ask_that_waited_goes_when_it_can() {
    let root = PathBuf::from("/tmp/cursio-placing-hidden");
    let want = vec![(root.clone(), Some("feature".to_string()))];
    let mut cache: HashMap<PathBuf, Reading> = HashMap::new();
    let t0 = Instant::now();
    assert_eq!(asks_at(&mut cache, &want, t0), 1);
    store_asked(&mut cache, root.clone(), "feature".to_string(), Ok(None), t0 + secs(1));
    // Hidden, however late: nothing. Shown again: at once.
    show_to(&mut cache, false);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(1 + 3600)), 0);
    show_to(&mut cache, true);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(1 + 3600)), 1);
    // A person's refresh lets the watcher go (`ask_again`), and a window that is hidden still asks nothing for it.
    store_asked(&mut cache, root.clone(), "feature".to_string(), Ok(None), t0 + secs(3700));
    ask_again(&mut cache, &root);
    show_to(&mut cache, false);
    assert_eq!(asks_at(&mut cache, &want, t0 + secs(3701)), 0);
}

// ---- the table, for the report -------------------------------------------------------------------------------------------------------------

#[test]
#[ignore = "prints the 112 rows of the table for the report: cargo test placing::tests::prints -- --ignored --nocapture"]
fn prints_the_table_of_every_row_for_the_report() {
    println!("| agents | folder | pull request | before: tray | before: card says and offers | now: tray | now: card says and offers | note |");
    println!("|---|---|---|---|---|---|---|---|");
    for (agents, kind, files, before, now) in rows() {
        let pr = view_of(kind);
        // What the card said before this pack: the card of Needs you read nothing of the pull request's trouble and offered no fix for it.
        let was = words(&card(agents, pr.as_ref().filter(|_| before != Column::NeedsInput), files, before, false));
        let is = words(&card(agents, pr.as_ref(), files, now, false));
        let red = matches!(kind, "failing" | "changes asked");
        let note = match (before, kind) {
            (Column::IdleDone | Column::ReviewReady, _) if red => format!("red pull request under {}", before.label()),
            (Column::ReviewReady, "merged" | "closed") => "pull request over, under Review".to_string(),
            (Column::IdleDone, "pending" | "passing") if matches!(agents.name, "done" | "idle" | "none") => "open pull request under Done".to_string(),
            (Column::NeedsInput, _) if red && was != is => "red pull request under Needs you, not said and no fix".to_string(),
            _ => String::new(),
        };
        let (was, is) = (if was == is { "same".to_string() } else { was }, is);
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            agents.name,
            files_word(files),
            kind,
            before.label(),
            was,
            now.label(),
            is,
            if before == now { note } else { format!("{note}{}moves", if note.is_empty() { "" } else { "; " }) }
        );
    }
}
