//! What a float and its chip cast, and what lies between two casts while one becomes the other. Each is ONE soft black shadow, at the numbers of Rex Beta's floating
//! panes (`FloatingPaneElevation.shadow(in:)`: darker over a dark look than over a light one, 10 points of blur and 3 below, a point smaller than the card on every side;
//! the capsule of a pane that is put away, `capsuleShadow`: 18 per cent, 6 points of blur and 2 below, the same in both looks). Before, a float cast the three tight layers
//! of a menu in both looks, and a chip cast nothing in a dark look and 4 per cent in a light one.
//!
//! A cast is a few numbers and not a tone of the ladder (`design::shadow`) because it has to be a step that can be put half way between two (`Cast::mix`): the card that is
//! on its way from a tile to a float, or from a float to a chip, casts what lies between the two at every moment (`morph.rs`).

use crate::scale::px;
use crate::theme::{Appearance, Theme};
use gpui_kit::{BoxShadow, hsla, point};

/// One shadow of black: how dark it is, how soft, how far below its box it falls and how much smaller (less than 0) or bigger it is than the box, all but the first in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cast {
    pub alpha: f32,
    pub blur: f32,
    pub down: f32,
    pub spread: f32,
}

impl Cast {
    /// Nothing cast: what a tile of the Glass casts.
    pub(super) const NONE: Cast = Cast { alpha: 0.0, blur: 0.0, down: 0.0, spread: 0.0 };

    /// What a shadow of the window says in these numbers: the first of its layers (the shadow of a card is one).
    pub(super) fn of(shadow: &BoxShadow) -> Cast {
        let points = |value: gpui_kit::Pixels| crate::scale::design(f32::from(value));
        Cast { alpha: shadow.color.a, blur: points(shadow.blur_radius), down: points(shadow.offset.y), spread: points(shadow.spread_radius) }
    }

    /// The cast that lies `t` of the way from this one to `to`: this one at 0 and `to` at 1, exactly.
    pub(super) fn mix(self, to: Cast, t: f32) -> Cast {
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return to;
        }
        let at = |from: f32, to: f32| from + (to - from) * t;
        Cast { alpha: at(self.alpha, to.alpha), blur: at(self.blur, to.blur), down: at(self.down, to.down), spread: at(self.spread, to.spread) }
    }

    /// The shadow in the terms the window draws: none where nothing is cast.
    pub(super) fn shadow(self) -> Vec<BoxShadow> {
        if self.alpha <= 0.001 {
            return Vec::new();
        }
        vec![BoxShadow { color: hsla(0.0, 0.0, 0.0, self.alpha), offset: point(px(0.0), px(self.down)), blur_radius: px(self.blur.max(0.0)), spread_radius: px(self.spread), inset: false }]
    }
}

/// What a float casts: Rex's base of 14 per cent, taken up by 1.9 over a dark look and down by 0.55 over a light one (the float with the keyboard has a second base of Rex's that was not
/// read, so both stand on the first). Over the Glass it casts too: it lies over other panes, not on the ground.
pub(super) fn float_cast(theme: &Theme) -> Cast {
    let scale = if theme.appearance == Appearance::Dark { 1.9 } else { 0.55 };
    Cast { alpha: (0.14_f32 * scale).min(0.85), blur: 10.0, down: 3.0, spread: -1.0 }
}

/// What a chip casts: the same in both looks.
pub(super) fn chip_cast(_theme: &Theme) -> Cast {
    Cast { alpha: 0.18, blur: 6.0, down: 2.0, spread: 0.0 }
}

/// What a tile of the split casts where a float comes out of it: what its card casts (`pane_fade::lift`, none on the Glass), so that the first frame of the card is the tile as it stands.
pub(super) fn tile_cast(theme: &Theme) -> Cast {
    super::super::pane_fade::lift(theme, 0.0).first().map_or(Cast::NONE, Cast::of)
}

#[cfg(test)]
#[path = "cast_tests.rs"]
mod tests;
