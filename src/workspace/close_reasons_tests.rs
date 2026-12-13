//! What closing a tab asks about, for each pane's facts (`close_reasons.rs`, b4154): the five reasons, a line each, for a tab that is not the one in front, and for the tab in front the old ones alone
//! (an agent that waits or works, and an agent that ended unseen beside one of those). No window and no agent: a pane is its facts, as the question reads them.

use super::close_ask::{Line, Stand, rows};
use super::close_reasons::{Facts, reasons};
use super::tab_ops::Busy;
use super::*;

/// A pane that holds nothing to be asked about: a shell that did not ring.
fn quiet(pane: PaneId) -> Facts {
    Facts { pane, who: format!("pane {pane}"), busy: None, agent: false, rings: false, by_hand: false, ended: Stand::Unseen }
}

/// An agent at rest that was looked at.
fn agent(pane: PaneId) -> Facts {
    Facts { agent: true, ..quiet(pane) }
}

fn waits(pane: PaneId) -> Facts {
    Facts { busy: Some(Busy::Waiting), ..agent(pane) }
}

fn works(pane: PaneId) -> Facts {
    Facts { busy: Some(Busy::Working), ..agent(pane) }
}

/// An agent that ended its turn while nobody looked.
fn ended(pane: PaneId) -> Facts {
    Facts { rings: true, ..agent(pane) }
}

/// An agent that stopped with an error while nobody looked.
fn failed(pane: PaneId) -> Facts {
    Facts { ended: Stand::Failed, ..ended(pane) }
}

/// An agent that stopped at the limit of its plan while nobody looked.
fn limited(pane: PaneId) -> Facts {
    Facts { ended: Stand::Limit, ..ended(pane) }
}

/// A shell that rang, or a program of it ended, while nobody looked.
fn rang(pane: PaneId) -> Facts {
    Facts { rings: true, ..quiet(pane) }
}

/// A pane that the person marked as unread: it rings, by their hand.
fn marked(pane: PaneId) -> Facts {
    Facts { rings: true, by_hand: true, ..quiet(pane) }
}

/// What a card would name, in the order it reads them.
fn named(in_front: bool, panes: &[Facts]) -> Vec<(PaneId, Stand)> {
    let (lines, _) = rows(reasons(in_front, panes));
    lines.iter().map(|line| (line.pane, line.stand)).collect()
}

#[test]
fn each_of_the_five_reasons_is_one_line_for_a_tab_that_is_not_in_front() {
    let cases: [(&str, Facts, Stand); 5] = [
        ("an agent waits for the person", waits(1), Stand::Waiting),
        ("an agent is still working", works(1), Stand::Working),
        ("an agent ended and the answer was not seen", ended(1), Stand::Unseen),
        ("the person marked the pane as unread", marked(1), Stand::Marked),
        ("a shell rang since the person looked", rang(1), Stand::Output),
    ];
    for (why, facts, stand) in cases {
        assert_eq!(named(false, &[facts]), vec![(1, stand)], "{why}");
    }
}

#[test]
fn a_tab_names_every_pane_that_has_a_reason_and_none_that_has_not_in_the_order_they_are_read() {
    let panes = [rang(1), quiet(2), marked(3), agent(4), ended(5), works(6), waits(7)];
    assert_eq!(
        named(false, &panes),
        vec![(7, Stand::Waiting), (6, Stand::Working), (5, Stand::Unseen), (3, Stand::Marked), (1, Stand::Output)],
        "what waits for the person first, then what works, then what was not seen, marked and new; the quiet ones are not named"
    );
}

#[test]
fn a_tab_where_nothing_came_has_no_reason_in_front_or_behind() {
    let panes = [quiet(1), agent(2)];
    assert_eq!(reasons(false, &panes), Vec::<Line>::new(), "a shell that did not ring and an agent that was looked at are no reason");
    assert_eq!(reasons(true, &panes), Vec::<Line>::new());
    assert_eq!(reasons(false, &[]), Vec::<Line>::new(), "and a tab of no pane has none");
}

#[test]
fn the_tab_in_front_is_asked_about_for_the_old_reasons_alone() {
    let none = Vec::<(PaneId, Stand)>::new();
    assert_eq!(named(true, &[rang(1)]), none, "a shell that rang is looked at: no reason");
    assert_eq!(named(true, &[marked(1)]), none, "a mark that the person put on the pane in front is none either");
    assert_eq!(named(true, &[ended(1)]), none, "an agent that ended unseen is named only beside one that is busy");
    assert_eq!(named(true, &[works(1)]), vec![(1, Stand::Working)], "an agent at work is asked about, as always");
    assert_eq!(named(true, &[waits(1)]), vec![(1, Stand::Waiting)]);
    assert_eq!(
        named(true, &[works(1), ended(2), rang(3), marked(4)]),
        vec![(1, Stand::Working), (2, Stand::Unseen)],
        "beside a busy agent the one that ended unseen is named, as it was, and the shell that rang and the mark are not"
    );
}

