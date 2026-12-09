//! The bar that hides, and the room it does not take (his A1151a, 2026-11-28: «он скрывает, но место оставляет»). While the tabs along the top hide (`tabs_hide`), the bar is not in the layout at
//! all: the cards begin the one gutter under the window's top edge (`cards_top`), as they do in a window with no bar over them, and the bar is not made while it is away. It comes OVER the panes with the
//! strip's own rule (`strip_hide.rs`: the pointer at the window's top edge, twelve points of margin that keep it, 120 ms of fade and eight points of slide, a key's glance, Escape, a press in a pane) on a scrim
//! of its own that is as tall as the row and `chrome_scrim::FADE` more (Rex Beta's number for the gradient under its toolbar): whole over the row, so that what lies under the bar is quiet and takes no press
//! while the bar is there, and none at its foot. Rex Beta gives the window's top room back when its toolbar is concealed, and its toolbar comes in over that room and pushes the content down; a terminal of
//! ours that was pushed down would be resized by every hover that brought the bar, so the bar is laid over the panes, which are where they are whether it is there or not.
//!
//! In full screen the row it comes in begins under the menu bar's place (what the screen says of it, `menu_bar_over`; none in a window), not at the window's top edge: the pointer that goes to the top edge to
//! bring the menu bar brings the bar too, and the menu bar is not drawn over its buttons. The system's full-screen toolbar window is a view that GPUI cannot put one into, so this is the nearest thing a window
//! can do by itself, and it asks no new key: the word that already says the tabs hide says it for every window of a Mac. A bar that does not hide, the list of the vertical tabs and a window of Windows (its
//! three buttons of the caption stand in the bar's row) are as they were.
//!
//! The bar that hides at the window's FOOT (`strip_at = "bottom"`) is the same thing turned over: the same scrim, whole from the window's foot to the top of the bar's row and fading out upward over the panes,
//! and nothing else at its edge. It had a line across the whole width, a band of another fill and a shadow of its own, as the list's drawer has at its edge, and the bar along the top never had any of them.

use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::design::{self, Tone};
use gpui_kit::{linear_color_stop, linear_gradient};

/// How tall the system's menu bar is where it comes down over the top of a full-screen window on a screen with no notch, in points. It is what a window keeps where the system cannot be asked (a
/// window of a test, a screen it has not been put on yet); `menu_bar_over` says the number for the screen the window is on.
pub(super) const MENU_BAR: f32 = 24.0;

/// How much of the window's top the menu bar covers when it comes down, from what the system says of the screen (`macos::menu_bar_facts`): the bar's height less the room the window already leaves
/// above itself. A screen with no notch gives the window its whole height, so the bar covers all of its own 24; a screen with a notch lays a full-screen window below the notch, and the menu bar comes in
/// that room first, so it covers only what is left of it.
pub(super) fn covered(bar: f32, below_top: f32) -> f32 {
    (bar - below_top).max(0.0)
}

/// How much of `window`'s top the menu bar covers, for a window in full screen: the screen's own answer where there is one (`covered`), the 24 of a screen with no notch where there is none.
pub(super) fn menu_bar_over(window: &Window) -> f32 {
    screen_facts(window).map_or(MENU_BAR, |(bar, below_top)| covered(bar, below_top))
}

/// What the Mac says of the top of the screen that `window` fills (`macos::menu_bar_facts`); another system has no menu bar to ask about.
#[cfg(target_os = "macos")]
fn screen_facts(window: &Window) -> Option<(f32, f32)> {
    crate::macos::menu_bar_facts(window)
}

#[cfg(not(target_os = "macos"))]
fn screen_facts(_window: &Window) -> Option<(f32, f32)> {
    None
}

/// Whether the bar of a window is the host of its own row now: the tabs are along the top, the strip is in the bar's row, and the tabs hide (`auto`, or `hidden` that a hand brings). A window of Windows has
/// the caption's three buttons in its bar, so its bar keeps its row and only the strip hides.
pub(super) fn is_host(windows: bool, tabs: TabsLayout, at: StripAt, hide: TabsHide) -> bool {
    !windows && tabs == TabsLayout::Horizontal && at == StripAt::Top && hide.hides()
}

/// How deep the band is that holds the bar's row: the place of the menu bar (`menu_bar` of it covers the window, none in a window) and the row of the bar under it.
pub(super) fn band(menu_bar: f32, row: f32) -> f32 {
    menu_bar + row
}

/// How far from the window's top edge the bar's row begins while `out` of it is out (0 when it is away, 1 when it is all there): under the menu bar's place (`menu_bar` tall) when it is all there, and
/// the slide of the strip (`design::STRIP_SLIDE`, toward the top edge) higher for what is missing.
pub(super) fn lowered(menu_bar: f32, out: f32) -> f32 {
    menu_bar - design::STRIP_SLIDE * (1.0 - out.clamp(0.0, 1.0))
}

