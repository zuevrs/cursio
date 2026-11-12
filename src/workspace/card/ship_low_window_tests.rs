//! The Changes panel in a window that is low (the layout hunt's R02): the box of the commit is 72 points and stands at the foot of the panel, and in a panel of about 250 points the list
//! over it had 34 points left, so the header of the list, the Ask and Fold buttons, lay under the box with nothing to scroll. Under `ONE_COLUMN_UNDER` the header, the list and the box scroll
//! as one column, the box the last of it; above it the panel is as it was. The window is GPUI's test platform, a Mac's: what is read is where the controls were drawn.
//!
//! The project is a real folder with git in it and the agent is a program of `sh` that is never asked (see the file of the `Write` button, whose helpers these are).

use super::*;
use std::collections::BTreeMap;

/// The window resized to `height` (its width stays the one of the harness), and where the last frame drew every control.
fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, height: f32) -> BTreeMap<String, [f32; 4]> {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(height)));
        // The platform's callback cannot re-enter the window that is being updated, so the new size is taken here.
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    spots(cx, handle, "")
}

/// Where the list of changes scrolls: its top, and its height.
fn viewport(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    let bounds = view.read_with(cx, |ws, _| ws.files.card.scroll_changes.bounds());
    (f32::from(bounds.origin.y), f32::from(bounds.size.height))
}

/// The panel's own box, whose height the window's is not: the bar or the gutter over it and the gutter under it come off.
fn panel_of(seen: &BTreeMap<String, [f32; 4]>) -> [f32; 4] {
    *seen.get("files-edge").unwrap_or_else(|| panic!("the panel's edge is drawn: {:?}", seen.keys().collect::<Vec<_>>()))
}

/// The one number the panel's choice turns on, as the test reads it: a panel under this many points scrolls as one column (`ONE_COLUMN_UNDER`). The heights below keep well clear of it,
/// and each says which side of it the panel is, so that a window height that does not make such a panel is found at once.
const BOUNDARY: f32 = 340.0;

#[gpui_kit::test]
fn a_low_panel_scrolls_as_one_column_and_the_box_of_the_commit_is_reached_by_scrolling_not_laid_over_the_header(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("ship-low-column");
    let (_guard, handle, view) = thread_with_changes(cx, &project, "sh -c true");
    for height in [250.0, 290.0, 330.0] {
        let seen = at(cx, handle, height);
        let panel = panel_of(&seen);
        assert!(panel[3] < BOUNDARY, "{height}: the panel is low: {panel:?}");
        // The list has the room of the panel to scroll in, and not what the box leaves of it.
        let (top, room) = viewport(cx, &view);
        assert!(room >= 120.0, "{height}: the list scrolls in {room} points (from {top}) of a panel of {panel:?}");
        assert!(top + room <= panel[1] + panel[3] + 0.5, "{height}: the list ends inside the panel: {top} {room} {panel:?}");
        // The header is over the box and not under it, wherever the box is drawn (it may lie below the viewport until the list is scrolled).
        let fold = seen["changes-fold"];
        if let Some(message) = seen.get("ship-message") {
            assert!(fold[1] + fold[3] <= message[1] + 0.5, "{height}: the header's Fold {fold:?} is over the box {message:?}, not under it");
        }
        // Scrolled to its end, the box is whole inside the viewport: it can be reached and typed in.
        view.read_with(cx, |ws, _| ws.files.card.scroll_changes.scroll_to_bottom());
        let seen = at(cx, handle, height);
        let (top, room) = viewport(cx, &view);
        let message = *seen.get("ship-message").unwrap_or_else(|| panic!("{height}: the box is drawn when the list is at its end: {:?}", seen.keys().collect::<Vec<_>>()));
        assert!(message[1] >= top - 0.5 && message[1] + message[3] <= top + room + 0.5, "{height}: the box {message:?} is in the viewport (from {top}, {room} high) when the list is at its end");
    }
}

#[gpui_kit::test]
fn a_panel_with_the_room_keeps_the_box_at_its_foot_and_the_header_where_it_was(cx: &mut TestAppContext) {
    if crate::disk::git().is_none() {
        return;
    }
    let project = project("ship-low-room");
    let (_guard, handle, view) = thread_with_changes(cx, &project, "sh -c true");
    let mut stood = Vec::new();
    for height in [420.0, 600.0, 836.0] {
        let seen = at(cx, handle, height);
        let panel = panel_of(&seen);
        assert!(panel[3] >= BOUNDARY, "{height}: the panel has the room: {panel:?}");
        let (message, fold) = (seen["ship-message"], seen["changes-fold"]);
        let (top, room) = viewport(cx, &view);
        // The box is under the list's own scrolling, at the panel's foot: the same distance from its bottom whatever the height, and the header the same from its top.
        assert!(message[1] >= top + room - 0.5, "{height}: the box {message:?} is under the list (from {top}, {room} high), at the foot");
        stood.push((panel[1] + panel[3] - (message[1] + message[3]), fold[1] - panel[1]));
    }
    for pair in stood.windows(2) {
        assert!((pair[0].0 - pair[1].0).abs() <= 0.5, "the box stands the same way from the panel's bottom at every height: {stood:?}");
        assert!((pair[0].1 - pair[1].1).abs() <= 0.5, "the header stands the same way from the panel's top at every height: {stood:?}");
    }
}

#[test]
fn a_panel_under_the_least_height_is_one_column_and_one_at_it_or_over_it_is_not() {
    use crate::workspace::card::ship_view::{ONE_COLUMN_UNDER, one_column};
    assert_eq!(ONE_COLUMN_UNDER, BOUNDARY, "the number that the heights of these tests keep clear of");
    assert!(one_column(ONE_COLUMN_UNDER - 0.5) && one_column(0.0));
    assert!(!one_column(ONE_COLUMN_UNDER) && !one_column(1000.0));
}
