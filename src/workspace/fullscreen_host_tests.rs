//! The bar that hides (`fullscreen_host.rs`), in windows of GPUI's test platform with stand-in panes: with the tabs along the top that hide (`tabs_hide`), the bar is not in the layout, in a window as in full
//! screen: the cards stand at the window's top, the bar comes over them with the pointer at the top edge (under the menu bar's place in full screen) on a scrim of its own, and goes; every other window is as it
//! was. What the room does to the panes is `bar_room_tests.rs`.

use super::fullscreen_host::{MENU_BAR, band, covered, is_host, lowered, veil_row};
use super::sidebar_hide_tests::{GUTTER, Scene, draw, leave, motion, pass, point_at, read, settle};
use super::strip_bottom_tests::{all_boxes, frames, panes_span, strip_scene};
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A place along the window that is over no button of the bar.
const ALONG: f32 = 500.0;
/// A place over the panes, far from the top edge.
const OVER_THE_PANES: f32 = 300.0;

#[test]
fn only_a_macs_window_with_the_tabs_along_the_top_that_hide_is_the_host() {
    assert!(is_host(false, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto));
    assert!(is_host(false, TabsLayout::Horizontal, StripAt::Top, TabsHide::Hidden), "`hidden` is a bar that is away until a hand brings it: it gives its room too");
    assert!(!is_host(true, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto), "a Windows window has the caption's buttons in its bar");
    assert!(!is_host(false, TabsLayout::Vertical, StripAt::Top, TabsHide::Auto), "the list of the tabs is not the strip");
    assert!(!is_host(false, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto), "a bar at the foot has no row at the top to host");
    assert!(!is_host(false, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never), "tabs that do not hide leave the bar where it is");
}

#[test]
fn the_row_slides_down_to_a_place_under_the_menu_bar_as_the_bar_comes_and_the_scrim_and_the_band_follow_it() {
    assert!(lowered(MENU_BAR, 0.5) > lowered(MENU_BAR, 0.0) && lowered(MENU_BAR, 0.5) < lowered(MENU_BAR, 1.0), "the row slides down as it comes");
    assert_eq!(lowered(MENU_BAR, 7.0), lowered(MENU_BAR, 1.0), "more than all there is all there");
    assert_eq!(lowered(MENU_BAR, -1.0), lowered(MENU_BAR, 0.0), "less than none is none");
    assert!(lowered(MENU_BAR, 1.0) >= MENU_BAR, "all there, the row is under the menu bar's place");
    assert_eq!(lowered(0.0, 1.0), 0.0, "in a window there is no menu bar over the window: the row comes in at its top edge");
    let row = strip_row();
    assert!(veil_row(MENU_BAR, 0.4, row) < veil_row(MENU_BAR, 1.0, row), "the scrim follows the row up while it goes");
    assert_eq!(band(MENU_BAR, row), veil_row(MENU_BAR, 1.0, row), "the band that holds the row is as deep as the scrim's whole part at rest: the menu bar's place and the row under it");
    assert_eq!(band(0.0, row), row, "in a window it is the row alone");
}

#[test]
fn the_menu_bar_covers_of_the_window_what_the_screen_says_and_the_row_the_band_and_the_scrim_follow_it() {
    // A screen with no notch: the window begins at the screen's top edge and the bar covers all its own 24.
    assert_eq!(covered(24.0, 0.0), MENU_BAR);
    // A screen with a notch lays the window below it, and the menu bar comes in that room first: only what is left of the bar covers the window, and never less than nothing.
    assert_eq!(covered(37.0, 32.0), 5.0);
    assert_eq!(covered(32.0, 32.0), 0.0);
    assert_eq!(covered(24.0, 32.0), 0.0, "a room taller than the bar leaves nothing to cover");
    let (row, notch) = (strip_row(), covered(32.0, 32.0));
    assert_eq!(lowered(notch, 1.0), 0.0, "with nothing covered the row comes in at the window's top edge");
    assert_eq!(band(notch, row), row, "and the band is the row alone");
    assert_eq!(veil_row(notch, 1.0, row), row, "the scrim's whole part reaches to the foot of the row and no further");
    assert_eq!(lowered(5.0, 1.0), 5.0);
    assert_eq!(band(5.0, row), 5.0 + row);
    assert!(lowered(notch, 0.0) < lowered(notch, 1.0), "the slide is the strip's own wherever the bar's place is");
}

/// A window of three tabs in the strip along the top, hiding or not, at rest in its own size, in full screen or not, and drawn.
fn scene(cx: &mut TestAppContext, hide: TabsHide, fullscreen: bool) -> Scene {
    let (held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, hide);
    if fullscreen {
        cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
        settle(cx);
        frames(cx, handle);
    }
    (held, handle, workspace)
}

/// Whether the bar's search button is drawn: it stands in the bar whenever the bar is made.
fn bar_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    all_boxes(cx, handle).contains_key("palette")
}