/// How tall the part of the scrim is that is whole while `out` of the bar is out: from the window's top edge to the foot of the bar's row, which is `row` tall and begins at `lowered(menu_bar, out)`.
pub(super) fn veil_row(menu_bar: f32, out: f32, row: f32) -> f32 {
    lowered(menu_bar, out) + row
}

/// How tall the part of the scrim is that is whole while `out` of the bar at the foot is out: from the window's foot to the top of the bar's row, which is `row` tall and stands `foot_slide` of itself
/// below the foot while it comes (the top's `veil_row`, turned over).
pub(super) fn veil_foot(out: f32, row: f32) -> f32 {
    row - Workspace::foot_slide(out)
}

/// The scrim of a bar that hides, laid from the edge it comes from: `whole` points of the window's ground that hold what is under them, then `fade` points of the same ground that grow clear. From the
/// window's top edge, or, with `at_foot`, from its foot, where it is the same drawing turned over (a gradient's angle is the way it runs: 180 degrees runs down, 0 runs up).
pub(super) fn scrim(ground: Hsla, whole: f32, fade: f32, at_foot: bool) -> gpui_kit::Div {
    let clear = Hsla { a: 0.0, ..ground };
    let angle = if at_foot { 0.0 } else { 180.0 };
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(whole + fade))
        .when(at_foot, |this| this.bottom_0())
        .when(!at_foot, |this| this.top_0())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(whole))
                .bg(ground)
                .occlude()
                .when(at_foot, |this| this.bottom_0())
                .when(!at_foot, |this| this.top_0()),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(fade))
                .bg(linear_gradient(angle, linear_color_stop(ground, 0.0), linear_color_stop(clear, 1.0)))
                .when(at_foot, |this| this.bottom(px(whole)))
                .when(!at_foot, |this| this.top(px(whole))),
        )
}

impl Workspace {
    /// Whether this frame's bar is the host of its row (`is_host`): it is not in the layout and comes over the panes.
    pub(super) fn bar_is_a_host(&self) -> bool {
        is_host(crate::caption::windows_window(), self.config.tabs, self.config.strip_at, self.bar_hide_word()) && !self.zen_on()
    }

    /// How far below the window's top edge the bar's row begins in this frame: nothing for a bar that is not the host.
    pub(super) fn host_lowered(&self) -> f32 {
        if self.bar_is_a_host() { lowered(self.sidebar.hiding.strip.menu_bar(), self.strip_out()) } else { 0.0 }
    }

    /// The gutter above the first cards, as a place to take the window by: the top row that is not there (a bar that is not in the layout, the pill's row) leaves nothing else at the window's top edge to
    /// move it with, now that the heads under it give their room back and take no press while they are not drawn (`top_room.rs`). It is as wide as the window and as deep as the gutter, which is also the depth
    /// that brings the bar (`strip_bring_depth`). None in full screen, which has nothing to move.
    pub(super) fn host_edge_drag(&self, window: &Window) -> Option<gpui_kit::AnyElement> {
        (self.top_row_concealed() && !window.is_fullscreen()).then(|| {
            probe::named(
                crate::caption::drags_the_window(div().absolute().top_0().left_0().right_0().h(px(design::GLASS_GUTTER))),
                || "bar-edge-drag".to_string(),
            )
            .into_any_element()
        })
    }

    /// The scrim under the bar while it comes over the panes: the window's ground, whole from the window's edge to the far side of the bar's row, where it holds what is under it (`occlude`: a pane's head
    /// there does not light and takes no press while the bar is up), and fading out over the `chrome_scrim::FADE` points past it, where it holds nothing. It fades with the bar. The edge is the top, or the
    /// foot for a bar that stands there (`scrim`: the same drawing turned over). None for a bar that does not hide, and for one that is away.
    pub(super) fn host_scrim(&self) -> Option<gpui_kit::AnyElement> {
        let out = self.strip_out();
        let at_foot = self.bar_at_foot() && self.strip_hides();
        if !(at_foot || self.bar_is_a_host()) || out <= 0.0 {
            return None;
        }
        let ground = Hsla { a: 1.0, ..design::fill(&self.theme, Tone::Ground) };
        let whole = if at_foot { veil_foot(out, foot_row()) } else { veil_row(self.sidebar.hiding.strip.menu_bar(), out, strip_row()) };
        Some(probe::named(scrim(ground, whole, super::chrome_scrim::FADE, at_foot).opacity(out), || "bar-scrim".to_string()).into_any_element())
    }
}
