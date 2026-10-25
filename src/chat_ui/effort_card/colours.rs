//! What the card is coloured with: the theme's own tones and the two colours of the agent's look (`vendors::effort_look`), worked out in one
//! place from a `Theme`, a look and where the handle is, so that every colour that is drawn is the same function of the same things and a
//! test can read each of them on all sixteen schemes.
//!
//! The words on the card read 4.5 : 1 or better on the menu's own colour, whatever the look: the name is the look's colour moved only as far
//! as it takes (`theme::readable`), the ends and the caption are the theme's `text_dim`. The marks of the track (a stop's dot, the stroke
//! round the handle) read 3 : 1 on what they lie on, as the web counts non-text contrast; a cell of the show is a picture and is not held to it.

use crate::theme::{self, Appearance, Theme};
use crate::vendors::effort_look::EffortLook;
use gpui_kit::Hsla;

/// The least that a mark of the track reads on what it lies on (WCAG 1.4.11), and the little more that keeps a rounded colour above it.
const SEEN: f32 = 3.0;
const SEEN_SLACK: f32 = 0.05;
/// The least that words read on the card's ground.
pub const WORDS: f32 = 4.5;
/// The place of the last stop that has a fill: six stops are the most, and their last but one is at four fifths of the track.
const LAST_BELOW_TOP: f32 = 0.8;
/// The ink of a dot on a fill that white does not read on: nearly black, the same on every ground.
const DEEP_INK: Hsla = Hsla { h: 0.0, s: 0.0, l: 0.06, a: 1.0 };

/// `0xRRGGBB` as a colour.
pub fn hex(rgb: u32) -> Hsla {
    gpui_kit::rgb(rgb).into()
}

/// Every colour of the card for one theme, look and place of the handle.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    /// The part of the track that is not filled: one step off the menu's own colour, with a hint of the look in it.
    pub well: Hsla,
    /// What the fill is at the first stop and under the handle (it goes from the one to the other, the higher the handle the more of the glow).
    pub fill_from: Hsla,
    pub fill_to: Hsla,
    /// The dot of a stop on the fill and on the well.
    pub dot_on_fill: Hsla,
    pub dot_on_well: Hsla,
    /// The ground of the track at the top stop, where the cells are, and what a cell is at no light and at the full.
    pub show_ground: Hsla,
    pub cell_off: Hsla,
    pub cell_on: Hsla,
    /// The handle's body, the line round it, and the agent's mark on it at the top stop.
    pub handle: Hsla,
    pub handle_ring: Hsla,
    pub glyph: Hsla,
    /// The light round the handle at the top stop.
    pub glow: Hsla,
    /// The name of the lit level in the head, read on the menu.
    pub name: Hsla,
}

/// How far up the track `place` (0 to 1) takes the fill towards the glow: by the square, so that the middle of the track is still the base.
fn ease(place: f32) -> f32 {
    place.clamp(0.0, 1.0).powi(2)
}

/// `ink` over `ground` with `first` of itself, made more of itself two points of alpha at a time, only as far as it takes to read `SEEN` on it.
fn firmed(ink: Hsla, first: f32, ground: Hsla) -> Hsla {
    let mut alpha = first;
    while alpha < 1.0 && theme::contrast(theme::over(Hsla { a: alpha, ..ink }, ground), ground) < SEEN + SEEN_SLACK {
        alpha = (alpha + 0.02).min(1.0);
    }
    Hsla { a: alpha, ..ink }
}

