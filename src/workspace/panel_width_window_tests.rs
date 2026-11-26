//! The window that reads the width of the work panel (his A1089a, way B of the sessions study): the ways in (Cmd+B on the Files, Cmd+E, Alt+Cmd+C and Review on the Changes), the share that the
//! first frame makes of a width in points from a layout of before, the panel that goes along with a window made wider or narrower, and the window too narrow to hold it. GPUI's test platform with
//! the app's keys; the panes are stand-ins. The sums are `panel_width_tests`.

use super::files_panel::{Made, wanted_width};
use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The window made `width` wide and told that it was, as the platform does: a `resize` alone leaves the layout at the old width.
fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(836.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// A window of one tab of one pane, `width` wide, with the keyboard in the pane as it is in a window that somebody works in: a key reaches what has the keyboard. One pane, because the head of
/// the first of two would ask the panes for more room than their least in a window in one row (`first_card_least`), which is `one_row_least_tests`' and not what is read here.
fn window_of(cx: &mut TestAppContext, width: f32) -> Scene {
    let scene = open(cx, &[&[1]]);
    resize(cx, scene.1, width);
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.focus_current(window, cx));
    scene
}

/// Whether the panel is open, and the tab it shows.
fn standing(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (bool, card::View) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.files.open, ws.files.card.view)
    })
}

/// How wide the panel was drawn in the last frame: 0 where it is shut or has no room.
fn drawn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| workspace.read(cx).files.drawn.get())
}

/// The room that the panes and the panel share in a window `width` wide, as the window works it out: the window less the list and the ground the cards leave.
fn room_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, width: f32) -> f32 {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (width - ws.list_edges(width).list() - ws.margins(width).across()).max(0.0)
    })
}

#[gpui_kit::test]
fn command_b_opens_a_shut_panel_on_the_files_whatever_tab_it_was_left_on_and_puts_an_open_one_away_from_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_of(cx, 1320.0);
    assert!(!standing(cx, &workspace).0, "the panel is shut at first");
    // The Changes were the tab that it was last on: the key still opens it on the Files.
    run(cx, handle, &workspace, |ws, _, _| ws.files.card.view = card::View::Changes);
    press(cx, handle, "cmd-b");
    assert_eq!(standing(cx, &workspace), (true, card::View::Files), "Cmd+B opens a shut panel on the Files tab");
    press(cx, handle, "cmd-e");
    assert_eq!(standing(cx, &workspace), (true, card::View::Changes), "Cmd+E shows the Changes in the same panel");
    press(cx, handle, "cmd-b");
    assert!(!standing(cx, &workspace).0, "Cmd+B puts the panel away from whichever tab it shows");
    assert_eq!(drawn(cx, &workspace), 0.0, "and nothing of it is drawn");
}

#[gpui_kit::test]
fn command_e_alt_command_c_and_review_each_open_a_shut_panel_on_the_changes(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_of(cx, 1320.0);
    for way in ["cmd-e", "alt-cmd-c", "review"] {
        press(cx, handle, "cmd-b");
        assert_eq!(standing(cx, &workspace), (true, card::View::Files), "{way}: the panel is open on the Files to begin with");
        press(cx, handle, "cmd-b");
        assert!(!standing(cx, &workspace).0, "{way}: and shut again");
        if way == "review" {
            // What the card at the end of a turn does when Review is pressed (`ChatEvent::Review`, `forms.rs`): the window is asked for the Changes.
            run(cx, handle, &workspace, |ws, window, cx| ws.card_open(card::View::Changes, window, cx));
        } else {
            press(cx, handle, way);
        }
        assert_eq!(standing(cx, &workspace), (true, card::View::Changes), "{way} opens a shut panel on the Changes tab");
        assert!(drawn(cx, &workspace) > 0.0, "{way}: and it is drawn");
        run(cx, handle, &workspace, |ws, window, cx| ws.toggle_files(window, cx));
    }
}

