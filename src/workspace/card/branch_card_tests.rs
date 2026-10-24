//! What the card of the popover adds to the plan (b123, the first point): every commit says how long ago it was written, in the one form the
//! window has for a length of time (`elapsed::span`, against a `now` that the plan is given, never the wall clock), the commit where the
//! branch left its base wears the base's name as a tag, and the card is as tall as the block's parts with the card's own room above and
//! below them. The panel draws the same plan without the ages; that is the window's to show (`branch_card_window_tests`).

use super::*;

fn plan_of(graph: Graph) -> Plan {
    let (ready, graph) = (ok_pr(pr(12, five(CheckState::Passed, 0))), Ok(graph));
    plan(&facts(&ready, &graph, None, false), None).unwrap()
}

fn ages(plan: &Plan) -> Vec<Option<&str>> {
    plan.rows.iter().map(|line| line.age.as_deref()).collect()
}

#[test]
fn every_commit_says_how_long_ago_it_was_written_and_in_the_form_the_window_has_for_a_span_and_in_no_other() {
    assert_eq!(ages(&plan_of(graph())), [Some("22m"), Some("58m"), Some("1h"), Some("2h"), Some("3h")]);
    // The ladder is `elapsed::span`'s whatever the length: seconds, minutes, hours, days, weeks, months and years.
    for (ago, said) in [(5, Some("5s")), (59 * 60, Some("59m")), (23 * 3600, Some("23h")), (3 * 86_400, Some("3d")), (20 * 86_400, None), (200 * 86_400, None), (800 * 86_400, None)] {
        let plan = plan_of(graph_from(&[("aaa1111", "One", ago, "branch", false), ("eee5555", "Start of it", ago + 10, "base", true)], 0, false));
        let span = crate::elapsed::span(ago);
        assert_eq!(plan.rows[0].age.as_deref(), Some(span.as_str()), "{ago} s ago");
        if let Some(said) = said {
            assert_eq!(span, said);
        }
    }
}

#[test]
fn the_ages_are_told_against_the_now_the_plan_is_given_and_a_commit_ahead_of_it_is_not_a_negative_time() {
    let (ready, graph) = (ok_pr(pr(12, five(CheckState::Passed, 0))), Ok(graph()));
    let mut later = facts(&ready, &graph, None, false);
    later.now = NOW + 2 * 3600;
    assert_eq!(ages(&plan(&later, None).unwrap()), [Some("2h"), Some("2h"), Some("3h"), Some("4h"), Some("5h")]);
    // A clock that is behind the commit's own (two computers) says `0s`, as every span of the window does for a count below zero.
    let mut behind = facts(&ready, &graph, None, false);
    behind.now = NOW - 7 * 86_400;
    assert_eq!(ages(&plan(&behind, None).unwrap()), [Some("0s"); 5]);
}

#[test]
fn a_row_of_an_older_server_that_has_no_time_still_reads_and_has_no_age() {
    // What `cursio git graph --json` of a server from before the field says: the row has no `time`.
    let graph: Graph = serde_json::from_value(json!({
        "base": "main", "branch": "cursio/rename", "earlier": 0,
        "rows": [
            { "oid": "aaa1111", "short": "aaa1111", "subject": "Newest", "author": "A", "lane": "branch", "parents": [], "refs": [] },
            { "oid": "eee5555", "short": "eee5555", "subject": "Start of it", "author": "A", "time": NOW - 3 * 3600, "lane": "base", "parents": [], "refs": [], "fork": true },
        ]
    }))
    .expect("a row without a time is read");
    assert_eq!(ages(&plan_of(graph)), [None, Some("3h")]);
}

fn tags(plan: &Plan) -> Vec<Option<&str>> {
    plan.rows.iter().map(|line| line.tag.as_deref()).collect()
}

#[test]
fn the_fork_row_alone_wears_the_name_of_the_base_as_a_tag_whatever_the_base_is_called() {
    assert_eq!(tags(&plan_of(graph())), [None, None, None, None, Some("main")]);
    // The base is the one the pull request goes into.
    let (elsewhere, graph) = (ok_pr(Pr { base: "release".into(), ..pr(12, five(CheckState::Passed, 0)) }), Ok(graph()));
    assert_eq!(tags(&plan(&facts(&elsewhere, &graph, None, false), None).unwrap()), [None, None, None, None, Some("release")]);
    // No pull request: the base of the graph.
    let none = Ok(None);
    assert_eq!(tags(&plan(&facts(&none, &graph, None, false), None).unwrap()), [None, None, None, None, Some("main")]);
    // Where the log stops before the fork there is no row to wear it.
    let cut = graph_from(&[("aaa1111", "One", 60, "branch", false), ("bbb2222", "Two", 120, "branch", false)], 4, true);
    assert_eq!(tags(&plan_of(cut)), [None, None]);
}

#[test]
fn the_card_is_as_tall_as_the_blocks_parts_and_twelve_points_above_and_below_them_in_place_of_the_blocks_own_gap() {
    let (running, graph) = (ok_pr(pr(13, five(CheckState::Pending, 2))), Ok(graph()));
    let with_checks = plan(&facts(&running, &graph, None, true), None).unwrap();
    // The card's room, the head, the verdict, five rows, the checks line, the card's room.
    assert_eq!(card_height(&with_checks), 12.0 + 28.0 + 24.0 + 5.0 * 24.0 + 22.0 + 12.0);
    let ready = ok_pr(pr(12, five(CheckState::Passed, 0)));
    let with_foot = plan(&facts(&ready, &graph, None, true), None).unwrap();
    assert_eq!(card_height(&with_foot), 12.0 + 28.0 + 24.0 + 5.0 * 24.0 + 36.0 + 12.0);
    // The panel's block is as it was: its gap at the foot is the only room it keeps below.
    assert_eq!(height(&with_foot), 28.0 + 24.0 + 5.0 * 24.0 + 36.0 + 8.0);
    assert_eq!(card_height(&with_foot), height(&with_foot) - 8.0 + 2.0 * crate::design::card::PAD);
}