#[gpui_kit::test]
fn a_bar_whose_tabs_hide_gives_its_room_in_a_window_and_in_full_screen_alike_and_is_not_made_while_it_is_away(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, TabsHide::Auto, false);
    let (top_in_a_window, _) = panes_span(cx, &workspace);
    assert!(top_in_a_window <= GUTTER + 0.6, "in a window the cards stand the gutter under its top edge, with no row of the bar above them: {top_in_a_window}");
    assert!(!bar_is_drawn(cx, handle), "nothing of the bar is made while it is away: {:?}", all_boxes(cx, handle).keys().collect::<Vec<_>>());
    assert!(!all_boxes(cx, handle).contains_key("bar-scrim"), "and no scrim");
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
    frames(cx, handle);
    assert_eq!(panes_span(cx, &workspace).0, top_in_a_window, "in full screen the cards are where they were: the window gave its room already");
    assert!(!bar_is_drawn(cx, handle), "and nothing of the bar is made there either");
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
    frames(cx, handle);
    assert_eq!(panes_span(cx, &workspace).0, top_in_a_window, "out of full screen they are where they were");
}

#[gpui_kit::test]
fn the_pointer_at_the_top_edge_brings_the_bar_under_the_menu_bars_place_on_a_scrim_over_panes_that_do_not_move(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, TabsHide::Auto, true);
    assert!(motion(cx, false), "motion is off: it is there in the frame of the pointer");
    draw(cx, handle);
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, 2.0);
    assert!(read(cx, &workspace, |ws| ws.strip_is_up()), "the top edge brings it");
    let seen = all_boxes(cx, handle);
    let scrim = seen["bar-scrim"];
    let search = seen["palette"];
    assert!(search[1] >= MENU_BAR, "the buttons stand under the menu bar's place, not under the menu bar: {search:?}");
    assert!(search[1] + search[3] <= scrim[1] + scrim[3], "and on the scrim: {search:?} {scrim:?}");
    assert_eq!(panes_span(cx, &workspace), before, "the panes did not move for it");
    // The row under the menu bar's place is the bar's own: a pointer in it keeps the bar, though it brings nothing there.
    point_at(cx, handle, ALONG, MENU_BAR + strip_row() - 1.0);
    assert!(read(cx, &workspace, |ws| ws.strip_is_up()), "the row under the menu bar's place is the bar's own");
    // Over the panes it goes at once, with the pointer that is past the margin, and the room it came over is the panes' again.
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!read(cx, &workspace, |ws| ws.strip_is_up()));
    pass(cx, handle, 400);
    assert!(!bar_is_drawn(cx, handle), "it is not made once it has gone");
    assert_eq!(panes_span(cx, &workspace), before, "nor did the panes move when it went");
    leave(cx, handle, ALONG, 1.0);
    assert!(!read(cx, &workspace, |ws| ws.strip_is_up()));
}

#[gpui_kit::test]
fn with_motion_it_comes_in_a_fade_and_the_row_slides_down_to_the_menu_bars_place(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, TabsHide::Auto, true);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    point_at(cx, handle, ALONG, 2.0);
    pass(cx, handle, 30);
    let early = read(cx, &workspace, |ws| ws.strip_out());
    assert!(early > 0.0 && early < 1.0, "on its way in: {early}");
    let seen = all_boxes(cx, handle);
    assert!(seen.contains_key("bar-scrim") && seen.contains_key("palette"), "it is made while it comes: {:?}", seen.keys().collect::<Vec<_>>());
    pass(cx, handle, 300);
    assert_eq!(read(cx, &workspace, |ws| ws.strip_out()), 1.0);
    let at_rest = all_boxes(cx, handle)["palette"][1];
    assert!(at_rest >= MENU_BAR, "all in: under the menu bar's place: {at_rest}");
    assert!(at_rest >= seen["palette"][1], "it slid down to its place and not up");
}

// MENDED to the new fact (his A1151a, rule 8): `Hidden` was in this loop as a bar that is no host, and the cards stood where they stood for it. It is the host now, as `auto` is: what a hand brings and nothing else
// is a bar that is away, and an away bar gives its room (`bar_room_tests.rs`). The bar that never hides keeps its row.
#[gpui_kit::test]
fn a_bar_that_does_not_hide_keeps_its_row_in_full_screen_as_it_has_always_done(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = scene(cx, TabsHide::Never, false);
    let in_a_window = panes_span(cx, &workspace).0;
    assert!(in_a_window >= strip_row(), "the cards begin under the bar's row: {in_a_window}");
    cx.update_window(handle, |_, window, _| window.toggle_fullscreen()).expect("the window is open");
    settle(cx);
    frames(cx, handle);
    assert_eq!(panes_span(cx, &workspace).0, in_a_window, "the cards stand where they stood");
    assert!(bar_is_drawn(cx, handle), "the bar is drawn in full screen where it does not hide");
    assert!(!all_boxes(cx, handle).contains_key("bar-scrim"), "with no scrim");
}
