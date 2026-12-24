//! A layout is put back after a screen went, in windows of GPUI's test platform with stand-in panes: nothing is started, no agent is run and no file is written. What is looked at is that the window
//! is whole on the screen it is on once the layout is picked (a window that is made bigger grows right and down from where it stands, and GPUI moves none that is open), that each pane is the pane it was
//! (the same terminal, the same words in its field), where the floats and the keyboard are, and that nothing was closed or made for the change. How a place is worked out against the screens there are
//! is `named_layouts/tests.rs`, and where a window is opened again is `app/place_restart_tests.rs`. No test here pins a word, a size or a colour of the window.

use super::*;
use crate::workspace::layouts::size_in_room;

/// How far the window reaches past the right edge and the foot of the screen it is on, in points: nothing, or less than that, where it is whole. A window that names a screen that is gone is counted on the
/// main one, as the window is fitted. The window and the screen are counted from the same corner.
pub(super) fn reach_past(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    cx.update_window(handle, |_, window, cx| {
        let here = window.bounds();
        let room = window.display(cx).or_else(|| cx.primary_display()).expect("a screen is left").visible_bounds();
        (f32::from(here.right() - room.right()), f32::from(here.bottom() - room.bottom()))
    })
    .expect("the window is open")
}

pub(super) fn window_size(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    cx.update_window(handle, |_, window, _| (f32::from(window.bounds().size.width), f32::from(window.bounds().size.height))).expect("the window is open")
}

// The numbers are a laptop's: the menu bar over its screen and the Dock under it.
#[test]
fn a_window_is_made_no_bigger_than_what_is_left_of_its_screen_from_its_corner_and_not_below_the_least() {
    let room = (0.0, 38.0, 1512.0, 944.0);
    let least = (560.0, 360.0);
    let fit = |wanted, (x, y)| size_in_room(wanted, (x, y, 900.0, 600.0), room, least);
    assert_eq!(fit((1200.0, 800.0), (150.0, 60.0)), (1200.0, 800.0), "what fits is as it was asked");
    assert_eq!(fit((1512.0, 944.0), (150.0, 60.0)), (1362.0, 922.0), "the size of the whole screen, from a corner that is not the screen's, is cut at its right edge and its foot");
    assert_eq!(fit((1200.0, 800.0), (1400.0, 900.0)), least, "near the edge there is less than the window works at: it is never made smaller than that");
    assert_eq!(fit((1512.0, 944.0), (-40.0, 0.0)), (1512.0, 944.0), "a corner above or to the left of the screen leaves the whole of it");
    // The saved layout may fit another, larger screen while this window still reports the lost display's corner.
    let wanted = (1200.0, 800.0);
    for corner in [(room.0 + room.2, 720.0), (1300.0, room.1 + room.3)] {
        assert_eq!(fit(wanted, corner), wanted, "a window entirely beyond the remaining screen has no usable anchor");
    }
    let lost = fit((2600.0, 1700.0), (-1920.0, -1080.0));
    assert_eq!(lost, (room.2, room.3), "the missing display cannot contribute room to the current screen");
    assert_eq!(fit((900.0, 600.0), (f32::NAN, 60.0)), (900.0, 600.0), "a corner that is not a number sets no limit");
}

#[test]
fn a_window_wholly_left_or_above_the_remaining_display_keeps_both_dimensions() {
    let room = (-200.0, 38.0, 1512.0, 944.0);
    let least = (560.0, 360.0);
    let wanted = (1200.0, 800.0);
    // The smaller window touches the edge of the remaining screen. Growing it first would suggest an overlap.
    for current in [(-1100.0, 720.0, 900.0, 600.0), (1100.0, -562.0, 900.0, 600.0)] {
        assert_eq!(size_in_room(wanted, current, room, least), wanted);
    }
    // A window straddling the edge still has an anchor. Its lower edge must fit on this display.
    let across = size_in_room(wanted, (-1000.0, 520.0, 900.0, 600.0), room, least);
    assert_eq!(across, (wanted.0, room.1 + room.3 - 520.0));
}

#[gpui_kit::test]
fn removing_the_windows_display_fits_it_without_picking_a_layout_or_changing_focus(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("one", &[1, 2], None), ("two", &[3], None)], 0, false);
    make_thread(cx, handle, &view, 1, 1);
    type_in(cx, handle, &view, 1, "words in progress");
    act(cx, handle, &view, |ws, window, cx| ws.focus_current(window, cx));
    settle(cx, handle);
    let panes = identity(cx, &view);
    let keyboard = front(cx, &view);
    let own = handle.update(cx, |_, window, cx| window.display(cx).unwrap().id()).unwrap();
    let other = gpui_kit::DisplayId::new(7);
    cx.simulate_display_added(other, None);
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(2600.0), gpui_kit::px(1500.0)));
    settle(cx, handle);
    let large = window_size(cx, handle);
    cx.simulate_display_removed(other);
    settle(cx, handle);
    assert_eq!(window_size(cx, handle), large, "the monitor that went away did not hold this window");
    cx.simulate_display_added(other, None);
    cx.simulate_display_removed(own);
    settle(cx, handle);
    let (right, bottom) = reach_past(cx, handle);
    assert!(right <= 0.5 && bottom <= 0.5, "the remaining screen was exceeded by {right}, {bottom}");
    assert_eq!(front(cx, &view), keyboard);
    assert!(act(cx, handle, &view, |ws, window, cx| ws.panes[&1].holds_keyboard(window, cx)));
    assert_eq!(identity(cx, &view), panes);
    assert_eq!(draft_of(cx, &view, 1), "words in progress");
}

