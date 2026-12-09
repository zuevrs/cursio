//! A tab that is closed and brought back stands in the row where it stood (`ClosedTab::at`), as a browser's does. A tab that was closed by mistake came back at the end of the row, and with
//! six tabs open the person looked for it there. The panes are stand-ins (`door_tests`): nothing is started, and the programs are not kept (`closed_tab_keep_secs` 0), so the tab is made again.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_back_tests::{with, Scene};
use super::*;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9891;

fn row(ws: &Workspace) -> Vec<String> {
    ws.tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect()
}

/// A folder that is there, for every pane: a tab whose folder is gone is not brought back (`reopen_closed_tab`), and the panes of `tab_of` stand in a made-up one.
fn folders_that_are_there(ws: &Workspace, cx: &mut Context<Workspace>) {
    for pane in FIRST..FIRST + 4 {
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(std::env::temp_dir()));
    }
}

fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.closed_tab_keep_secs = 0;
        for (n, title) in ["alpha", "bravo", "charlie", "delta"].iter().enumerate() {
            tab_of(&mut ws, &[FIRST + n as PaneId], title, window, cx);
        }
        ws.active = 0;
        ws
    })
}

#[gpui_kit::test]
fn a_tab_that_is_closed_and_brought_back_stands_where_it_stood_and_is_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        folders_that_are_there(ws, cx);
        // The middle of the row.
        ws.close_tab_at(1, window, cx);
        assert_eq!(row(ws), ["alpha", "charlie", "delta"]);
        assert_eq!(ws.closed.first().and_then(|closed| closed.at), Some(1), "the record keeps where the tab stood");
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"], "it is back between the two it stood between");
        assert_eq!(ws.tabs[ws.active].name.as_deref(), Some("bravo"), "and it is the tab in front, as the one that comes back always is");

        // The start and the end of the row.
        ws.close_tab_at(0, window, cx);
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"], "the first comes back first");
        ws.close_tab_at(3, window, cx);
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"], "the last comes back last");
    });
}

#[gpui_kit::test]
fn tabs_that_were_closed_one_after_the_other_come_back_in_the_row_they_left_when_they_are_brought_back_latest_first(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        folders_that_are_there(ws, cx);
        // Charlie, then delta, then bravo: each one is the latest of the list when its turn comes, so each finds the row as it was when it left.
        for ix in [2, 2, 1] {
            ws.close_tab_at(ix, window, cx);
        }
        assert_eq!(row(ws), ["alpha"]);
        for _ in 0..3 {
            ws.reopen_closed_tab(0, window, cx);
        }
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"]);
    });
}

#[gpui_kit::test]
fn a_place_that_the_row_has_not_any_more_is_the_end_and_a_record_that_kept_none_is_where_a_new_tab_stands(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        folders_that_are_there(ws, cx);
        // Three tabs are closed and one is left in the row.
        ws.close_tab_at(3, window, cx);
        ws.close_tab_at(2, window, cx);
        ws.close_tab_at(1, window, cx);
        // The record of the first of them to come back (bravo) is one that was kept before places were: the new tab's own place, the end of the row.
        ws.closed[0].at = None;
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo"]);
        // A place far past the row (the row is shorter than when the tab left) is the end as well.
        ws.closed[0].at = Some(40);
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie"]);
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"]);
    });
}

#[gpui_kit::test]
fn a_pinned_tab_that_comes_back_stands_among_the_pinned_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    with(cx, handle, &workspace, |ws, window, cx| {
        folders_that_are_there(ws, cx);
        for ix in [0, 1] {
            let id = ws.tabs[ix].id;
            ws.set_pinned(id, true, cx);
        }
        assert_eq!(ws.tabs.iter().filter(|tab| tab.pinned).count(), 2);
        // Alpha and bravo are pinned; bravo is closed, and comes back pinned and second.
        ws.close_tab_at(1, window, cx);
        assert_eq!(ws.closed.first().map(|closed| (closed.pinned, closed.at)), Some((true, Some(1))));
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(row(ws), ["alpha", "bravo", "charlie", "delta"]);
        assert_eq!(ws.tabs.iter().map(|tab| tab.pinned).collect::<Vec<_>>(), [true, true, false, false]);
        // A tab that was not pinned stays out of the pinned ones, whatever place its record has.
        ws.close_tab_at(2, window, cx);
        ws.closed[0].at = Some(0);
        ws.reopen_closed_tab(0, window, cx);
        assert_eq!(ws.tabs.iter().map(|tab| tab.pinned).collect::<Vec<_>>(), [true, true, false, false]);
        assert_eq!(row(ws)[2], "charlie", "it is the first of the others and not among the pinned");
    });
}

#[test]
fn a_record_that_was_written_before_places_were_kept_has_none_and_a_place_is_written_only_where_there_is_one() {
    let old: crate::config::ClosedTab = serde_json::from_str(r#"{"title":"build","cwd":"/tmp"}"#).expect("an older record");
    assert_eq!(old.at, None);
    let kept = crate::config::ClosedTab { title: "build".into(), at: Some(3), ..Default::default() };
    let written = serde_json::to_string(&kept).expect("written");
    assert!(written.contains("\"at\":3"), "{written}");
    let none = serde_json::to_string(&old).expect("written");
    assert!(!none.contains("\"at\""), "{none}");
    assert_eq!(serde_json::from_str::<crate::config::ClosedTab>(&written).expect("read").at, Some(3));
}
