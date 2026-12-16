//! What the card is coloured with: ONE accent, the same for every agent, worked out in one place from a `Theme` so that every colour that is drawn is the same function
//! of the same things and a test can read each of them on all sixteen schemes.
//!
//! The accent is a steel blue: the family has its own hue and a calm saturation (a deeper and a paler one for a light menu and a dark one) and takes its lightness from
//! the menu it stands on, as little as it takes to read 7 : 1 there (`theme::readable`): deep on a light menu, pale on a dark one, and a custom theme gets one that reads on
//! ITS menu whatever its own accent is. The rail is the menu's own colour with a hint of the accent, a stop's dot is the theme's own text as firm as it takes to be seen on the
//! rail, and what is drawn on the accent (the agent's mark on the plate of the handle, the eyes of a creature) is whichever of white and a deep ink reads on it.
//!
//! The words on the card read 4.5 : 1 or better on the menu's colour: the name of the lit level is the accent itself, at every level and for every agent, the highest included.
//! The marks of the track (a stop's dot, the agent's mark that is the handle) read 3 : 1 on what they lie on, as the web counts non-text contrast; a cell of the show is a
//! picture and is not held to it.

use crate::theme::{self, Appearance, Theme};
use gpui_kit::{Hsla, hsla};

/// The least that a mark of the track reads on what it lies on (WCAG 1.4.11), and the little more that keeps a rounded colour above it.
const SEEN: f32 = 3.0;
const SEEN_SLACK: f32 = 0.05;
/// The least that the accent reads on the menu: it is the name of the lit level and the plate of the handle, and the cells are made of it.
pub const ACCENT_READS: f32 = 7.0;
/// The hue of the steel (a turn is 1), and how much of it there is and how light it begins on a light menu and on a dark one, before the menu moves its lightness.
const STEEL_HUE: f32 = 0.585;
const STEEL_LIGHT: (f32, f32) = (0.39, 0.34);
const STEEL_DARK: (f32, f32) = (0.50, 0.78);
/// How much of the accent the rail has in it, on a light menu and on a dark one.
const RAIL_LIGHT: f32 = 0.105;
const RAIL_DARK: f32 = 0.12;
/// How much of the accent a stop's dot has to start with before it is made firm enough to be seen.
const STOP_FIRST: f32 = 0.35;
/// How much of what is drawn on the accent the hairline at the edge of the plate has.
const RING: f32 = 0.18;
/// The two inks that may be drawn on the accent.
const PALE_INK: Hsla = Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 };
const DEEP_INK: Hsla = Hsla { h: 0.0, s: 0.0, l: 0.06, a: 1.0 };

/// Every colour of the card for one theme.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    /// The part of the track that is the track: one step off the menu's own colour, with a hint of the accent in it.
    pub rail: Hsla,
    /// The accent: the plate of the handle, the cells and the tint under them, and the name of the lit level.
    pub accent: Hsla,
    /// What is drawn on the accent: the agent's mark on the plate, a creature's eyes.
    pub on_accent: Hsla,
    /// The dot of a stop on the rail.
    pub stop: Hsla,
    /// The hairline at the edge of the plate: what is drawn on the accent, as a hint.
    pub ring: Hsla,
    /// The name of the lit level in the head, read on the menu: the accent itself, for every level and every agent.
    pub name: Hsla,
}

/// `ink` over `ground` with `first` of itself, made more of itself two points of alpha at a time, only as far as it takes to read `SEEN` on it.
fn firmed(ink: Hsla, first: f32, ground: Hsla) -> Hsla {
    let mut alpha = first;
    while alpha < 1.0 && theme::contrast(theme::over(Hsla { a: alpha, ..ink }, ground), ground) < SEEN + SEEN_SLACK {
        alpha = (alpha + 0.02).min(1.0);
    }
    Hsla { a: alpha, ..ink }
}

/// The accent of `theme`: the steel of its kind of menu, moved in lightness only as far as it takes to read `ACCENT_READS` on the menu.
pub fn accent_of(theme: &Theme) -> Hsla {
    let (saturation, lightness) = if theme.appearance == Appearance::Dark { STEEL_DARK } else { STEEL_LIGHT };
    theme::readable(hsla(STEEL_HUE, saturation, lightness, 1.0), theme.overlay, ACCENT_READS)
}

/// Whichever of white and a deep ink reads better on `ground`.
pub fn ink_on(ground: Hsla) -> Hsla {
    if theme::contrast(PALE_INK, ground) >= theme::contrast(DEEP_INK, ground) { PALE_INK } else { DEEP_INK }
}

