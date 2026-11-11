//! The Glass in the window (`build119`, t2): a window in Glass wears the fills of `glass_style.rs` (the sidebar, the panels and the wells are
//! see-through, with the alpha each is given) and one in Classic wears none of them; and a window in Glass draws, with the tabs down the side, at the
//! widths that a person has (1,440, 860, 560, 480, 410, 300 and 200 points; the column of tabs is drawn from 480, the width under which the tabs go along the top in either style) without a fault. A window of GPUI's test platform; what is read is the theme the window
//! wears and the names of what a frame draws.

use super::*;
use crate::config::InterfaceStyle;
#[cfg(unix)]
use crate::glass_style::{GLASS_DARK, GLASS_LIGHT, PANEL_DARK, PANEL_LIGHT, SIDE_DARK, SIDE_LIGHT, WELL_DARK, WELL_LIGHT};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// The named boxes of one frame, each as its left and top edge, its width and its height, in the order of their names.
type Boxes = Vec<(String, [f32; 4])>;

fn wear(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, style: InterfaceStyle) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(style, window, cx))).unwrap();
    cx.run_until_parked();
}

/// Put the window at a width and let everything that eases with the width (the docks, the sidebar's own width) settle before a box is read.
fn size_to(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, width: f32) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.executor().advance_clock(std::time::Duration::from_millis(600));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_in_glass_wears_the_fills_of_the_table_and_one_in_classic_wears_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let theme = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).theme);
    let classic = theme(cx);
    assert!(!classic.glass, "a window starts in Classic");
    assert_eq!(classic.glass_fills, crate::theme::GlassFills::none(), "Classic has no glass fill");
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    let glass = theme(cx);
    assert!(glass.glass);
    let dark = glass.appearance == Appearance::Dark;
    let (pane, side, panel, well) = if dark { (GLASS_DARK, SIDE_DARK, PANEL_DARK, WELL_DARK) } else { (GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT, WELL_LIGHT) };
    assert!((glass.card.a - pane).abs() < 1e-6 && glass.bar == glass.card, "the pane and the strip keep the alpha the glass always had");
    assert!((glass.glass_fills.side.a - side).abs() < 1e-6, "the sidebar: {:?}", glass.glass_fills.side);
    assert!((glass.glass_fills.panel.a - panel).abs() < 1e-6, "the panels: {:?}", glass.glass_fills.panel);
    assert!((glass.glass_fills.well.a - well).abs() < 1e-6, "the wells: {:?}", glass.glass_fills.well);
    assert!(glass.glass_fills.rim.a > 0.0 && glass.glass_fills.top.a > 0.0, "the line of a well and the lighter top edge are there");
    // Back to Classic: the fills are gone and the theme is the one the window began in.
    wear(cx, handle, &workspace, InterfaceStyle::Classic);
    assert_eq!(theme(cx), classic, "Classic is what it was");
}

#[gpui_kit::test]
fn a_window_in_glass_with_the_tabs_down_the_side_draws_at_every_width_and_the_style_moves_nothing_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        tab_of(&mut ws, &[1], "shell", window, cx);
        ws.active = 0;
        ws
    });
    // The boxes of the sidebar at each width, in each style, and the first card's: the Glass is a fill and a line and takes no room from the list. Mended to the new fact of
    // `one_surface.rs` (`design33_glass_like_rex`: his word «посмотри как у рекса сделано»): the Glass card keeps the gutter of 8 at the window's right edge and foot, touches the list's
    // edge at the left and keeps the gutter there where no list stands, where Classic's keeps the ground of `INSET` round it. And the Glass lowers the list's top row, the two buttons
    // `side-hide` and `side-eye`, by what puts their middle on the middle of the head of the card (the bar's buttons are over that head, there is no row of the bar): nothing else of
    // the list moves. The pane's own boxes were compared whole before. The last two of a row are whether the bar stands over the heads and how wide the list is at the left.
    let mut seen: Vec<(f32, InterfaceStyle, Boxes, Rect, bool, f32)> = Vec::new();
    for width in [1440.0, 860.0, 560.0, 480.0, 410.0, 300.0, 200.0] {
        for style in [InterfaceStyle::Classic, InterfaceStyle::Glass, InterfaceStyle::Classic, InterfaceStyle::Glass] {
            wear(cx, handle, &workspace, style);
            size_to(cx, handle, width);
            let mut boxes: Vec<_> = spots(cx, handle, "side").into_iter().collect();
            boxes.sort_by(|a, b| a.0.cmp(&b.0));
            // The column is there from `sidebar::WINDOW_LEAST` (480) and the tabs go along the top under it, in either style.
            let drawn = boxes.iter().any(|(name, _)| name == "sidebar");
            assert_eq!(drawn, width >= crate::sidebar::WINDOW_LEAST, "{style:?} at {width}: the sidebar is drawn where the window has room for it: {boxes:?}");
            let (card, over, list_left) = cx.update(|cx| {
                let ws = workspace.read(cx);
                (ws.layout.panes[0].1, ws.bar_over_the_heads(), ws.list_edges(width).left)
            });
            seen.push((width, style, boxes, card, over, list_left));
        }
    }
    // What the Glass does to the list: its top row stands on the middle of the head of the card (the gutter under the top of the window, the card's line and half the head), where
    // the bar's row had its own middle.
    let lowered = crate::design::GLASS_GUTTER + crate::workspace::one_row::PANE_EDGE + crate::design::pane_head().height / 2.0 - bar_row() / 2.0;
    for pair in seen.windows(2) {
        let (before, after) = (&pair[0], &pair[1]);
        if before.0 == after.0 && before.1 != after.1 {
            let (classic, glass) = if before.1 == InterfaceStyle::Classic { (before, after) } else { (after, before) };
            let in_classic_words: Boxes = glass
                .2
                .iter()
                .map(|(name, at)| {
                    let mut at = *at;
                    if glass.4 && (name == "side-hide" || name == "side-eye") {
                        at[1] -= lowered;
                    }
                    (name.clone(), at)
                })
                .collect();
            assert_eq!(classic.2, in_classic_words, "at {}: the list is laid out the same in Classic and in Glass, but for its top row, which the Glass lowers by {lowered} where the bar is over the heads", before.0);
        }
    }
    for (width, style, boxes, card, _, list_left) in &seen {
        let list = boxes.iter().any(|(name, _)| name == "sidebar");
        let (right, foot) = (width - (card.x + card.w), 700.0 - (card.y + card.h));
        match style {
            InterfaceStyle::Glass => {
                let gutter = crate::design::GLASS_GUTTER;
                assert!((right - gutter).abs() <= 0.5 && (foot - gutter).abs() <= 0.5, "Glass at {width}: the card keeps the gutter of {gutter} at the right edge and the foot, and it is {right} and {foot} short of them");
                let at_left = if *list_left > 0.0 { *list_left } else { gutter };
                assert!((card.x - at_left).abs() <= 0.5, "Glass at {width}: the card begins at x={}, which is {at_left} (the edge of the list where one stands, else the gutter)", card.x);
            }
            _ => {
                assert!((right - INSET).abs() <= 0.5 && (foot - INSET).abs() <= 0.5, "Classic at {width}: the card keeps its ground of {INSET} at the right and the foot: {right} and {foot}");
                if !list {
                    assert!((card.x - INSET).abs() <= 0.5, "Classic at {width}: the card keeps its ground at the left too: {}", card.x);
                }
            }
        }
    }
}