#[test]
fn a_pane_that_the_person_marked_has_one_line_for_the_mark_and_none_for_the_ring_as_well() {
    let by_hand = Facts { agent: true, ..marked(1) };
    assert_eq!(named(false, &[by_hand]), vec![(1, Stand::Marked)], "an agent that was marked is a mark, not an answer that was not seen");
    assert_eq!(named(false, &[marked(2)]), vec![(2, Stand::Marked)], "a shell that was marked is a mark, not new output");
}

#[test]
fn a_ring_that_an_agents_own_work_explains_is_not_a_second_line() {
    assert_eq!(named(false, &[Facts { rings: true, ..waits(1) }]), vec![(1, Stand::Waiting)], "an ask that rang is the ask");
    assert_eq!(named(false, &[Facts { rings: true, ..works(1) }]), vec![(1, Stand::Working)]);
}

#[test]
fn an_agent_at_work_that_was_marked_has_a_line_for_each_and_the_work_is_read_first() {
    let both = Facts { rings: true, by_hand: true, ..works(1) };
    assert_eq!(named(false, &[both]), vec![(1, Stand::Working), (1, Stand::Marked)]);
}

#[test]
fn a_line_is_named_by_what_it_was_given_and_the_card_keeps_a_few_and_counts_the_rest() {
    let panes: Vec<Facts> = (0..8).map(rang).collect();
    let lines = reasons(false, &panes);
    assert_eq!(lines.len(), 8, "a line for each pane");
    assert_eq!(lines[3].who, "pane 3", "named as the pane was given");
    let (kept, more) = rows(lines);
    assert_eq!((kept.len(), more), (super::close_ask::MOST, 8 - super::close_ask::MOST));
}

#[test]
fn the_two_new_states_have_the_dot_of_what_was_not_looked_at_and_words_of_their_own() {
    let words: std::collections::HashSet<&str> = [Stand::Waiting, Stand::Working, Stand::Unseen, Stand::Marked, Stand::Output].into_iter().map(Stand::words).collect();
    assert_eq!(words.len(), 5, "five states, five sentences");
    assert_eq!(Stand::Marked.status(), mark::Status::Unseen);
    assert_eq!(Stand::Output.status(), mark::Status::Unseen);
    assert!(Stand::Waiting.runs() && Stand::Working.runs(), "what waits and what works is running");
    assert!(![Stand::Unseen, Stand::Marked, Stand::Output].iter().any(|stand| stand.runs()), "what was not looked at is not");
}

#[test]
fn an_agent_that_stopped_with_an_error_nobody_saw_is_named_as_failed_and_not_as_finished() {
    // The card of the Board says `Failed` of it, so the question must not say that it finished.
    assert_eq!(named(false, &[failed(1)]), vec![(1, Stand::Failed)]);
    assert_eq!(named(false, &[limited(1)]), vec![(1, Stand::Limit)], "a plan's limit is told as the limit, nothing is broken");
    assert_eq!(
        named(true, &[works(1), failed(2), limited(3), ended(4)]),
        vec![(1, Stand::Working), (2, Stand::Failed), (3, Stand::Limit), (4, Stand::Unseen)],
        "beside a busy agent in the tab in front each is named as it ended"
    );
    assert_eq!(named(true, &[failed(1)]), Vec::<(PaneId, Stand)>::new(), "alone in the tab in front it is looked at: no reason");
    assert_eq!(
        named(false, &[ended(1), failed(2), works(3), waits(4)]),
        vec![(4, Stand::Waiting), (3, Stand::Working), (2, Stand::Failed), (1, Stand::Unseen)],
        "what waits first, what works, what failed, and what finished well last"
    );
    assert_eq!(named(false, &[Facts { rings: false, ..failed(1) }]), Vec::<(PaneId, Stand)>::new(), "a failure that was looked at is no reason");
    assert_eq!(named(false, &[Facts { by_hand: true, ..failed(1) }]), vec![(1, Stand::Marked)], "a mark by hand is the one line, as it was");
}

#[test]
fn a_failure_has_words_and_a_dot_of_its_own_and_runs_nothing() {
    let all = [Stand::Waiting, Stand::Working, Stand::Program, Stand::Left, Stand::Failed, Stand::Limit, Stand::Unseen, Stand::Marked, Stand::Output];
    let words: std::collections::HashSet<&str> = all.into_iter().map(Stand::words).collect();
    assert_eq!(words.len(), all.len(), "a state, a sentence");
    assert!(Stand::Failed.words().contains("failed") && !Stand::Failed.words().contains("finished"));
    assert_eq!(Stand::Failed.status(), mark::Status::Failed);
    assert_eq!(Stand::Limit.status(), mark::Status::Limit, "the limit of a plan is never drawn as what is broken");
    assert!(!Stand::Failed.runs() && !Stand::Limit.runs(), "closing ends nothing that runs");
}
