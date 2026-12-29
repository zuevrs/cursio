//! The scrim under the pill that comes over the panes (b3303: Rex Beta's `ToolbarGradientView`, a backdrop whose frame is the bar's height plus 40 points, drawn under the controls of a toolbar
//! that comes over the content so that they read over any pane, and hidden while the toolbar is concealed). The pill (`chrome_pill.rs`) is the one thing of this window that comes over the
//! panes: its capsules are plates, which hold their own ground, and the scrim is the soft tone that lies under them, as wide as the window and as high as the row of the pill (or down to the
//! foot of its capsules if they stand lower than the row) and `FADE` more, strongest at the top edge and none at the foot. It is the window's own ground in colour, so it darkens a dark window
//! and lightens a light one, and it is a child of the pill, before its capsules: it comes and goes with the pill's fade and is not drawn while the pill is away. It holds nothing: a press
//! on it is a press on the pane under it. What Rex's gradient is made of is not read (only its frame is), so its strength is Cursio's own.

use super::*;
use crate::design::{self, Tone};
use gpui_kit::{Hsla, linear_color_stop, linear_gradient};

/// How far the scrim reaches under the row of the pill: Rex's own number (the frame is the bar's height plus 40).
pub(super) const FADE: f32 = 40.0;

/// How much of the ground's colour the scrim has at the window's top edge.
pub(super) const PEAK: f32 = 0.45;

/// How tall the scrim is: the row of the pill, or down to the foot of its capsules if they stand lower than the row, and `FADE`.
pub(super) fn height(row: f32, foot: f32) -> f32 {
    row.max(foot) + FADE
}

/// What the scrim is at its top edge and at its foot: the ground's colour at `PEAK` and at nothing. The colour is the same at both ends, so that what lies between is not another hue.
pub(super) fn ends(theme: &Theme) -> (Hsla, Hsla) {
    let ground = Hsla { a: 1.0, ..design::fill(theme, Tone::Ground) };
    let peak = if theme.glass { 0.0 } else { PEAK };
    (Hsla { a: peak, ..ground }, Hsla { a: 0.0, ..ground })
}

/// The scrim, as a child of the pill: `width` wide and `height` tall from the window's top edge. The pill stands `lift` points below its place while it comes and goes, so the scrim
/// stands that much above its own, and is where it is whatever the pill does.
pub(super) fn scrim(theme: &Theme, width: f32, height: f32, lift: f32) -> gpui_kit::AnyElement {
    let (top, foot) = ends(theme);
    probe::named(
        div().absolute().top(px(-lift)).left_0().w(px(width)).h(px(height))
            .when(top.a > 0.0, |layer| layer.bg(linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(foot, 1.0)))),
        || "chrome-scrim".to_string(),
    )
    .into_any_element()
}
