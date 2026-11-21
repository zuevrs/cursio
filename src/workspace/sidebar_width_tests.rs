//! The window that follows the tab list's width (`window_follows_list`, his A1046a), in windows of GPUI's test platform: with the switch on a list that is put away asks for its width less and a list that comes back asks for it
//! again, never under the floors of 480 points and of 720 points less the list's width; with the switch off, or with the window full screen or near the width of its screen, or for a list that went for another reason (the
//! tabs went to the strip, the window was made too narrow for it), nothing is asked. The test platform makes a window the size it is asked for at once, as the system does a moment later, so a test reads the width that
//! the window has after its frame. The numbers themselves are pinned in `sidebar_width::tests`.

use super::sidebar_hide_tests::{Scene, edit, open_with, read, run, set_config};
use super::*;
use crate::config::{TabsHide, TabsLayout, TabsSide};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window `width` points wide with two tabs in the list at the side the file says (the left unless `side` says the right) and the switch as `on` says, drawn.
fn scene(cx: &mut TestAppContext, width: f32, on: bool, side: TabsSide) -> Scene {
    let scene = open_with(cx, width, 2, move |config| {
        config.tabs = TabsLayout::Vertical;
        config.tabs_side = side;
        config.window_follows_list = on;
    });
    frames(cx, scene.1);
    scene
}

/// Frames drawn, each after the window was told that its size may have changed, as the system tells it once it has made the window another size.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

/// How wide the window is, in points, as the platform has it now.
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    cx.update_window(handle, |_, window, _| f32::from(window.bounds().size.width)).expect("the window is open")
}

/// The window is made `width` points wide, as a hand does it, and drawn.
fn make(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)))).expect("the window is open");
    frames(cx, handle);
}

/// The palette's command that puts the list away, and the one that brings it back, each followed by the frames that show it.
fn put_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, Command::HideTabList);
    frames(cx, handle);
}

fn bring_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, Command::ShowTabList);
    frames(cx, handle);
}

#[gpui_kit::test]
fn with_the_switch_on_a_list_put_away_asks_for_its_width_less_and_a_list_brought_back_asks_for_it_again(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    let list = read(cx, &workspace, |ws| ws.side_width(1000.0));
    assert_eq!(list, 240.0, "the list is 240 points wide at rest");
    assert_eq!(width_of(cx, handle), 1000.0, "nothing was asked while the list stood");
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0, "the list's width less: the panes keep the width they had");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0, "and the same again when the list came back");
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0, "and it goes on as often as the list does");
}

#[gpui_kit::test]
fn a_list_at_the_right_edge_takes_its_width_off_the_window_the_same_way(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Right);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0);
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0);
}

#[gpui_kit::test]
fn the_window_is_never_asked_for_less_than_480_points_or_for_less_than_720_less_the_list(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 600.0, true, TabsSide::Left);
    let list = read(cx, &workspace, |ws| ws.side_width(600.0));
    put_away(cx, handle, &workspace);
    let away = width_of(cx, handle);
    assert!(away >= 480.0, "never under 480 points with the list away: {away}");
    assert!(away >= 720.0 - list, "nor under 720 points less the list's {list}: {away}");
    assert!(away < 600.0, "a window that had room to give gave some of it: {away}");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 600.0, "and what it gave it has again");
}

#[gpui_kit::test]
fn a_window_that_is_at_the_floor_already_gives_nothing_and_is_left_as_it_is(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 480.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 480.0, "480 points is the floor with the list away");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 480.0, "nothing was taken, so nothing is given");
}

#[gpui_kit::test]
fn with_the_switch_off_nothing_is_asked_whatever_the_list_does(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, false, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0, "the panes take the room the list left");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0);
    assert!(!read(cx, &workspace, |ws| ws.config.window_follows_list), "the switch is off until it is turned on");
}

#[gpui_kit::test]
fn a_switch_turned_off_while_the_list_is_away_gives_nothing_back_and_asks_nothing_more(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0);
    edit(cx, &workspace, |ws, cx| {
        let config = Config { window_follows_list: false, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    frames(cx, handle);
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0, "the switch is off: the window is as it is");
}

#[gpui_kit::test]
fn a_window_in_full_screen_is_never_resized_for_the_list(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    frames(cx, handle);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0, "full screen: nothing is asked when the list goes");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0, "nor when it comes back");
}

#[gpui_kit::test]
fn a_window_within_64_points_of_the_width_of_its_screen_is_never_resized_for_the_list(cx: &mut TestAppContext) {
    // The test platform's screen is 1920 points wide, and a maximised window is as wide as its screen's usable room: one that near it is left as it is.
    let (_held, handle, workspace) = scene(cx, 1900.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1900.0, "within 64 points of the screen: nothing is asked");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1900.0);
}

#[gpui_kit::test]
fn a_window_100_points_short_of_the_width_of_its_screen_is_resized_for_the_list(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1820.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1580.0, "the list's width less");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1820.0);
}

#[gpui_kit::test]
fn a_list_that_leaves_by_the_setting_takes_its_width_off_and_the_drawer_that_comes_over_the_panes_changes_no_width(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Auto);
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 760.0, "On hover takes the list out of the layout: its width goes with it");
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 760.0, "the drawer lies over the panes and moves no edge");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 1000.0, "Always puts the list back into the layout, and the window with it");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Hidden);
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 760.0, "Hidden takes the list out of the layout too");
}

#[gpui_kit::test]
fn a_list_that_goes_because_the_tabs_went_to_the_strip_or_the_window_got_too_narrow_takes_nothing(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    set_config(cx, &workspace, TabsLayout::Horizontal, TabsHide::Never);
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 1000.0, "the tabs went to the strip: the list is not put away, it is not there");
    set_config(cx, &workspace, TabsLayout::Vertical, TabsHide::Never);
    frames(cx, handle);
    assert_eq!(width_of(cx, handle), 1000.0, "and when they come back to the list nothing was taken, so nothing is given");
    make(cx, handle, 470.0);
    assert_eq!(width_of(cx, handle), 470.0, "a window under 480 points has no room for the list: the window is the hand's, not asked for more");
    make(cx, handle, 1000.0);
    assert_eq!(width_of(cx, handle), 1000.0, "and a window made wide again has its list back as it was");
}

#[gpui_kit::test]
fn a_list_brought_back_gives_what_it_took_to_the_window_as_it_is_then(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    make(cx, handle, 900.0);
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1140.0, "900 and the 240 that were taken");
}

#[gpui_kit::test]
fn a_list_brought_back_before_the_system_made_the_window_narrower_asks_for_no_more_than_it_had(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, 1000.0, true, TabsSide::Left);
    put_away(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 760.0);
    // The system has not made the window narrower yet: it is still 1000 wide when the list is brought back.
    cx.update_window(handle, |_, window, _| window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)))).expect("the window is open");
    bring_back(cx, handle, &workspace);
    assert_eq!(width_of(cx, handle), 1000.0, "the ask for the narrower window is taken back, not added to");
}
