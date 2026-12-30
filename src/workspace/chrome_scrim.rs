//! The pill follows Rex Beta's ToolbarGradientView frame (b3303), one row plus 40 points.
//! A neutral wash preserves the wallpaper's hue on Glass. Solid uses the window ground.

use super::*;
use crate::design::{self, Tone};
use crate::theme::Appearance;
use gpui_kit::{Hsla, black, white};

pub(super) const FADE: f32 = 40.0;

/// Peak opacity on dark Glass, light Glass and Solid, respectively.
pub(super) const HEAD_VEIL: (f32, f32, f32) = (0.40, 0.60, 1.00);
pub(super) const REST_VEIL: (f32, f32, f32) = (0.16, 0.32, 0.85);
pub(super) const SIDE_VEIL: (f32, f32, f32) = (0.22, 0.40, 1.00);
pub(super) const PILL_VEIL: (f32, f32, f32) = (0.22, 0.40, 0.45);

pub(super) fn veil_ink(theme: &Theme, (dark, light, solid): (f32, f32, f32)) -> (Hsla, f32) {
    if !theme.glass {
        (design::fill(theme, Tone::Ground), solid)
    } else if theme.appearance == Appearance::Dark {
        (black(), dark)
    } else {
        (white(), light)
    }
}

impl Workspace {
    /// The list knows its scroll offset and which surface it can fade into.
    pub(crate) fn thread_rest_veil(glass: Option<&Theme>, ground: Option<Hsla>) -> Option<(Hsla, f32)> {
        match glass {
            Some(theme) => Some(veil_ink(theme, REST_VEIL)),
            None => ground.map(|ink| (ink, REST_VEIL.2)),
        }
    }
}

/// Fade the rows themselves under the sidebar controls so Glass can stay translucent.
pub(super) fn side_fade_factor(y_from_top: f32, band: f32) -> f32 {
    let t = ((y_from_top - band) / 44.0).clamp(0.0, 1.0);
    for pair in design::VEIL_STOPS.windows(2) {
        let ((t0, k0), (t1, k1)) = (pair[0], pair[1]);
        if t <= t1 {
            let k = k0 + (k1 - k0) * ((t - t0) / (t1 - t0));
            return 1.0 - 0.94 * k;
        }
    }
    1.0
}

/// Include the foot of the capsules if they stand lower than the row.
pub(super) fn height(row: f32, foot: f32) -> f32 {
    row.max(foot) + FADE
}

pub(super) fn ends(theme: &Theme) -> (Hsla, f32) {
    veil_ink(theme, PILL_VEIL)
}

/// Counter the pill's lift so the veil stays against the top of the window as the controls move.
pub(super) fn scrim(theme: &Theme, width: f32, height: f32, lift: f32) -> gpui_kit::AnyElement {
    let (ink, peak) = ends(theme);
    probe::named(
        div().absolute().top(px(-lift)).left_0().w(px(width)).h(px(height)).child(design::veil(ink, peak, height)),
        || "chrome-scrim".to_string(),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn veil_stops_move_forward_and_lose_opacity() {
        for pair in design::VEIL_STOPS.windows(2) {
            let ((t0, k0), (t1, k1)) = (pair[0], pair[1]);
            assert!(0.0 <= t0 && t0 < t1 && t1 <= 1.0);
            assert!(1.0 >= k0 && k0 > k1 && k1 >= 0.0);
        }
    }

    #[test]
    fn rows_recover_continuously_as_they_clear_the_controls() {
        let band = 36.0;
        let lowest = side_fade_factor(band, band);
        assert!(lowest > 0.0 && lowest < 1.0);
        assert_eq!(side_fade_factor(-1.0, band), lowest);
        let mut previous = lowest;
        for i in 1..=1000 {
            let y = band + i as f32 / 10.0;
            let opacity = side_fade_factor(y, band);
            assert!(opacity >= previous && opacity <= 1.0);
            assert_eq!(opacity, side_fade_factor(y - band, 0.0));
            previous = opacity;
        }
        assert_eq!(previous, 1.0);
    }

    #[test]
    fn pill_follows_glass_appearance_and_returns_to_ground_on_solid() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let mut theme = Theme::new(appearance);
            theme.glass = true;
            let (ink, peak) = ends(&theme);
            assert_eq!(ink, if appearance == Appearance::Dark { black() } else { white() });
            assert!(peak > 0.0 && peak < 1.0);
            theme.glass = false;
            assert_eq!(ends(&theme), (design::fill(&theme, Tone::Ground), PILL_VEIL.2));
        }
    }
}