#[gpui_kit::test]
fn a_window_that_lost_its_last_display_is_fitted_once_when_a_screen_returns(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("one", &[1, 2], None)], 0, false);
    make_thread(cx, handle, &view, 1, 1);
    type_in(cx, handle, &view, 1, "unfinished");
    act(cx, handle, &view, |ws, window, cx| ws.focus_current(window, cx));
    settle(cx, handle);
    let panes = identity(cx, &view);
    let own = handle.update(cx, |_, window, cx| window.display(cx).unwrap().id()).unwrap();
    let large = gpui_kit::size(gpui_kit::px(2600.0), gpui_kit::px(1500.0));
    cx.simulate_window_resize(handle, large);
    settle(cx, handle);
    // The replacement screen need not be available in the same notification as the disconnection.
    cx.simulate_display_removed(own);
    settle(cx, handle);
    cx.simulate_display_added(gpui_kit::DisplayId::new(8), None);
    settle(cx, handle);
    let (right, bottom) = reach_past(cx, handle);
    assert!(right <= 0.5 && bottom <= 0.5, "the returning screen was exceeded by {right}, {bottom}");
    assert_eq!(identity(cx, &view), panes);
    assert_eq!(draft_of(cx, &view, 1), "unfinished");
    assert!(act(cx, handle, &view, |ws, window, cx| ws.panes[&1].holds_keyboard(window, cx)));
    // A later monitor does not take away the size the person gave the window.
    cx.simulate_window_resize(handle, large);
    settle(cx, handle);
    let chosen = window_size(cx, handle);
    cx.simulate_display_added(gpui_kit::DisplayId::new(9), None);
    settle(cx, handle);
    assert_eq!(window_size(cx, handle), chosen);
}

#[gpui_kit::test]
fn a_layout_kept_on_a_bigger_screen_is_put_back_whole_on_the_screen_that_is_left_with_every_thread_as_it_was(cx: &mut TestAppContext) {
    let ((_guard, handle, view), first) = two_floats(cx);
    // A Thread in a tile, one in the float that has the keyboard, and one in the other tab, each with words in its field that were not sent.
    for pane in [1, 2, 5] {
        make_thread(cx, handle, &view, pane, pane);
        type_in(cx, handle, &view, pane, &format!("words {pane}"));
    }
    act(cx, handle, &view, |ws, window, cx| {
        ws.active = 0;
        ws.tabs[0].focused = 2;
        ws.focus_current(window, cx);
    });
    let (panes, stood, keyboard) = (identity(cx, &view), floats_of(cx, &view, first), front(cx, &view));
    assert_eq!(keyboard, (0, 2), "the keyboard is in the float");

    // A second monitor is there, and the layout is kept on a window as big as that screen.
    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    act(cx, handle, &view, |ws, _, _| ws.window_state = Some(WindowState { x: 0.0, y: 0.0, width: 1900.0, height: 1060.0, maximized: false }));
    pick(cx, handle, &view, "wide");
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (2, 5), "two tabs and five panes, the floating ones among them");

    // The floats are put back in the split by hand, the monitor is unplugged and the screen that is left is of another scale.
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.return_to_split(2, window, cx) && ws.return_to_split(3, window, cx), "both panes are docked");
    });
    cx.simulate_display_removed(gpui_kit::DisplayId::new(2));
    cx.simulate_window_scale_factor_change(handle, 1.0);
    settle(cx, handle);

    // The layout is picked: the panes are as it says, and the window is the size it was kept at as far as the screen that is left allows from where the window stands, so that it is whole on it.
    pick(cx, handle, &view, "wide");
    let (right, foot) = reach_past(cx, handle);
    assert!(right <= 0.5 && foot <= 0.5, "the window is whole on its screen: it reaches {right} points past the right edge and {foot} past the foot");
    let (width, height) = window_size(cx, handle);
    assert!(width >= 560.0 && height >= 360.0, "and it is not below the least it works at: {width} x {height}");
    assert_eq!(floats_of(cx, &view, first), stood, "each float is in its corner at its size again");
    assert_eq!(front(cx, &view), keyboard, "the keyboard is in the pane that had it");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again");
    for pane in [1, 2, 5] {
        assert_eq!(draft_of(cx, &view, pane), format!("words {pane}"), "the words in the field of the Thread in pane {pane} are where they were");
    }

    // The window was made smaller by the system, and the screen of it went before the system said where the window is: the layout, in place already, is picked from the main screen that is there.
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
    cx.simulate_display_added(gpui_kit::DisplayId::new(3), None);
    let own = cx.update_window(handle, |_, window, cx| window.display(cx).map(|display| display.id())).expect("the window is open").expect("the window is on a screen");
    cx.simulate_display_removed(own);
    settle(cx, handle);
    pick(cx, handle, &view, "wide");
    let (right, foot) = reach_past(cx, handle);
    assert!(right <= 0.5 && foot <= 0.5, "from a screen that is gone too, the window is whole on the main one: {right} points past the right edge and {foot} past the foot");
    assert_eq!(floats_of(cx, &view, first), stood, "the floats stayed");
    assert_eq!(front(cx, &view), keyboard);
    assert_eq!(identity(cx, &view), panes);
    for pane in [1, 2, 5] {
        assert_eq!(draft_of(cx, &view, pane), format!("words {pane}"), "the words in pane {pane} are where they were");
    }
}
