//! What a door to the sessions does and does not do to the past rows of the list (`design61_sessions_one_column`, his A900b, A902 and A904, whose group `Earlier` these tests were written for;
//! mended to the new fact of his A1089a, rule 8): a window that was left with the flag set has the rows in a list and nothing in a strip, the sessions that run and no pane holds are no
//! rows while they run, and the funnel of the card keeps the two places and the switch `Show archived`. DELETED with the group (rule 8, they pinned its word, its fold, its own filter well
//! and the sizes of a funnel in a narrow column): the open group's growth in place, the keys that stepped back from its filter to its word and folded it, and the narrow column's well.
//! `past_rows_tests` has the rest of the rows.

use super::past_rows_tests::{column, described, rows, sessions_of, window_at};
use super::session_archive_tests::{described as panel_says, settle, ROOT};
use super::super::running_group::{since_words, Found};
use super::*;
use crate::config::TabsLayout;
use crate::sessions::{Known, Product, Running};
use crate::workspace::popover_kit::spots;
use gpui_kit::{Entity, TestAppContext};

/// A session of Claude Code that runs now in the folder of the project, as the pid file of the agent says.
fn running_session(id: &str, title: &str) -> Running {
    let now = sessions::wall_now();
    Running { product: Product::Claude, id: id.into(), folder: PathBuf::from(ROOT), title: title.into(), since: Some(now - Duration::from_secs(120)), at: now, known: Known::Pid, file: None, doing: None }
}

/// What the readers are said to have found for the project, believed for the next few seconds. No test has the homes of an agent, so no reader answers over it.
fn plant(cx: &mut TestAppContext, view: &Entity<Workspace>, list: Vec<Running>) {
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let now = sessions::wall_now();
            let words = list.iter().map(|one| since_words(now, one.since)).collect();
            ws.files.card.running.found = Some(Found { root: PathBuf::from(ROOT), all: false, list, words, at: Instant::now() });
            cx.notify();
        })
    });
}

/// A window that was left with the Sessions flag set has the past rows where the list of tabs is and no card where there is none (the card is for the moment a hand asked for it,
/// `sessions_card_tests`), and the clock sign of the bar is there only with the strip (one door for the sessions, and no card beside the column at 800 points either). MENDED to the new
/// fact (his A1089a, rule 8): the group was open for that flag; the rows are in the list with it or without.
#[gpui_kit::test]
fn a_window_left_with_the_sessions_flag_set_has_its_rows_in_a_list_and_nothing_in_a_strip(cx: &mut TestAppContext) {
    for (layout, width, in_list) in [(TabsLayout::Vertical, 1280.0, true), (TabsLayout::Vertical, 800.0, true), (TabsLayout::Horizontal, 1280.0, false)] {
        let (_guard, handle, view) = window_at(cx, width, layout, true, 3, sessions_of("left", 3));
        settle(cx, handle);
        let all = spots(cx, handle, "");
        let panels = view.read_with(cx, |ws, _| ws.describe_panels());
        assert_eq!(all.contains_key("side-past"), in_list, "{layout:?} at {width}: the rows are in the list, or there is none: {:?}", all.keys().collect::<Vec<_>>());
        assert!(!all.contains_key("sessions-project") && !all.contains_key("sessions-card"), "{layout:?} at {width}: no panel beside the panes and no card that nobody asked for: {panels}");
        assert_eq!(all.contains_key("sessions"), !in_list, "{layout:?} at {width}: the clock sign is the strip's: {:?}", all.keys().collect::<Vec<_>>());
        assert_eq!(panels.contains("sessions in the list"), in_list, "{layout:?} at {width}: {panels}");
    }
}

#[test]
fn the_row_that_lists_the_rest_says_show_n_more_in_the_list_and_keeps_the_panels_words() {
    assert_eq!(more_words(8, true), "Show 8 more");
    assert_eq!(more_words(8, false), "More sessions (8)", "the panel keeps its words");
}

// ---- no group Running ---------------------------------------------------------------------------------------------------------------------

/// A session that runs in another terminal and that no pane of this window holds is no past row while it runs, no group `Running` is drawn for it, and a script is told of none; it is an
/// ordinary row again once it stops. The harness's count is of the rows that the list shows.
/// MENDED to the new fact (his A1089a, rule 8): the test was written with no door asked, but what runs is read only while a hand has asked for the sessions (`running_now`: some readers
/// start a program, so the list does not ask them by itself, as the panel did not while it was shut), so the flag is set here as the key, the palette or the clock of the strip set it.
#[gpui_kit::test]
fn a_session_that_runs_and_no_pane_holds_is_no_past_row_and_no_group_running_is_drawn(cx: &mut TestAppContext) {
    let list = sessions_of("run", 4);
    let (_guard, handle, view) = column(cx, true, list.clone());
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 4, "four sessions are rows");
    plant(cx, &view, vec![running_session(&list[1].id, "Second")]);
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).running_ids(Path::new(ROOT), cx)), [list[1].id.clone()], "what runs is read for the rows");
    assert_eq!(rows(cx, handle).len(), 3, "and its session is left out of the rows while it runs");
    assert!(!panel_says(cx, &view).contains("Session run 1"), "{}", panel_says(cx, &view));
    let all = spots(cx, handle, "");
    assert!(all.keys().all(|name| !name.starts_with("sessions-running")), "no group `Running` is drawn: {:?}", all.keys().collect::<Vec<_>>());
    assert!(described(cx, &view).contains("past: on | 3 rows"), "the count is of the rows the list shows: {}", described(cx, &view));
    let told = cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).running_describe(Path::new(ROOT), &mut out, cx);
        out
    });
    assert!(told.is_empty(), "a script is told of no group: {told}");
    // It stops: the readers say so, and its row is back.
    plant(cx, &view, Vec::new());
    settle(cx, handle);
    assert_eq!(rows(cx, handle).len(), 4, "an ordinary row once it stops");
    assert!(described(cx, &view).contains("past: on | 4 rows"), "{}", described(cx, &view));
}

// ---- the funnel ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_funnels_switch_is_there_where_some_are_archived_or_it_is_on_and_only_in_the_card() {
    let place = |every, word, on| Funnel::Place { every, word, on };
    let project = Some(("This project", false));
    let lines = |archived, on| funnel_lines_in_list(project, Vec::new(), false, archived, on);
    // Some are archived: the two places, then the switch.
    assert_eq!(lines(Some(3), false), [place(false, "This project", true), place(true, "All folders", false), Funnel::Archived { count: 3, on: false }]);
    // None are and the switch is off: no line. On, the line stays, so that it can be turned off.
    assert_eq!(lines(Some(0), false), [place(false, "This project", true), place(true, "All folders", false)]);
    assert_eq!(lines(Some(0), true).last(), Some(&Funnel::Archived { count: 0, on: true }));
    // The panel has the fold at its foot: no line of the funnel's, whatever the switch says.
    assert_eq!(lines(None, true), lines(None, false));
    assert!(lines(None, true).iter().all(|line| !matches!(line, Funnel::Archived { .. })));
    // On another computer there are no places: the switch alone is a funnel.
    assert_eq!(funnel_lines_in_list(None, Vec::new(), false, Some(2), false), [Funnel::Archived { count: 2, on: false }]);
}