#[gpui_kit::test]
fn the_panel_is_half_the_room_and_goes_along_with_the_window_and_a_share_that_was_made_goes_along_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_of(cx, 1000.0);
    press(cx, handle, "cmd-b");
    let room = room_of(cx, &workspace, 1000.0);
    assert_eq!(drawn(cx, &workspace), wanted_width(None, room), "half the room when nobody has taken the edge");
    resize(cx, handle, 1600.0);
    let room = room_of(cx, &workspace, 1600.0);
    assert_eq!(drawn(cx, &workspace), wanted_width(None, room), "a wider window takes the panel along: it is still half the room");
    // The edge was taken to 40 in 100 of the room: that share is what is kept, in a wide window and in a narrower one.
    run(cx, handle, &workspace, |ws, _, _| ws.files.width = Some(Made::Share(0.4)));
    assert_eq!(drawn(cx, &workspace), wanted_width(Some(Made::Share(0.4)), room), "the share that was made at 1600");
    resize(cx, handle, 1200.0);
    let room = room_of(cx, &workspace, 1200.0);
    assert_eq!(drawn(cx, &workspace), wanted_width(Some(Made::Share(0.4)), room), "and the same share at 1200");
}

#[gpui_kit::test]
fn a_width_in_points_from_a_layout_of_before_is_the_width_at_first_and_a_share_from_the_first_frame_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_of(cx, 1320.0);
    run(cx, handle, &workspace, |ws, window, cx| {
        ws.files.width = Some(Made::Points(500.0));
        ws.toggle_files(window, cx);
    });
    let room = room_of(cx, &workspace, 1320.0);
    assert_eq!(drawn(cx, &workspace), 500.0, "the panel begins as wide as the layout said");
    let width = cx.update(|cx| workspace.read(cx).files.width);
    let Some(Made::Share(share)) = width else { panic!("the first frame made the width a share: {width:?}") };
    assert!((share - 500.0 / room).abs() < 1e-4, "{share} is 500 of the room {room}");
    resize(cx, handle, 1600.0);
    let room = room_of(cx, &workspace, 1600.0);
    assert_eq!(drawn(cx, &workspace), (share * room).round(), "from then on it is a share: a wider window takes it along");
}

#[gpui_kit::test]
fn a_width_that_is_no_number_is_dropped_by_the_first_frame_and_the_panel_begins_as_it_does(cx: &mut TestAppContext) {
    for wild in [f32::NAN, f32::INFINITY, -5.0, 0.0] {
        let (_guard, handle, workspace) = window_of(cx, 1320.0);
        run(cx, handle, &workspace, |ws, window, cx| {
            ws.files.width = Some(Made::Points(wild));
            ws.toggle_files(window, cx);
        });
        let room = room_of(cx, &workspace, 1320.0);
        assert_eq!(cx.update(|cx| workspace.read(cx).files.width), None, "{wild}: nothing is kept of it");
        assert_eq!(drawn(cx, &workspace), wanted_width(None, room), "{wild}: the panel is half the room");
    }
}

#[gpui_kit::test]
fn a_window_too_narrow_for_the_least_panel_beside_the_least_panes_hides_the_panel_and_a_wide_one_brings_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window_of(cx, 600.0);
    press(cx, handle, "cmd-b");
    let said = cx.update(|cx| workspace.read(cx).describe_panels());
    assert!(said.contains("files no room"), "the panel is open and has no room: {said}");
    assert!(standing(cx, &workspace).0, "it stays open, as the layout says");
    assert_eq!(drawn(cx, &workspace), 0.0);
    resize(cx, handle, 1320.0);
    let said = cx.update(|cx| workspace.read(cx).describe_panels());
    assert!(said.contains(" wide") && !said.contains("no room"), "wide again, the panel is back: {said}");
    assert!(drawn(cx, &workspace) >= PANEL_LEAST);
}