/// The colours of the card for `theme`.
pub fn colours(theme: &Theme) -> Colours {
    let dark = theme.appearance == Appearance::Dark;
    let card = theme.overlay;
    let accent = accent_of(theme);
    let rail = theme::mix(card, accent, if dark { RAIL_DARK } else { RAIL_LIGHT });
    let on_accent = ink_on(accent);
    // A stop's dot is the theme's own text, as firm as it takes to read 3 : 1 on the rail.
    let stop = firmed(theme.text, STOP_FIRST, rail);
    Colours { rail, accent, on_accent, stop, ring: Hsla { a: RING, ..on_accent }, name: accent }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;

    /// The least that words read on the card's ground, and the least that what is drawn on the accent reads on it.
    const WORDS: f32 = 4.5;
    const ON_ACCENT_READS: f32 = 4.5;

    /// Every scheme of the window, each as the theme it makes.
    fn themes() -> Vec<(String, Theme)> {
        schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme))).collect()
    }

    #[test]
    fn the_accent_and_the_name_of_the_lit_level_read_seven_to_one_on_the_menu_on_every_scheme() {
        for (scheme, theme) in themes() {
            let palette = colours(&theme);
            let seen = theme::contrast(palette.accent, theme.overlay);
            assert!(seen >= ACCENT_READS - 0.01, "{scheme}: the accent reads {seen:.2} : 1 on the menu");
            assert_eq!(palette.name, palette.accent, "{scheme}: the name of the lit level is the accent, whatever the level and the agent");
            let words = theme::contrast(palette.name, theme.overlay);
            assert!(words >= WORDS, "{scheme}: the name reads {words:.2} : 1");
            let dim = theme::contrast(theme.text_dim, theme.overlay);
            assert!(dim >= WORDS - 0.01, "{scheme}: the ends and the caption read {dim:.2} : 1 on the menu");
        }
    }

    #[test]
    fn what_is_drawn_on_the_plate_reads_on_it_and_the_plate_and_the_dots_read_on_the_rail_on_every_scheme() {
        for (scheme, theme) in themes() {
            let palette = colours(&theme);
            let mark = theme::contrast(palette.on_accent, palette.accent);
            assert!(mark >= ON_ACCENT_READS, "{scheme}: the agent's mark reads {mark:.2} : 1 on the plate");
            let plate = theme::contrast(palette.accent, palette.rail);
            assert!(plate >= SEEN, "{scheme}: the plate reads {plate:.2} : 1 on the rail");
            let dot = theme::contrast(theme::over(palette.stop, palette.rail), palette.rail);
            assert!(dot >= SEEN, "{scheme}: a stop's dot reads {dot:.2} : 1 on the rail");
        }
    }

    #[test]
    fn there_is_one_accent_for_a_theme_deep_on_a_light_menu_and_pale_on_a_dark_one_and_of_one_hue_on_all() {
        let mut hues = Vec::new();
        for (scheme, theme) in themes() {
            let palette = colours(&theme);
            let (accent, menu) = (theme::luminance(palette.accent), theme::luminance(theme.overlay));
            match theme.appearance {
                Appearance::Dark => assert!(accent > menu, "{scheme}: the accent is paler than a dark menu"),
                _ => assert!(accent < menu, "{scheme}: the accent is deeper than a light menu"),
            }
            assert_eq!(colours(&theme).accent, palette.accent, "{scheme}: the same theme gives the same accent");
            hues.push((scheme, palette.accent.h));
        }
        for (scheme, hue) in hues {
            assert!((hue - STEEL_HUE).abs() < 0.002, "{scheme}: the accent keeps the hue of the steel: {hue}");
        }
    }

    #[test]
    fn the_rail_is_the_menu_with_a_hint_of_the_accent_and_the_hairline_is_what_is_drawn_on_the_plate() {
        for (scheme, theme) in themes() {
            let palette = colours(&theme);
            assert_ne!(palette.rail, theme.overlay, "{scheme}: the rail can be told from the menu");
            let (toward_accent, toward_menu) = (theme::contrast(palette.rail, palette.accent), theme::contrast(palette.rail, theme.overlay));
            assert!(toward_accent > toward_menu, "{scheme}: the rail is nearer to the menu than to the accent");
            assert_eq!((palette.ring.h, palette.ring.s, palette.ring.l), (palette.on_accent.h, palette.on_accent.s, palette.on_accent.l));
            assert!(palette.ring.a < 0.5, "{scheme}: the hairline is a hint");
        }
    }
}
