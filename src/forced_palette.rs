//! The theme's own sixteen colours for the text of a pane (`force_palette`, build116 t8).
//!
//! A program that asks for a colour of its own with a 24-bit value (`38;2;r;g;b`) or one of the 240 colours of the extended table (`38;5;n`, n from
//! 16 to 255) chooses a colour that no theme of the person's has, and it may be one that reads badly on the scheme they chose. With the switch on, the
//! colour of the TEXT is replaced by the nearest of the scheme's sixteen ANSI colours, by distance in Oklab (a distance that is near what the eye
//! sees, which a distance in red, green and blue is not); the minimum contrast (`theme::readable`) is applied after it, to what is left.
//!
//! Only the colour of a glyph passes through here. A background, the cursor, the selection, an image and the colours of a Thread are never asked: the
//! window calls `Forced::text` for the colour of the text of a cell and for nothing else, and a colour of the sixteen (or of the program's own
//! changes of them, `OSC 4`, in the slots below 16) is the theme's already and stays.

use crate::theme::TermPalette;
use alacritty_terminal::vte::ansi::{Color, Rgb};

/// A colour in Oklab: lightness, and the green-red and blue-yellow axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lab {
    l: f64,
    a: f64,
    b: f64,
}

/// One channel of sRGB as light (the inverse of the encoding curve).
fn linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// A colour of the terminal in Oklab (Björn Ottosson's matrices, 2020).
pub fn oklab(colour: Rgb) -> Lab {
    let (r, g, b) = (linear(colour.r), linear(colour.g), linear(colour.b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    Lab {
        l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    }
}

/// The square of the distance of two colours in Oklab: enough to say which is nearer.
fn apart(one: Lab, other: Lab) -> f64 {
    let (l, a, b) = (one.l - other.l, one.a - other.a, one.b - other.b);
    l * l + a * a + b * b
}

/// Whether a colour that a program asked for is one that the palette forcing replaces: a 24-bit colour, or one of the 240 of the extended table.
/// The sixteen below are the theme's, and the named ones (the default text, the bright and the dim kinds) are the theme's too.
pub fn is_extended(colour: Color) -> bool {
    matches!(colour, Color::Spec(_)) || matches!(colour, Color::Indexed(slot) if slot >= 16)
}

/// The sixteen colours of a scheme, with their Oklab values worked out once for a frame.
pub struct Forced {
    colours: [(Rgb, Lab); 16],
}

impl Forced {
    pub fn of(palette: &TermPalette) -> Forced {
        Forced { colours: palette.ansi.map(|colour| (colour, oklab(colour))) }
    }

    /// The nearest of the sixteen to `asked`, leaving out the colours equal to `not` where there is one to leave out. A tie goes to the first slot
    /// that has it, so the same colour is the same in every frame. If `not` is every one of the sixteen (a scheme of one colour), nothing is left out.
    pub fn nearest(&self, asked: Rgb, not: Option<Rgb>) -> Rgb {
        let wanted = oklab(asked);
        let pick = |skip: Option<Rgb>| {
            let mut best: Option<(f64, Rgb)> = None;
            for (colour, lab) in &self.colours {
                if skip == Some(*colour) {
                    continue;
                }
                let away = apart(wanted, *lab);
                if best.is_none_or(|(least, _)| away < least) {
                    best = Some((away, *colour));
                }
            }
            best.map(|(_, colour)| colour)
        };
        pick(not).or_else(|| pick(None)).unwrap_or(asked)
    }

    /// The colour that text is drawn in: `asked` is what the program asked for as the window resolved it, and `ground` the colour under the text.
    /// The text of a program that drew it in the very colour of its ground stays so (it hid it), and any other is the nearest of the sixteen that is
    /// not the ground, so that the mapping itself never hides what was in sight; what then reads badly is the minimum contrast's.
    pub fn text(&self, asked: Rgb, ground: Rgb) -> Rgb {
        if asked == ground {
            return asked;
        }
        self.nearest(asked, Some(ground))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme, schemes};

    fn rgb(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    fn forced_of(palette: &TermPalette) -> Forced {
        Forced::of(palette)
    }

    /// Dark and Light, and every scheme of the picker.
    fn palettes() -> Vec<(String, TermPalette)> {
        let mut all = vec![("dark".to_string(), Theme::new(Appearance::Dark).term), ("light".to_string(), Theme::new(Appearance::Light).term)];
        all.extend(schemes::all().iter().map(|scheme| (scheme.id.to_string(), Theme::from_scheme(scheme).term)));
        all
    }

    #[test]
    fn oklab_has_black_at_nothing_white_at_one_and_the_greys_on_the_axis() {
        let black = oklab(rgb(0, 0, 0));
        let white = oklab(rgb(255, 255, 255));
        assert!(black.l.abs() < 1e-3 && (white.l - 1.0).abs() < 1e-3, "{black:?} {white:?}");
        for grey in [30u8, 128, 200] {
            let lab = oklab(rgb(grey, grey, grey));
            assert!(lab.a.abs() < 2e-3 && lab.b.abs() < 2e-3, "{grey}: {lab:?}");
        }
        assert!(apart(black, white) > 0.99 && apart(white, black) == apart(black, white));
    }

    #[test]
    fn each_of_the_sixteen_is_nearest_to_itself_and_a_colour_between_is_nearest_to_the_one_it_is_near() {
        for (id, palette) in palettes() {
            let forced = forced_of(&palette);
            for colour in palette.ansi {
                assert_eq!(forced.nearest(colour, None), colour, "{id}");
            }
        }
        let table = TermPalette { ansi: [rgb(0, 0, 0); 16], ..Theme::new(Appearance::Dark).term };
        let mut ansi = table.ansi;
        ansi[1] = rgb(200, 0, 0);
        ansi[2] = rgb(0, 200, 0);
        ansi[4] = rgb(0, 0, 200);
        ansi[7] = rgb(220, 220, 220);
        let forced = forced_of(&TermPalette { ansi, ..table });
        assert_eq!(forced.nearest(rgb(255, 40, 30), None), ansi[1], "a bright red is the red");
        assert_eq!(forced.nearest(rgb(10, 240, 20), None), ansi[2]);
        assert_eq!(forced.nearest(rgb(40, 30, 255), None), ansi[4]);
        assert_eq!(forced.nearest(rgb(250, 250, 250), None), ansi[7], "a near white is the white and not another light colour");
    }

    #[test]
    fn the_whole_table_of_256_and_a_ramp_of_24_bit_colours_come_out_as_colours_of_the_scheme_in_every_scheme() {
        for (id, palette) in palettes() {
            let forced = forced_of(&palette);
            let ground = palette.bg;
            let own = |colour: Rgb| palette.ansi.contains(&colour);
            for slot in 0..=255u8 {
                let asked = palette.indexed(usize::from(slot));
                let drawn = forced.text(asked, ground);
                if is_extended(Color::Indexed(slot)) {
                    assert!(own(drawn) || asked == ground, "{id}: slot {slot} came out as {drawn:?}");
                }
            }
            for step in 0..=255u32 {
                for asked in [rgb(step as u8, 0, 0), rgb(0, step as u8, 0), rgb(0, 0, step as u8), rgb(step as u8, step as u8, step as u8), rgb(step as u8, 255 - step as u8, (step * 7 % 256) as u8)] {
                    let drawn = forced.text(asked, ground);
                    assert!(own(drawn) || asked == ground, "{id}: {asked:?} came out as {drawn:?}");
                    assert_eq!(forced.text(asked, ground), drawn, "{id}: the same colour is the same every time");
                }
            }
        }
    }

    #[test]
    fn only_a_24_bit_colour_and_the_extended_table_are_replaced_and_never_the_sixteen_or_the_named_ones() {
        use alacritty_terminal::vte::ansi::NamedColor;
        assert!(is_extended(Color::Spec(rgb(1, 2, 3))));
        assert!(is_extended(Color::Indexed(16)) && is_extended(Color::Indexed(231)) && is_extended(Color::Indexed(255)));
        for slot in 0..16u8 {
            assert!(!is_extended(Color::Indexed(slot)), "slot {slot} is one of the theme's sixteen");
        }
        for named in [NamedColor::Foreground, NamedColor::Background, NamedColor::Red, NamedColor::BrightRed, NamedColor::DimRed, NamedColor::Cursor] {
            assert!(!is_extended(Color::Named(named)), "{named:?}");
        }
    }

    #[test]
    fn text_that_the_program_drew_in_the_colour_of_its_ground_stays_hidden_and_other_text_is_never_put_on_its_ground() {
        for (id, palette) in palettes() {
            let forced = forced_of(&palette);
            let ground = palette.bg;
            assert_eq!(forced.text(ground, ground), ground, "{id}: hidden text stays hidden");
            let odd = rgb(ground.r.wrapping_add(1), ground.g, ground.b);
            for asked in [odd, rgb(0, 0, 0), rgb(255, 255, 255), rgb(ground.r / 2, ground.g / 2, ground.b / 2)] {
                if asked != ground {
                    assert_ne!(forced.text(asked, ground), ground, "{id}: {asked:?} must not be put on the ground");
                }
            }
        }
    }

    #[test]
    fn a_scheme_with_two_equal_colours_and_one_of_a_single_colour_give_a_colour_and_do_not_panic() {
        let base = Theme::new(Appearance::Dark).term;
        let mut twins = base.ansi;
        twins[3] = twins[4];
        twins[11] = twins[12];
        let forced = forced_of(&TermPalette { ansi: twins, ..base });
        for step in (0..=255u8).step_by(5) {
            let drawn = forced.nearest(rgb(step, 255 - step, step / 2), None);
            assert!(twins.contains(&drawn));
        }
        // Two colours that are the same are the same answer, whichever slot it is.
        assert_eq!(forced.nearest(twins[3], None), twins[4]);
        // One colour for all sixteen, and it is the ground: nothing can be left out, so it is used.
        let flat = TermPalette { ansi: [rgb(9, 9, 9); 16], ..base };
        let forced = forced_of(&flat);
        assert_eq!(forced.text(rgb(200, 10, 10), rgb(9, 9, 9)), rgb(9, 9, 9));
        assert_eq!(forced.nearest(rgb(200, 10, 10), None), rgb(9, 9, 9));
    }
}
