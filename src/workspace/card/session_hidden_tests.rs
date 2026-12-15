//! The word under the Sessions list that says how many rows the field, the chips and the funnel are leaving out (b3712): there while some are left out, and nowhere else.

use super::session_archive_tests::{described, past, settle};
use super::session_doing_tests::type_in_the_field;
use super::session_flat_tests::panel_at_work;
use crate::workspace::popover_kit::drawn;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_filter_that_leaves_rows_out_says_how_many_under_the_list_and_no_filter_says_nothing(cx: &mut TestAppContext) {
    let list = vec![past("hidden-1", "Fix the loader", 30), past("hidden-2", "Write the changelog", 90), past("hidden-3", "Tune the build", 150)];
    let (_guard, handle, view) = panel_at_work(cx, &[("Review the plan", "Claude")], list);
    settle(cx, handle);
    assert!(drawn(cx, handle, "sessions-hidden").is_empty(), "nothing is asked for and nothing is left out: nothing is said");
    // One word: two of the three sessions do not have it, and the row at work, which does not, is the agent in front and stays.
    type_in_the_field(cx, handle, &view, "changelog");
    assert_eq!(drawn(cx, handle, "sessions-hidden"), ["sessions-hidden"], "the list says that some are left out");
    let said = described(cx, &view);
    // Mended to the new fact (b3723): the agent in front keeps its row whatever is typed, so only the two sessions are left out.
    assert!(said.contains("sessions hidden: 2\n"), "the two sessions; the row at work is in front and stays: {said}");
    // The field emptied: all of them are back, and the word is gone.
    type_in_the_field(cx, handle, &view, "");
    assert!(drawn(cx, handle, "sessions-hidden").is_empty(), "nothing is left out any more");
    assert!(!described(cx, &view).contains("sessions hidden"), "{}", described(cx, &view));
}

#[gpui_kit::test]
fn a_search_that_lets_no_session_through_says_so_once_and_does_not_count_what_it_left_out(cx: &mut TestAppContext) {
    let list = vec![past("none-1", "Fix the loader", 30), past("none-2", "Write the changelog", 90), past("none-3", "Tune the build", 150)];
    let (_guard, handle, view) = panel_at_work(cx, &[("main", "Claude")], list);
    // The agent of the tab is not at work, so no row stands in front of the sessions that are over.
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.status = None);
        view.update(cx, |_, cx| cx.notify());
    });
    settle(cx, handle);
    type_in_the_field(cx, handle, &view, "zzzq");
    assert_eq!(drawn(cx, handle, "state-sessions-nomatch"), ["state-sessions-nomatch"], "the list says that no session matches");
    assert!(drawn(cx, handle, "sessions-hidden").is_empty(), "and the sentence with its button is all that stands under the field: no count of what was left out");
    assert!(described(cx, &view).contains("sessions hidden: 3\n"), "a script is still told how many were left out: {}", described(cx, &view));
}