/// The colours of the card for `theme`, the agent's `look` and the handle at `place` along the track (0 first stop, 1 last).
pub fn colours(theme: &Theme, look: &EffortLook, place: f32) -> Colours {
    let dark = theme.appearance == Appearance::Dark;
    let hue = if dark { look.dark } else { look.light };
    let (base, glow) = (hex(hue.base), hex(hue.glow));
    let card = theme.overlay;
    let lift = ease(place);

    let well = theme::mix(theme::mix(card, theme.text, 0.07), base, 0.08);
    // A dark ground takes the colour nearly as it is; a light one takes it a little paler, so that the fill is a tint of the look and not a
    // slab of its deepest tone.
    let strength = if dark { 0.90 } else { 0.80 };
    let fill_from = theme::mix(well, base, strength);
    let fill_to = theme::mix(fill_from, glow, 0.15 + 0.55 * lift);

    let handle = if dark { gpui_kit::hsla(0.0, 0.0, 0.97, 1.0) } else { gpui_kit::hsla(0.0, 0.0, 1.0, 1.0) };
    let handle_ring = theme::readable(theme::mix(theme.text, well, 0.4), well, SEEN + SEEN_SLACK);
    let glyph = theme::readable(theme::mix(base, theme.text, 0.1), handle, SEEN + SEEN_SLACK + 0.5);

    // The ground of the show is the menu's own colour with a hint of the look, so that a lit cell is a light on it and not one brown among browns.
    let show_ground = theme::mix(card, base, if dark { 0.08 } else { 0.10 });
    let cell_off = theme::mix(show_ground, base, if dark { 0.22 } else { 0.24 });
    let cell_on = theme::mix(base, glow, if dark { 0.92 } else { 0.55 });

    let name = theme::readable(theme::mix(base, glow, 0.35 + 0.55 * lift), card, WORDS);
    // A stop's dot on the fill is the handle's white where white reads 3 : 1 on the palest the fill gets (the last stop below the top, where
    // the cells take over), and a deep ink where it does not (a pale look such as lime or cyan). It is one choice for the look and not for the
    // place, so that the dots never flip from light to dark while the handle glides.
    let palest = theme::mix(fill_from, glow, 0.15 + 0.55 * ease(LAST_BELOW_TOP));
    let ink = if theme::contrast(handle, palest) >= SEEN + SEEN_SLACK { handle } else { DEEP_INK };
    let dot_on_fill = firmed(ink, 0.70, fill_to);
    let dot_on_well = firmed(theme.text, 0.35, well);

    Colours { well, fill_from, fill_to, dot_on_fill, dot_on_well, show_ground, cell_off, cell_on, handle, handle_ring, glyph, glow, name }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;
    use crate::vendors;

    fn looks() -> Vec<(String, EffortLook)> {
        let mut rows: Vec<(String, EffortLook)> = vendors::all().iter().map(|&vendor| (format!("{vendor:?}"), vendor.spec().effort_look)).collect();
        rows.push(("the default look".to_string(), vendors::DEFAULT_EFFORT_LOOK));
        rows
    }

    /// Every scheme of the window, each as the theme it makes.
    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
    }

    #[test]
    fn the_name_and_the_words_of_the_card_read_four_and_a_half_to_one_on_every_scheme_for_every_look_and_place() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                for place in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                    let palette = colours(&theme, &look, place);
                    let seen = theme::contrast(palette.name, theme.overlay);
                    assert!(seen >= WORDS - 0.01, "{who} on {scheme} at {place}: the name reads {seen:.2} : 1 on the menu");
                }
            }
            for (name, ink) in [("the ends", theme.text_dim), ("the caption", theme.text_dim)] {
                let seen = theme::contrast(ink, theme.overlay);
                assert!(seen >= WORDS - 0.01, "{scheme}: {name} read {seen:.2} : 1 on the menu");
            }
        }
    }

    #[test]
    fn the_marks_of_the_track_read_three_to_one_on_what_they_lie_on_on_every_scheme() {
        for (scheme, theme) in themes() {
            for (who, look) in looks() {
                let palette = colours(&theme, &look, 0.5);
                let on_well = theme::contrast(theme::over(palette.dot_on_well, palette.well), palette.well);
                assert!(on_well >= SEEN, "{who} on {scheme}: a stop's dot on the well reads {on_well:.2} : 1");
                let on_fill = theme::contrast(theme::over(palette.dot_on_fill, palette.fill_to), palette.fill_to);
                assert!(on_fill >= SEEN, "{who} on {scheme}: a stop's dot on the fill reads {on_fill:.2} : 1");
                let ring = theme::contrast(palette.handle_ring, palette.well);
                assert!(ring >= SEEN, "{who} on {scheme}: the line round the handle reads {ring:.2} : 1 on the well");
                let glyph = theme::contrast(palette.glyph, palette.handle);
                assert!(glyph >= SEEN, "{who} on {scheme}: the agent's mark reads {glyph:.2} : 1 on the handle");
            }
        }
    }

    #[test]
    fn the_light_schemes_have_their_own_colours_and_not_the_dark_ones() {
        let made = |id: &str| Theme::from_scheme(schemes::find(id).expect("a scheme of Cursio's own"));
        let (dark, light) = (made(schemes::CURSIO_DARK), made(schemes::CURSIO_LIGHT));
        for (who, look) in looks() {
            let (on_dark, on_light) = (colours(&dark, &look, 1.0), colours(&light, &look, 1.0));
            assert_ne!(on_dark.cell_on, on_light.cell_on, "{who}: the lit cell is the same on both grounds");
            assert_ne!(on_dark.fill_from, on_light.fill_from, "{who}: the fill is the same on both grounds");
            assert!(on_dark.name != on_light.name, "{who}: the name is the same on both grounds");
        }
    }
}
