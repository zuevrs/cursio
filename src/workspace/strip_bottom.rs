//! The strip of the horizontal tabs at the window's foot (`strip_at = "bottom"`, the owner's A1039f: «у них можно даже снизу табы показывать»). With `tabs = "horizontal"` the strip
//! stands in the bar's row, beside the traffic lights, until the file says `bottom`: then it is the LAST row of the window, under the panes, and the bar at the top keeps what is
//! the window's own (the traffic lights, the clock of the Sessions, the chip of the project, the search and the menu). The strip's pieces (the machines, the pinned tabs, the
//! tabs, the list of all tabs that stands for the folded ones, the plus and the free end) are the SAME pieces that `render_bar` makes for the row at the top: it builds them once and says
//! which row they stand in, so the new tab, the fold of many tabs and the drag of a tab work at the foot as they do at the top (`strip_parts` there).
//!
//! The row is `foot_row()` tall (its own place in `design::top_row`, with its own chips and its own room before the first piece) and takes that much of the cards' height (`strip_foot`: the three places that lay the cards out, `render`, `card_room` and `focus_areas`, are given the window less
//! this much, so there is ONE sum of the room and the notices, the pill and the panels that stand over the foot of the panes follow it by themselves). With `tabs_hide = "auto"` the row is not in the
//! layout: it comes over the panes (`strip_hide.rs`). With `tabs = "vertical"` the key does nothing, as `tabs_side` does nothing with the strip.

use super::*;
use crate::config::{StripAt, TabsLayout};
use crate::design::{self, Tone};

/// What `render_bar` makes: the bar over the panes, and the row at the window's foot when the strip stands there (`strip_at = "bottom"`) and is drawn this frame.
pub(super) struct BarRows {
    pub(super) bar: gpui_kit::AnyElement,
    /// The strip's own row at the foot of the window: none while the strip stands in the bar, and none while it is hidden and has not come.
    pub(super) foot: Option<gpui_kit::AnyElement>,
}

impl Workspace {
    /// Whether the strip stands at the window's foot: the tabs are along the top (`tabs = "horizontal"`) and `strip_at` says `bottom`. A window with the list of the vertical tabs has no strip to put
    /// anywhere, and a window under 480 points that is asked for the list shows its strip in the bar, as ever.
    pub(super) fn strip_below(&self) -> bool {
        self.config.tabs == TabsLayout::Horizontal && self.config.strip_at == StripAt::Bottom && !self.zen_on()
    }

    /// Whether the strip hides until it is asked for (`tabs_hide = "auto"` or `"hidden"` with the tabs along the top): the list's key read for the strip. With `auto` the pointer at its edge asks;
    /// with `hidden` only a hand does (`tabs_hidden.rs`).
    pub(super) fn strip_hides(&self) -> bool {
        self.config.tabs == TabsLayout::Horizontal && self.config.tabs_hide.hides() && !self.zen_on()
    }

    /// How much of the window's height the strip's row takes in the LAYOUT: the whole row where the strip stands at the foot and does not hide, nothing everywhere else (a strip in the bar's row
    /// is part of the bar, and one that hides comes over the panes).
    pub(super) fn strip_foot(&self) -> f32 {
        if self.strip_below() && !self.strip_hides() { foot_row() } else { 0.0 }
    }

    /// How tall the row is that the strip stands in, wherever that row is: the foot's own, or the bar's where the tabs are along the top.
    pub(super) fn strip_own_row(&self) -> f32 {
        if self.strip_below() {
            foot_row()
        } else if self.bar_is_a_host() {
            // In full screen the band takes in the menu bar's place (`fullscreen_host.rs`).
            super::fullscreen_host::band(self.sidebar.hiding.strip.menu_bar(), strip_row())
        } else {
            strip_row()
        }
    }

    /// The window's height as the cards have it: less the row at the foot.
    pub(super) fn cards_height(&self, height: f32) -> f32 {
        (height - self.strip_foot()).max(0.0)
    }

    /// The row of the strip at the window's foot, around the pieces that `render_bar` made: as wide as the window, `foot_row()` tall, the room before the first piece that the look keeps (`foot_lead`) and the window's own rim at its end. `out` is how much of it is there
    /// (1 at rest and while the strip is in the layout; it fades between 0 and 1 while a hidden strip comes or goes, `strip_hide.rs`, and sits `design::STRIP_SLIDE` points lower for what is missing, toward the window's foot). A strip that hides lies OVER
    /// the panes, so it occludes (what is under it does not hover or take a press) and has the list drawer's fill where the ground is solid (`drawer_fill`); on the Glass it has none and the layer under it is cut away (`layer_above_strip`).
    pub(super) fn strip_foot_row(&self, pieces: gpui_kit::Div, out: f32, fill: Option<Hsla>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let rows = design::top_row();
        let height = rows.foot.row;
        let over = self.strip_hides();
        probe::named(
            pieces
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(-design::STRIP_SLIDE * (1.0 - out)))
                .when(out < 1.0, |this| this.opacity(out))
                .h(px(height))
                .pl(px(rows.foot_lead))
                .pr(px(INSET))
                .flex()
                .items_center()
                .gap(px(design::rhythm::BETWEEN_THINGS))
                .when_some(fill.filter(|_| over), |this, fill| this.bg(fill).shadow(design::shadow(&theme, Tone::Floating)))
                .when(over, |this| this.occlude())
                // The line between the row and the panes that it lies over: the hairline that the list's drawer has at its edge.
                .when(over, |this| {
                    this.child(div().absolute().left_0().right_0().top_0().h(px(1.0)).bg(design::edge(&theme, Tone::Ground)))
                }),
            || "strip-foot".to_string(),
        )
        .into_any_element()
    }

    /// The key `strip_at` was changed (or the layout of the tabs): what the old edge had (a strip that was up, the fade that was on its way) is let go, and the strip is drawn at the other edge from the next frame.
    pub(super) fn strip_at_changed(&mut self, cx: &mut Context<Self>) {
        self.sidebar.hiding.strip.forget();
        cx.notify();
    }

    /// What the scripted run reads of the strip's place (`describe`): where it stands and whether it hides, and nothing for the strip in the bar that never hides, which is what every window had until `strip_at`
    /// and the hiding strip: the line is there only where it tells something new.
    pub(super) fn describe_strip(&self) -> String {
        if self.config.tabs != TabsLayout::Horizontal || (!self.strip_below() && !self.strip_hides()) {
            return String::new();
        }
        let at = if self.strip_below() { "bottom" } else { "top" };
        if self.strip_hides() {
            format!("strip: at the {at}, hides: {}\n", self.describe_strip_hiding().trim_end())
        } else {
            format!("strip: at the {at}\n")
        }
    }
}
