//! The colours 16 to 255 of a terminal, made from the scheme (`extended_palette`, build118 t3).
//!
//! xterm's 256 colours are a fixed cube and a fixed ramp of greys, whatever the look of the window is: on a Solarized screen a program that
//! paints with colour 99 draws xterm's purple on a ground that has no such purple. With the setting on, colours 16 to 255 are worked out from
//! the scheme itself, as Ghostty's `palette-generate` does:
//!
//! - the 6x6x6 cube (16 to 231) is a blend, in Oklab, of eight corners: the scheme's background where the three levels are 0, its red, green,
//!   yellow, blue, magenta and cyan at the corners that xterm has them (the corner's number is the ANSI colour's: red 1, green 2, yellow 3,
//!   blue 4, magenta 5, cyan 6), and the scheme's text where they are all 5; the blend is trilinear, so a level between is between;
//! - the 24 greys (232 to 255) go from the background to the text in 24 equal steps in Oklab, never at either end.
//!
//! Colours 0 to 15 are the scheme's own and a program's 24-bit colours are its own: neither is touched here. One way for both families, light
//! and dark: the cube begins at the background and ends at the text, so on a light scheme colour 16 is light and colour 231 is dark, as the
//! scheme's own black and white are the other way about on it. The table is made when a theme is built (`shared`) and never in a frame.

use alacritty_terminal::vte::ansi::Rgb;
use std::sync::Mutex;

/// How many colours there are to make: the cube and the greys.
pub const COUNT: usize = 216 + 24;

/// Colours 16 to 255, in order.
pub type Table = [Rgb; COUNT];

/// A colour in Oklab (Björn Ottosson's, public domain): lightness, and two axes of hue and chroma. Worked in `f64`, so that a colour that goes
/// there and back is the colour it was.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lab {
    l: f64,
    a: f64,
    b: f64,
}

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(value: f64) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let encoded = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

fn lab_of(colour: Rgb) -> Lab {
    let (r, g, b) = (to_linear(colour.r), to_linear(colour.g), to_linear(colour.b));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    Lab {
        l: 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        a: 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        b: 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    }
}

