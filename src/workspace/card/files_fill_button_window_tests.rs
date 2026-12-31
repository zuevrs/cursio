//! The button of the head that fills the window with the panel and puts it back (`files_view::fill_tool`), as the window draws it and as a press on it works: that it is there, that it
//! does the work of the key, and that while the panel fills the window it is in sight and clear of the bar's buttons, so that a panel that covers the panes always has a way back.

use super::panel_window_tests::{Project, files_window};
use super::*;
use crate::config::InterfaceStyle;
use crate::testkit::steps::settle;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::TestAppContext;

/// The window the scenes are read in (`panel_window_tests`).
const SIZE: (f32, f32) = (1180.0, 760.0);

/// How close two edges are to be called one: half a point.
const SAME: f32 = 0.5;

fn fills(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.files.fills)
}

#[gpui_kit::test]
fn the_button_in_the_head_fills_the_window_and_the_same_button_puts_the_panel_back(cx: &mut TestAppContext) {
    let project = Project::make("fill-button");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    let seen = spots(cx, handle, "files-");
    assert!(seen.contains_key("files-fill"), "the head of the panel has the button: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!fills(cx, &view), "the panel is a card beside the panes at first");
    click(cx, handle, "", "files-fill");
    assert!(fills(cx, &view), "a press on the button fills the window");
    settle(cx, handle);
    assert!(spots(cx, handle, "files-").contains_key("files-fill"), "the same button is in the head while the panel fills the window");
    click(cx, handle, "", "files-fill");
    assert!(!fills(cx, &view), "a press on it then puts the panel back");
    settle(cx, handle);
    assert!(spots(cx, handle, "files-").contains_key("files-fill"), "and the button is in the head of the card again");
}

#[gpui_kit::test]
fn while_the_panel_fills_the_window_the_button_is_in_sight_inside_the_room_and_clear_of_the_bars_buttons(cx: &mut TestAppContext) {
    let project = Project::make("fill-way-back");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    let card = view.read_with(cx, |ws, _| ws.card_room(SIZE).files).expect("the card of the panel is drawn");
    click(cx, handle, "", "files-fill");
    // Time goes by for the glide, and the window is drawn with the panel where it ends.
    settle(cx, handle);
    let seen = spots(cx, handle, "");
    let (room, over, group_left) = view.read_with(cx, |ws, _| {
        let room = super::super::files_fill::fill_room(&ws.card_room(SIZE)).expect("the panel is drawn");
        (room, ws.bar_over_the_heads(), ws.sidebar.one_row.group_left.get())
    });
    assert!(room.x < card.x - SAME, "the room that the panel fills reaches over the panes that were beside the card: {room:?} and {card:?}");
    // The panel is in that room: the switch of its head stands over where the panes are.
    let files = seen.get("card-files").copied().unwrap_or_else(|| panic!("the head of the panel is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!(files[0] < card.x, "the head stands in the room and not in the card: {files:?} and {card:?}");
    // The way back is drawn, inside the room, and not under the buttons of the bar that lie over the right end of the head.
    let way_back = seen.get("files-fill").copied().unwrap_or_else(|| panic!("the way back is in sight: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!(way_back[0] >= room.x - SAME && way_back[0] + way_back[2] <= room.right() + SAME, "the way back is inside the room: {way_back:?} in {room:?}");
    if over {
        assert!(way_back[0] + way_back[2] <= group_left + SAME, "the way back ends at {} and the bar's buttons begin at {group_left}", way_back[0] + way_back[2]);
    }
}

#[gpui_kit::test]
fn a_press_on_the_button_starts_the_glide_where_motion_is_wanted_and_the_glide_is_over_when_time_has_passed(cx: &mut TestAppContext) {
    let project = Project::make("fill-glide");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    click(cx, handle, "", "files-fill");
    // The window has drawn the frame that found the panel filling: the move is on where the window moves things, and not where it does not.
    let on = view.read_with(cx, |ws, _| ws.files.fill_glide.is_some());
    assert_eq!(on, crate::design::springs::chrome_moves(), "the glide is begun where the chrome moves, and only there");
    settle(cx, handle);
    settle(cx, handle);
    let room = view.read_with(cx, |ws, _| super::super::files_fill::fill_room(&ws.card_room(SIZE)).expect("the panel is drawn"));
    assert_eq!(view.read_with(cx, |ws, _| ws.fill_glide_box(room)), None, "once the time has gone by the panel is in the room");
}

#[gpui_kit::test]
fn refresh_keeps_the_sheet_and_clicking_away_returns_to_the_dock(cx: &mut TestAppContext) {
    let project = Project::make("sheet-refresh");
    let (_guard, handle, view) = files_window(cx, InterfaceStyle::Classic, false, 520.0, &project);
    click(cx, handle, "", "files-fill");
    settle(cx, handle);
    click(cx, handle, "", "files-refresh");
    assert!(fills(cx, &view));
    crate::workspace::popover_kit::click_at(cx, handle, 4.0, SIZE.1 / 2.0);
    settle(cx, handle);
    assert!(!fills(cx, &view));
    assert!(view.read_with(cx, |ws, _| ws.files.open));
}
