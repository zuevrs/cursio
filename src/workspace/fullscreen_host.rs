//! The bar of a window in full screen (b3304). Rex Beta's code names a `FullScreenToolbarHost` for it (`showsTabBar`, `lightsCapsule`, `menuBarOverlap`, `autoHides`, a backdrop layer and an opaque
//! backstop) and says the window's own top room is none in full screen, because the system's bar is there; how the host follows the menu bar's slide was read from the names only. GPUI
//! cannot put a view into the system's full-screen toolbar window, so this is the nearest thing that a window can do by itself, and it asks no new key: the word that already says the tabs hide
//! (`tabs_hide = "auto"`, with the tabs along the top) says it for full screen too.
//!
//! In full screen such a bar is not in the layout: the cards begin the one gutter under the window's top edge (`cards_top`), as they do in a window with no bar over them, and the bar is not made while it
//! is away. It comes over the panes with the strip's own rule (`strip_hide.rs`: the pointer in its row, twelve points of margin that keep it, 120 ms of fade and eight points of slide, a key's glance,
//! Escape, a press in a pane) and the row it comes in begins under the menu bar's place (what the screen says of it, `menu_bar_over`; `MENU_BAR` where it cannot say), not at the window's top edge: the pointer that goes to the top edge to bring the menu bar
//! brings the bar too, and the menu bar is not drawn over its buttons. What lies behind it is an opaque backstop of the window's ground, as tall as the row and the menu bar's place, so that the panes under
//! it do not show through. A window that is not in full screen, a bar that does not hide, `hidden` (which a hand brings and nothing else) and a Windows window are as they were.

use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::design::{self, Tone};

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

/// Whether the bar of a window is the full-screen host now: the window fills the screen (a Mac's: a Windows window has the caption's three buttons in its bar), the tabs are along the top, the strip is in
/// the bar's row, and the tabs hide until the pointer comes (`auto`).
pub(super) fn is_host(fullscreen: bool, windows: bool, tabs: TabsLayout, at: StripAt, hide: TabsHide) -> bool {
    fullscreen && !windows && tabs == TabsLayout::Horizontal && at == StripAt::Top && hide == TabsHide::Auto
}

/// How deep the band is that brings the bar: the place of the menu bar (`menu_bar` of it covers the window) and the row of the bar under it, so that the pointer that goes to the top edge and the
/// pointer that goes to the row both bring it.
pub(super) fn band(menu_bar: f32, row: f32) -> f32 {
    menu_bar + row
}

/// How far from the window's top edge the bar's row begins while `out` of it is out (0 when it is away, 1 when it is all there): under the menu bar's place (`menu_bar` tall) when it is all there, and
/// the slide of the strip (`design::STRIP_SLIDE`, toward the top edge) higher for what is missing.
pub(super) fn lowered(menu_bar: f32, out: f32) -> f32 {
    menu_bar - design::STRIP_SLIDE * (1.0 - out.clamp(0.0, 1.0))
}

/// How tall the opaque backstop is while `out` of the bar is out: from the window's top edge to the foot of the bar's row, which is `row` tall and begins at `lowered(menu_bar, out)`.
pub(super) fn backstop_height(menu_bar: f32, out: f32, row: f32) -> f32 {
    lowered(menu_bar, out) + row
}

impl Workspace {
    /// Whether this frame's bar is the full-screen host (`is_host`): the window's full-screen state is the one the frame's own `strip_frame` read.
    pub(super) fn bar_is_a_host(&self) -> bool {
        is_host(self.sidebar.hiding.strip.fullscreen(), crate::caption::windows_window(), self.config.tabs, self.config.strip_at, self.config.tabs_hide)
    }

    /// How far below the window's top edge the bar's row begins in this frame: nothing for a bar that is not the host.
    pub(super) fn host_lowered(&self) -> f32 {
        if self.bar_is_a_host() { lowered(self.sidebar.hiding.strip.menu_bar(), self.strip_out()) } else { 0.0 }
    }

    /// The opaque ground behind the bar while it comes over the panes, as tall as the window's top edge to the foot of the row, fading with the bar. It holds what is under it (`occlude`). None for a bar that
    /// is not the host, and for one that is away.
    pub(super) fn host_backstop(&self) -> Option<gpui_kit::AnyElement> {
        let out = self.strip_out();
        if !self.bar_is_a_host() || out <= 0.0 {
            return None;
        }
        let ground = Hsla { a: 1.0, ..design::fill(&self.theme, Tone::Ground) };
        Some(
            probe::named(
                div().absolute().top_0().left_0().right_0().h(px(backstop_height(self.sidebar.hiding.strip.menu_bar(), out, strip_row()))).bg(ground).opacity(out).occlude(),
                || "bar-host-backstop".to_string(),
            )
            .into_any_element(),
        )
    }
}
