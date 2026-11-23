//! The Sessions list in groups, through the real input path: the funnel's `Group by` lines, a head over each group with its rows under it, a press on a
//! head that folds the group, and the order of the groups when it is the person's. What a row is grouped under and how the groups are ordered are with their
//! code (`session_groups`); these say that the window does what they say, and that a list that is not in groups is the list it was.

use super::session_archive_tests::{described, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{click, drawn};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A session of Codex that was last at work `minutes` ago.
fn codex(id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past { product: sessions::Product::Codex, ..past(id, title, minutes) }
}

/// Two sessions of Claude Code and two of Codex, newest first, with ids of this test's own (the marks file of a test run is one for the whole process).
pub(super) fn four(prefix: &str) -> Vec<sessions::Past> {
    vec![
        past(&format!("{prefix}-1"), "Fix the loader", 10),
        codex(&format!("{prefix}-2"), "Write the changelog", 20),
        past(&format!("{prefix}-3"), "Add the cache", 30),
        codex(&format!("{prefix}-4"), "Tune the build", 40),
    ]
}

/// The funnel opened, and one of its lines pressed.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &str) {
    click(cx, handle, "session", "sessions-filter");
    click(cx, handle, "session", line);
    settle(cx, handle);
}

/// The titles of the rows in the order the harness lists them.
fn titles_in(out: &str) -> Vec<&'static str> {
    let all = ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"];
    out.lines().filter(|line| line.starts_with("session ")).filter_map(|line| all.into_iter().find(|title| line.contains(title))).collect()
}

#[gpui_kit::test]
fn a_list_grouped_by_agent_has_a_head_over_each_agent_with_its_rows_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, four("grouping-agent"));
    settle(cx, handle);
    assert!(drawn(cx, handle, "session-group-head-").is_empty(), "a list that is not in groups has no head");
    assert!(!described(cx, &view).contains("sessions grouped"), "{}", described(cx, &view));
    assert_eq!(titles_in(&described(cx, &view)), ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"], "the newest first, as it was");

    choose(cx, handle, "session-group-by-agent");
    assert_eq!(drawn(cx, handle, "session-group-head-"), ["session-group-head-0", "session-group-head-1"], "one head for each agent");
    let out = described(cx, &view);
    assert!(out.contains("sessions grouped: agent"), "{out}");
    // The group with the newest session is first, and each head says how many rows are under it.
    assert!(out.contains("sessions group 0: agent:claude \"Claude Code\" 2 rows, open"), "{out}");
    assert!(out.contains("sessions group 1: agent:codex \"Codex\" 2 rows, open"), "{out}");
    assert_eq!(titles_in(&out), ["Fix the loader", "Add the cache", "Write the changelog", "Tune the build"], "the rows stand under their heads, the newest first in each");
    // The rows are the same rows: the key's walk and the probes count them as rows, not heads.
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 4, "four rows are drawn: {:?}", drawn(cx, handle, "session-earlier-"));

    // None puts the list back as it was.
    choose(cx, handle, "session-group-by-none");
    assert!(drawn(cx, handle, "session-group-head-").is_empty(), "no head again");
    assert_eq!(titles_in(&described(cx, &view)), ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"]);
}

#[gpui_kit::test]
fn a_press_on_a_head_folds_its_group_and_a_second_press_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, four("grouping-fold"));
    settle(cx, handle);
    choose(cx, handle, "session-group-by-agent");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 4);

    click(cx, handle, "session-group-head-", "session-group-head-0");
    let out = described(cx, &view);
    assert!(out.contains("sessions group 0: agent:claude \"Claude Code\" 2 rows, folded"), "{out}");
    assert!(out.contains("sessions group 1: agent:codex \"Codex\" 2 rows, open"), "{out}");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 2, "the two rows of the folded group are not drawn: {:?}", drawn(cx, handle, "session-earlier-"));
    assert_eq!(drawn(cx, handle, "session-group-head-").len(), 2, "both heads stay");

    click(cx, handle, "session-group-head-", "session-group-head-0");
    assert!(described(cx, &view).contains("sessions group 0: agent:claude \"Claude Code\" 2 rows, open"), "{}", described(cx, &view));
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 4, "the rows are back");
}

#[gpui_kit::test]
fn grouped_by_updated_the_days_stand_newest_first_and_by_hand_a_group_moves_down_one_place(cx: &mut TestAppContext) {
    // Now, three days ago and forty: three groups of the way `Updated`. The first is no minutes ago, so that it is today whatever the hour of the run.
    let list = vec![past("grouping-day-1", "Fix the loader", 0), past("grouping-day-2", "Write the changelog", 60 * 24 * 3), past("grouping-day-3", "Add the cache", 60 * 24 * 40)];
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    choose(cx, handle, "session-group-by-updated");
    let out = described(cx, &view);
    assert!(out.contains("sessions group 0: updated:0 \"Today\" 1 rows, open"), "{out}");
    assert!(out.contains("sessions group 1: updated:2 \"This week\" 1 rows, open"), "{out}");
    assert!(out.contains("sessions group 2: updated:4 \"Older\" 1 rows, open"), "{out}");

    // The order by hand: the menu of a head moves the group one place down, and the order stays that.
    choose(cx, handle, "session-group-order-hand");
    assert!(described(cx, &view).contains("sessions grouped: updated, by hand"), "{}", described(cx, &view));
    click(cx, handle, "session-group-head-", "session-group-menu-0");
    click(cx, handle, "session-group-do-", "session-group-do-down");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("sessions group 0: updated:2 \"This week\""), "the second is first now: {out}");
    assert!(out.contains("sessions group 1: updated:0 \"Today\" 1 rows, open"), "and Today is second, and still open: a press on the button of the menu is not a press on the head, which folds: {out}");
    // The order by what was written to last is the other line of the funnel: it puts Today first again.
    choose(cx, handle, "session-group-order-updated");
    assert!(described(cx, &view).contains("sessions group 0: updated:0 \"Today\""), "by what was written to last again: {}", described(cx, &view));
}

#[gpui_kit::test]
fn the_cut_of_the_list_and_its_counts_are_the_flat_lists_when_it_is_in_groups(cx: &mut TestAppContext) {
    // Fifteen sessions: the list shows twelve and `More sessions (3)` stands for the rest, grouped or not.
    let list: Vec<sessions::Past> = (0..15).map(|at| past(&format!("grouping-cut-{at}"), &format!("Session {at}"), 10 + at)).collect();
    let (_guard, handle, view) = panel(cx, 244.0, list);
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"], "the flat list has its row for the rest");
    choose(cx, handle, "session-group-by-agent");
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"], "and so has the list in groups");
    let out = described(cx, &view);
    assert!(out.contains("sessions group 0: agent:claude \"Claude Code\" 12 rows, open"), "{out}");
    assert!(out.contains("sessions listed: 15 (0 pinned, 0 more archived)"), "{out}");
}
