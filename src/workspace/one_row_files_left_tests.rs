//! The panel of Files and Changes stays at the LEFT of the panes while the list of the tabs is at the right, whatever the list does at its edge (his A1181a, 2026-11-30, «файлы всегда слева, а
//! список справа»: with the list put away or hiding the panel went to the right edge and back, and the two buttons of the corner opened the wrong panel). A window of a Mac in one row has its
//! first card at the left wear the window's buttons: that is the head of the panel while it is open, and the head of the first pane while it is shut; the corner's own first button is the door
//! to Files there, and the list's door stands at the right end of the head at the window's right end, each button at the edge of the panel it opens.
//!
//! These tests read what the window does, which card wears the corner and which button is where, by comparing the window with itself. No size, colour or word is pinned here.
//!
//! A child of the file of the one row's tests: its window, its helpers and its words.

use super::*;
use crate::config::{TabsHide, TabsSide};

/// A window 1100 points wide with the list at the right edge, out of the layout (put away by a hand, or hiding in a drawer), one Thread pane, and the panel of Files `open` or shut. Mended to
/// the new fact (his A1405, rule 8): the first head draws the button of the window's menu only while a line of that menu is live, so an update waits in this window.
fn scene(cx: &mut TestAppContext, hides: bool, open_files: bool) -> Scene {
    open(cx, 1100.0, TabsLayout::Vertical, None, &[100], move |ws| {
        ws.update.rows = super::hidden::newer(1);
        ws.config.tabs_side = TabsSide::Right;
        if hides {
            ws.config.tabs_hide = TabsHide::Auto;
        } else {
            ws.sidebar.away = true;
        }
        ws.files.open = open_files;
    })
}

/// Which head wears the corner now: (the panel's, the first pane's).
fn wearers(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (bool, bool) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.corner_of_files().is_some(), ws.corner_of_pane(100).is_some())
    })
}

#[gpui_kit::test]
fn the_panel_of_files_is_the_first_card_at_the_left_and_wears_the_corner_while_it_is_open_and_the_first_pane_wears_it_while_it_is_shut(cx: &mut TestAppContext) {
    for hides in [false, true] {
        let (guard, handle, workspace) = scene(cx, hides, false);
        let shut = boxes(cx, handle);
        assert_eq!(wearers(cx, &workspace), (false, true), "hides {hides}: the panel is shut, so the first pane's head is the corner");
        drop(guard);
        let (_guard, handle, workspace) = scene(cx, hides, true);
        let open_now = boxes(cx, handle);
        let files = cx.update(|cx| workspace.read(cx).card_room((1100.0, 700.0)).files).expect("the panel is drawn");
        assert!(cx.update(|cx| workspace.read(cx).files_edge(1100.0).left()), "hides {hides}: the panel is at the left of the panes, as it is with the list shown");
        assert!((files.x - GUTTER).abs() < 0.5, "hides {hides}: it is the first card at the left edge: {files:?}");
        assert_eq!(wearers(cx, &workspace), (true, false), "hides {hides}: the panel is open, so its head is the corner and the first pane's is not");
        // The corner is one place: the same first button where the first pane wore it, and the room of the window's buttons begins at the edge of the card that wears it.
        let (before, now) = (shut["files"], open_now["files"]);
        assert!(before.iter().zip(now.iter()).all(|(a, b)| (a - b).abs() < 0.5), "hides {hides}: the door to Files stands where it stood: {before:?} {now:?}");
        let drag = open_now["one-row-drag"];
        assert!((drag[0] - files.x).abs() < 0.5, "hides {hides}: the room of the window's buttons is the panel's own left end: {drag:?} {files:?}");
        assert!(now[0] >= drag[0] + drag[2], "hides {hides}: the first button is clear of the window's buttons: {now:?} {drag:?}");
        // The first pane stands after the panel, with the window's menu in its head: the head that carries the window's lines is still the first pane's.
        assert!(open_now["pane-head-tile-100"][0] > files.right(), "hides {hides}: the pane is beside the panel, not under it");
        assert!(open_now.contains_key("bar-more"), "hides {hides}: the window's menu is in the head of the first pane: {:?}", names(&open_now));
    }
}