/// The colour of a point of Oklab, held to what a screen has: a point that is outside it is moved to the nearest edge of each channel.
fn rgb_of(lab: Lab) -> Rgb {
    let l = (lab.l + 0.396_337_777_4 * lab.a + 0.215_803_757_3 * lab.b).powi(3);
    let m = (lab.l - 0.105_561_345_8 * lab.a - 0.063_854_172_8 * lab.b).powi(3);
    let s = (lab.l - 0.089_484_177_5 * lab.a - 1.291_485_548_0 * lab.b).powi(3);
    Rgb {
        r: from_linear(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        g: from_linear(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        b: from_linear(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s),
    }
}

fn blend(from: Lab, to: Lab, t: f64) -> Lab {
    Lab { l: from.l + (to.l - from.l) * t, a: from.a + (to.a - from.a) * t, b: from.b + (to.b - from.b) * t }
}

/// Colours 16 to 255 for a scheme with this background, text and ANSI colours (only 1 to 6 are read: the other ten are the scheme's own and
/// stay where they are).
pub fn generate(bg: Rgb, fg: Rgb, ansi: &[Rgb; 16]) -> Table {
    // The corner `c` of the cube has the red bit in 1, the green bit in 2 and the blue bit in 4, which is how the ANSI colours are numbered.
    let corners: [Lab; 8] = std::array::from_fn(|c| match c {
        0 => lab_of(bg),
        7 => lab_of(fg),
        c => lab_of(ansi[c]),
    });
    let mut table = [bg; COUNT];
    for r in 0..6_usize {
        for g in 0..6_usize {
            for b in 0..6_usize {
                let at = [r as f64 / 5.0, g as f64 / 5.0, b as f64 / 5.0];
                let (mut l, mut a, mut bb) = (0.0, 0.0, 0.0);
                for (c, corner) in corners.iter().enumerate() {
                    let weight: f64 = (0..3).map(|axis| if (c >> axis) & 1 == 1 { at[axis] } else { 1.0 - at[axis] }).product();
                    l += weight * corner.l;
                    a += weight * corner.a;
                    bb += weight * corner.b;
                }
                table[36 * r + 6 * g + b] = rgb_of(Lab { l, a, b: bb });
            }
        }
    }
    let (from, to) = (lab_of(bg), lab_of(fg));
    for step in 0..24 {
        table[216 + step] = rgb_of(blend(from, to, (step as f64 + 1.0) / 25.0));
    }
    table
}

/// How many different tables are kept for the run. A table is 720 bytes; a person who edits a look of their own and saves it at every letter
/// makes a table for each one, and past this many a new palette is left with xterm's colours (the setting still stands for the others).
const MOST_KEPT: usize = 512;

/// What a table was made from: the background, the text and the six colours of the cube.
type Key = [u8; 24];

/// The tables that were made, each once, up to `most` of them. The program has one (`KEPT`); a test that wants to see the bound makes a small
/// one of its own, so that it never fills the program's.
struct Kept {
    most: usize,
    tables: Vec<(Key, &'static Table)>,
}

impl Kept {
    const fn new(most: usize) -> Kept {
        Kept { most, tables: Vec::new() }
    }

    fn table(&mut self, bg: Rgb, fg: Rgb, ansi: &[Rgb; 16]) -> Option<&'static Table> {
        let mut key = [0u8; 24];
        for (at, colour) in [bg, fg, ansi[1], ansi[2], ansi[3], ansi[4], ansi[5], ansi[6]].into_iter().enumerate() {
            key[3 * at..3 * at + 3].copy_from_slice(&[colour.r, colour.g, colour.b]);
        }
        if let Some((_, found)) = self.tables.iter().find(|(known, _)| *known == key) {
            return Some(found);
        }
        if self.tables.len() >= self.most {
            return None;
        }
        let table: &'static Table = Box::leak(Box::new(generate(bg, fg, ansi)));
        self.tables.push((key, table));
        Some(table)
    }
}

static KEPT: Mutex<Kept> = Mutex::new(Kept::new(MOST_KEPT));

/// The table for this palette, made once and kept for the whole run (the same palette is the same table, in every window and at every
/// change of look). None when `MOST_KEPT` tables are kept and this is none of them.
pub fn shared(bg: Rgb, fg: Rgb, ansi: &[Rgb; 16]) -> Option<&'static Table> {
    KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).table(bg, fg, ansi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hex: u32) -> Rgb {
        Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
    }

    /// Solarized Dark's numbers, as a scheme of the table has them.
    fn dark() -> (Rgb, Rgb, [Rgb; 16]) {
        let ansi = [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5, 0x4a6a74, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4,
            0x93a1a1, 0xfdf6e3,
        ];
        (c(0x002b36), c(0x839496), ansi.map(c))
    }

    fn light() -> (Rgb, Rgb, [Rgb; 16]) {
        let ansi = [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xa6b1ae, 0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4,
            0x93a1a1, 0xc1c8c4,
        ];
        (c(0xfdf6e3), c(0x586e75), ansi.map(c))
    }

    fn lightness(colour: Rgb) -> f64 {
        lab_of(colour).l
    }

    #[test]
    fn a_colour_goes_to_oklab_and_back_as_it_was() {
        for hex in [0x000000, 0xffffff, 0x808080, 0xff0000, 0x00ff00, 0x0000ff, 0x123456, 0xfdf6e3, 0x002b36] {
            assert_eq!(rgb_of(lab_of(c(hex))), c(hex), "{hex:06x}");
        }
        // Every grey and a spread of the rest: the round trip never moves a colour by one.
        for v in 0..=255u8 {
            let grey = Rgb { r: v, g: v, b: v };
            assert_eq!(rgb_of(lab_of(grey)), grey);
        }
        for r in (0..=255u8).step_by(15) {
            for g in (0..=255u8).step_by(15) {
                for b in (0..=255u8).step_by(15) {
                    let colour = Rgb { r, g, b };
                    assert_eq!(rgb_of(lab_of(colour)), colour);
                }
            }
        }
    }

    #[test]
    fn the_corners_of_the_cube_are_the_schemes_own_colours() {
        for (bg, fg, ansi) in [dark(), light()] {
            let table = generate(bg, fg, &ansi);
            let at = |r: usize, g: usize, b: usize| table[36 * r + 6 * g + b];
            assert_eq!(at(0, 0, 0), bg);
            assert_eq!(at(5, 5, 5), fg);
            assert_eq!(at(5, 0, 0), ansi[1], "red");
            assert_eq!(at(0, 5, 0), ansi[2], "green");
            assert_eq!(at(5, 5, 0), ansi[3], "yellow");
            assert_eq!(at(0, 0, 5), ansi[4], "blue");
            assert_eq!(at(5, 0, 5), ansi[5], "magenta");
            assert_eq!(at(0, 5, 5), ansi[6], "cyan");
        }
    }

    #[test]
    fn the_greys_go_from_the_background_to_the_text_in_steps_and_never_at_the_ends() {
        for (bg, fg, ansi) in [dark(), light()] {
            let table = generate(bg, fg, &ansi);
            let greys = &table[216..];
            assert_eq!(greys.len(), 24);
            let (from, to) = (lightness(bg), lightness(fg));
            let ordered: Vec<f64> = greys.iter().map(|grey| lightness(*grey)).collect();
            for pair in ordered.windows(2) {
                assert!(if to > from { pair[1] >= pair[0] } else { pair[1] <= pair[0] }, "monotonic from {from:.3} to {to:.3}: {ordered:?}");
            }
            assert_ne!(greys[0], bg, "the first grey is a step in");
            assert_ne!(greys[23], fg, "and the last is a step short of the text");
            // Equal steps in lightness, within the rounding of a byte.
            let step = (to - from) / 25.0;
            for (at, l) in ordered.iter().enumerate() {
                let want = from + step * (at as f64 + 1.0);
                assert!((l - want).abs() < 0.01, "grey {at}: lightness {l:.4}, wanted {want:.4}");
            }
        }
    }

    #[test]
    fn a_light_scheme_has_its_cube_begin_light_and_its_ramp_get_darker() {
        let (bg, fg, ansi) = light();
        let table = generate(bg, fg, &ansi);
        assert!(lightness(table[0]) > lightness(table[215]), "16 is the paper and 231 is the ink");
        assert!(lightness(table[216]) > lightness(table[239]));
        let (bg, fg, ansi) = dark();
        let table = generate(bg, fg, &ansi);
        assert!(lightness(table[0]) < lightness(table[215]));
    }

    #[test]
    fn a_background_that_is_a_mid_grey_makes_a_ramp_that_is_still_in_order() {
        // Text and ground a hair apart in lightness, in both directions, and the same.
        for (bg, fg) in [(0x808080, 0x8a8a8a), (0x8a8a8a, 0x808080), (0x7f7f7f, 0x7f7f7f), (0x777777, 0x999999)] {
            let ansi: [Rgb; 16] = std::array::from_fn(|at| c(0x101010 * (at as u32 + 1)));
            let table = generate(c(bg), c(fg), &ansi);
            let ordered: Vec<f64> = table[216..].iter().map(|grey| lightness(*grey)).collect();
            let rising = lightness(c(fg)) >= lightness(c(bg));
            for pair in ordered.windows(2) {
                // A byte of rounding is allowed: the greys of a hair's difference may repeat, and never go back by more than that.
                assert!(if rising { pair[1] + 0.004 >= pair[0] } else { pair[1] <= pair[0] + 0.004 }, "{bg:06x} {fg:06x}: {ordered:?}");
            }
        }
    }

    #[test]
    fn two_equal_ansi_colours_and_extreme_corners_make_valid_colours_and_nothing_panics() {
        let mut ansi: [Rgb; 16] = std::array::from_fn(|at| c(0x080808 * (at as u32 + 1)));
        ansi[2] = ansi[1];
        let table = generate(c(0x000000), c(0xffffff), &ansi);
        assert_eq!(table.len(), 240);
        // The most saturated corners against black and white: the blend leaves the screen's gamut in places and is held to it.
        let ansi: [Rgb; 16] = std::array::from_fn(|at| match at % 3 {
            0 => c(0xff0000),
            1 => c(0x00ff00),
            _ => c(0x0000ff),
        });
        let table = generate(c(0xffffff), c(0x000000), &ansi);
        assert_eq!(table.len(), 240);
        let table = generate(c(0x000000), c(0x000000), &[c(0x000000); 16]);
        assert!(table.iter().all(|colour| *colour == c(0x000000)), "all black in, all black out");
    }

    #[test]
    fn the_same_palette_is_the_same_table_and_a_new_one_when_the_room_is_gone_has_none() {
        let (bg, fg, ansi) = dark();
        let (one, two) = (shared(bg, fg, &ansi).unwrap(), shared(bg, fg, &ansi).unwrap());
        assert!(std::ptr::eq(one, two), "kept once");
        assert_eq!(*one, generate(bg, fg, &ansi));
        // The ten colours that the cube does not read do not make another table.
        let mut other = ansi;
        other[8] = c(0x123456);
        assert!(std::ptr::eq(shared(bg, fg, &other).unwrap(), one));

        // The bound is read on a small store of its own: the program's is never filled by a test.
        let mut small = Kept::new(3);
        let tables: Vec<_> = (0..3u32)
            .map(|step| {
                let mut ansi = ansi;
                ansi[1] = c(0x100000 + step);
                small.table(bg, fg, &ansi).expect("there is room for three")
            })
            .collect();
        assert!(tables.windows(2).all(|pair| !std::ptr::eq(pair[0], pair[1])), "three palettes, three tables");
        let mut fourth = ansi;
        fourth[1] = c(0x7ffff0);
        assert!(small.table(bg, fg, &fourth).is_none(), "a palette that is new when the room is gone has none");
        let mut first = ansi;
        first[1] = c(0x100000);
        assert!(std::ptr::eq(small.table(bg, fg, &first).unwrap(), tables[0]), "one that is kept is still found when the room is gone");
    }
}
