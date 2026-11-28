//! The room of the bar that hides (his A1151a, 2026-11-28: «он скрывает, но место оставляет», `fullscreen_host.rs`), in windows of GPUI's test platform with stand-in panes: while the bar is away the cards
//! stand at the window's top, the bar that comes is over them and moves none, a press that lands on it is its own, and the head at the top takes the window by its free part. Logic only: where a pane stands, whether
//! it moved and who takes a press, never how big the bar or a gap is.

use super::sidebar_hide_tests::{GUTTER, Scene, draw, edit, motion, pass, point_at, press_at, read, settle};
use super::strip_bottom_tests::{all_boxes, frames, panes_span, spot, strip_scene};
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::TestAppContext;

/// Across the window, clear of every button of the bar, and a place over the panes far from the top edge.
const ALONG: f32 = 500.0;
const OVER_THE_PANES: f32 = 300.0;
/// The window's top edge, where the pointer brings the bar.
const AT_THE_TOP: f32 = 2.0;

/// Three tabs in the strip along the top, hiding as `hide` says, in a window that is not in full screen.
fn window_with(cx: &mut TestAppContext, hide: TabsHide) -> Scene {
    strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, hide)
}

/// Every pane's place and size as the last frame laid them out.
fn boxes(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(PaneId, crate::layout::Rect)> {
    read(cx, workspace, |ws| ws.layout.panes.clone())
}

fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

#[gpui_kit::test]
fn a_bar_that_hides_gives_its_room_to_the_panes_while_it_is_away_and_one_that_stays_keeps_it(cx: &mut TestAppContext) {
    for hide in [TabsHide::Auto, TabsHide::Hidden] {
        let (_held, _handle, workspace) = window_with(cx, hide);
        let (top, _) = panes_span(cx, &workspace);
        assert!(top <= GUTTER + 0.6, "{hide:?}: the first card stands the gutter under the window's top edge, with nothing of the bar's row above it: {top}");
    }
    let (_held, _handle, workspace) = window_with(cx, TabsHide::Never);
    let (top, _) = panes_span(cx, &workspace);
    assert!(top >= strip_row(), "a bar that stays is the row under which the cards begin: {top}");
}

#[gpui_kit::test]
fn a_bar_that_comes_or_goes_never_moves_or_resizes_a_pane(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = window_with(cx, TabsHide::Auto);
    let away = boxes(cx, &workspace);
    assert!(!away.is_empty(), "a pane is drawn");
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(up(cx, &workspace), "the top edge brings it");
    frames(cx, handle);
    assert!(all_boxes(cx, handle).contains_key("palette"), "and it is drawn");
    assert_eq!(boxes(cx, &workspace), away, "the bar came: no pane moved or changed its size, so no terminal was resized");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    assert!(!up(cx, &workspace), "the pointer went on to the panes");
    frames(cx, handle);
    assert!(!all_boxes(cx, handle).contains_key("palette"), "and the bar is gone");
    assert_eq!(boxes(cx, &workspace), away, "the bar went: nor did it move one now");
    // A hand brings it as well, and takes it away.
    edit(cx, &workspace, |ws, cx| ws.toggle_the_strip(cx));
    frames(cx, handle);
    assert!(up(cx, &workspace) && all_boxes(cx, handle).contains_key("palette"), "the key of the list's button brings it");
    assert_eq!(boxes(cx, &workspace), away, "a hand brought it: the same");
    edit(cx, &workspace, |ws, cx| ws.toggle_the_strip(cx));
    frames(cx, handle);
    assert!(!up(cx, &workspace));
    assert_eq!(boxes(cx, &workspace), away, "and put it away: the same");
}

#[gpui_kit::test]
fn the_panes_stand_still_while_the_bar_fades_in_and_out(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = window_with(cx, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let away = boxes(cx, &workspace);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    for ms in [20, 40, 80] {
        pass(cx, handle, ms);
        assert_eq!(boxes(cx, &workspace), away, "{ms} ms into its coming");
    }
    let half = read(cx, &workspace, |ws| ws.strip_out());
    assert!(half > 0.0, "the bar is on its way or there: {half}");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    for ms in [20, 40, 80, 200] {
        pass(cx, handle, ms);
        assert_eq!(boxes(cx, &workspace), away, "{ms} ms into its going");
    }
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn the_bar_that_comes_is_over_the_head_of_the_first_card_and_a_press_on_its_tab_is_the_tabs(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = window_with(cx, TabsHide::Auto);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    frames(cx, handle);
    let tab = spot(cx, handle, "tab-2");
    let (card_top, scrim) = (read(cx, &workspace, |ws| ws.layout.panes[0].1.y), spot(cx, handle, "bar-scrim"));
    assert!(tab[1] + tab[3] > card_top + 1.0, "the chip stands over the first card, whose head is where the bar's row is: chip {tab:?}, card begins at {card_top}");
    assert!(scrim[2] >= 1000.0 - 0.6 && scrim[1] <= 0.6, "the scrim lies over the whole width from the window's top edge: {scrim:?}");
    assert!(scrim[1] + scrim[3] > tab[1] + tab[3], "and reaches below the buttons: {scrim:?}, chip {tab:?}");
    assert_eq!(read(cx, &workspace, |ws| ws.active), 0, "the first tab is in front");
    press_at(cx, handle, tab[0] + tab[2] / 2.0, tab[1] + tab[3] / 2.0, 1);
    settle(cx);
    frames(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.active), 2, "the press that landed on the chip over the head was the chip's, not the head's");
}

#[gpui_kit::test]
fn the_pointer_that_reaches_a_head_from_below_does_not_bring_the_bar_over_it(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = window_with(cx, TabsHide::Auto);
    let card_top = read(cx, &workspace, |ws| ws.layout.panes[0].1.y);
    // The heads of the first cards stand where the bar's row would, so the band that brings the bar is the gutter above them: a pointer on a head, or a few points above its buttons, is the head's.
    for y in [card_top + 4.0, card_top + 18.0, card_top + 30.0, strip_row() - 1.0] {
        point_at(cx, handle, ALONG, OVER_THE_PANES);
        point_at(cx, handle, ALONG, y);
        assert!(!up(cx, &workspace), "the pointer at {y}, on the head of the first card, brings nothing");
    }
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    point_at(cx, handle, ALONG, AT_THE_TOP);
    assert!(up(cx, &workspace), "the gutter above the cards brings it");
    // Once it is up its row and the margin past it keep it, wherever the pointer went to reach a button.
    point_at(cx, handle, ALONG, strip_row() - 1.0);
    assert!(up(cx, &workspace), "the row keeps it");
    point_at(cx, handle, ALONG, strip_row() + crate::design::STRIP_MARGIN + 1.0);
    assert!(!up(cx, &workspace), "past the margin it goes with the move");
}

#[gpui_kit::test]
fn the_head_at_the_top_takes_the_window_while_the_bar_is_away_and_not_when_the_bar_stays(cx: &mut TestAppContext) {
    // One window at a time: the first lets go of the window lock before the second takes it.
    {
        let (_held, _handle, workspace) = window_with(cx, TabsHide::Auto);
        let first = read(cx, &workspace, |ws| ws.layout.panes[0].0);
        assert!(read(cx, &workspace, |ws| ws.heads_the_window(first)), "with the bar away the head at the window's top is where the window is taken by");
    }
    let (_held, _handle, workspace) = window_with(cx, TabsHide::Never);
    let first = read(cx, &workspace, |ws| ws.layout.panes[0].0);
    assert!(!read(cx, &workspace, |ws| ws.heads_the_window(first)), "under a bar that stays the bar is where the window is taken by");
}