#[gpui_kit::test]
fn the_corner_holds_the_door_to_files_and_the_plus_and_the_list_door_is_the_last_button_of_the_window(cx: &mut TestAppContext) {
    let (guard, handle, _workspace) = scene(cx, false, false);
    let seen = boxes(cx, handle);
    assert!(seen["files"][0] < seen["new-tab"][0], "the door to Files is the first button of the corner, the plus after it: {:?} {:?}", seen["files"], seen["new-tab"]);
    assert!(seen["side-show"][0] > seen["pane-close-100"][0], "the list's door is after the cross of the head at the window's right end: {:?} {:?}", seen["side-show"], seen["pane-close-100"]);
    assert!(seen["side-show"][0] > seen["new-tab"][0], "and it is not in the corner at the left");
    // A list at the left is the other way round: its door is the first button of the corner and nothing of it stands at the far end. The window of the test is one at a time:
    // the first is let go before the second is opened.
    drop(guard);
    let (_guard, handle, _workspace) = open(cx, 1100.0, TabsLayout::Vertical, None, &[100], |ws| ws.sidebar.away = true);
    let seen = boxes(cx, handle);
    assert!(seen["side-show"][0] < seen["new-tab"][0], "a list at the left has its door first in the corner: {:?} {:?}", seen["side-show"], seen["new-tab"]);
    assert!(seen["side-show"][0] < seen["pane-close-100"][0], "and none at the far end of the head");
}

#[gpui_kit::test]
fn the_list_door_at_the_far_end_brings_the_list_back_or_its_drawer_as_the_corners_did(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, false, false);
    boxes(cx, handle);
    press(cx, handle, "side-show");
    let seen = boxes(cx, handle);
    assert!(!cx.update(|cx| workspace.read(cx).sidebar.away), "the door brought the list back into the layout");
    assert!(seen.contains_key("side-hide") && !seen.contains_key("side-show"), "the list is in the layout, so its own button puts it away and the head has no door: {:?}", names(&seen));
    drop(_guard);
    let (_guard, handle, workspace) = scene(cx, true, false);
    boxes(cx, handle);
    press(cx, handle, "tabs-list");
    let seen = boxes(cx, handle);
    let (said, one_row) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.describe_hiding(), ws.one_row(1100.0))
    });
    assert!(said.contains("drawer up (hand)") && one_row, "the door of a list that hides brought the drawer, and the list is still out of the layout: {said}");
    assert!(seen.contains_key("tabs-drawer"), "the drawer is drawn: {:?}", names(&seen));
}

#[gpui_kit::test]
fn the_door_to_files_in_the_corner_opens_and_shuts_the_panel_and_the_panel_does_not_cross_to_the_other_edge(cx: &mut TestAppContext) {
    for hides in [false, true] {
        let (_guard, handle, workspace) = scene(cx, hides, false);
        boxes(cx, handle);
        press(cx, handle, "files");
        boxes(cx, handle);
        assert!(cx.update(|cx| workspace.read(cx).files.open), "hides {hides}: the button opened the panel");
        let (left, drawn) = cx.update(|cx| (workspace.read(cx).files.at.get().left(), workspace.read(cx).files.drawn.get()));
        assert!(left && drawn > 0.0, "hides {hides}: the panel is drawn, at the left");
        assert_eq!(wearers(cx, &workspace), (true, false), "hides {hides}: and its head is the corner");
        // The same button is in the same place, now in the head of the panel, and it shuts it: the two buttons of the corner never open the wrong panel.
        press(cx, handle, "files");
        boxes(cx, handle);
        assert!(!cx.update(|cx| workspace.read(cx).files.open), "hides {hides}: the same button shut the panel");
        assert_eq!(wearers(cx, &workspace), (false, true), "hides {hides}: and the corner went back to the first pane");
    }
}

#[gpui_kit::test]
fn no_door_is_drawn_at_two_places_with_the_panel_open_at_the_left_of_a_window_in_one_row(cx: &mut TestAppContext) {
    const DOORS: [&str; 5] = ["files", "new-tab", "bar-more", "side-show", "tabs-list"];
    for hides in [false, true] {
        let (_guard, handle, _workspace) = scene(cx, hides, true);
        boxes(cx, handle);
        crate::probe::start_counting_places();
        let seen = boxes(cx, handle);
        let twice: Vec<String> = crate::probe::names_at_two_places().into_iter().filter(|line| DOORS.iter().any(|door| line.starts_with(&format!("{door} ")))).collect();
        assert!(seen.contains_key("files") && seen.contains_key("new-tab") && seen.contains_key("bar-more"), "hides {hides}: the doors are drawn: {:?}", names(&seen));
        assert!(twice.is_empty(), "hides {hides}: a door is drawn at two places: {twice:?}");
    }
}

#[gpui_kit::test]
fn with_the_list_in_the_layout_nothing_of_the_panel_wears_the_corner(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1100.0, TabsLayout::Vertical, None, &[100], |ws| {
        ws.config.tabs_side = TabsSide::Right;
        ws.files.open = true;
    });
    let seen = boxes(cx, handle);
    assert_eq!(wearers(cx, &workspace), (false, false), "no row is the window's, so no card wears its corner: {:?}", names(&seen));
    assert!(!seen.contains_key("one-row-drag"), "and no room of the window's buttons is drawn in a head: {:?}", names(&seen));
}
