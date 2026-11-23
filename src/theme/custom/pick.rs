//! The geometry of the colour picker of the scheme sheet (b3356), as plain numbers with no window: where a colour is in Oklab, and what a press on the plane or on
//! a slider makes of it.
//!
//! The picker is a plane of the colours that a screen has at one lightness, with green to red going across it and blue to yellow going up it, and two sliders
//! under the hand: lightness and chroma. A colour is held as its lightness, its chroma and its hue (`Pick`), not as the eight-bit colour it comes to, so that a
//! grey keeps the hue the picker had and a pull of the chroma slider down to nothing and up again finds the same hue; the eight-bit colour is what the field
//! of the sheet writes (`Pick::rgb`). The colours that the screen has not are not clipped: a point of the plane that has no colour gives the nearest edge of the
//! colours there are, along its chroma, with its lightness and its hue as they were.
//!
//! Oklab is Björn Ottosson's (2020, public domain), with the matrices that the 256 colours of a terminal are made in (`theme::extended`), worked in `f64` so that
//! a colour that goes there and back is the colour it was.

use alacritty_terminal::vte::ansi::Rgb;
use std::f64::consts::TAU;

/// How far from its middle the plane reaches along each of its axes. The colours of a screen go from -0.23 to 0.28 across it (green to red) and from -0.31 to
/// 0.20 up it (blue to yellow), so that all of them are on a plane that reaches this far.
pub const REACH: f64 = 0.32;

/// What the chroma slider has at its right end: a little more than the most that any colour of the screen has (its magenta, 0.32).
pub const CHROMA_TOP: f64 = 0.33;

/// What a channel may be beyond its ends and be a colour of the screen all the same: the rounding of what is worked out, not a colour that is out.
const SLACK: f64 = 1e-6;

/// Under this much chroma a colour has no hue of its own (a grey is at 1e-9): the hue is the one the picker had.
const HUELESS: f64 = 1e-6;

/// A colour as the picker holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// Lightness: 0 is black and 1 is white.
    pub l: f64,
    /// Chroma: 0 is a grey, and the colours of a screen have up to a third of it, at most where the lightness lets them.
    pub c: f64,
    /// Hue: the angle, in radians from 0 to a turn, from the green to red axis towards the blue to yellow one.
    pub h: f64,
}

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn encode(value: f64) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let encoded = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

fn encoded([r, g, b]: [f64; 3]) -> Rgb {
    Rgb { r: encode(r), g: encode(g), b: encode(b) }
}

/// A colour of the screen as lightness and the two axes of Oklab.
fn lab_of(colour: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (to_linear(colour.r), to_linear(colour.g), to_linear(colour.b));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    (
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    )
}

/// The red, green and blue, in linear light, of a point of Oklab: not held to what a screen has.
fn linear_of(lightness: f64, a: f64, b: f64) -> [f64; 3] {
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

/// Whether a point of Oklab is a colour that a screen has.
fn fits(lightness: f64, a: f64, b: f64) -> bool {
    linear_of(lightness, a, b).iter().all(|channel| (-SLACK..=1.0 + SLACK).contains(channel))
}

/// The most chroma that a colour of this lightness and hue can have and still be one that a screen shows: none at black and at white, which have no hue.
pub fn most_chroma(lightness: f64, hue: f64) -> f64 {
    if lightness <= 0.0 || lightness >= 1.0 {
        return 0.0;
    }
    let (sin, cos) = hue.sin_cos();
    let (mut low, mut high) = (0.0_f64, CHROMA_TOP + 0.1);
    for _ in 0..42 {
        let middle = (low + high) / 2.0;
        if fits(lightness, middle * cos, middle * sin) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// The point of the plane, with each of its two ends at 0 and 1 over its width (from the left) and its height (from the top), as the two axes of Oklab.
fn axes_at(x: f64, y: f64) -> (f64, f64) {
    (REACH * (2.0 * x - 1.0), REACH * (1.0 - 2.0 * y))
}

impl Pick {
    /// A colour of the screen as the picker holds it. A grey has no hue, and has the one that is given: the hue the picker had.
    pub fn of(colour: Rgb, hue: f64) -> Pick {
        let (l, a, b) = lab_of(colour);
        let c = a.hypot(b);
        Pick { l, c, h: if c < HUELESS { hue } else { b.atan2(a).rem_euclid(TAU) } }
    }

    /// The two axes of Oklab of this colour: green to red, and blue to yellow.
    pub fn axes(self) -> (f64, f64) {
        let (sin, cos) = self.h.sin_cos();
        (self.c * cos, self.c * sin)
    }

    /// The colour of the screen that this comes to. One that the screen has not is brought in along its chroma, with its lightness and its hue as they were.
    pub fn rgb(self) -> Rgb {
        let lightness = self.l.clamp(0.0, 1.0);
        let (sin, cos) = self.h.sin_cos();
        let chroma = if fits(lightness, self.c * cos, self.c * sin) { self.c } else { self.c.min(most_chroma(lightness, self.h)) };
        encoded(linear_of(lightness, chroma * cos, chroma * sin))
    }

    /// The same colour with lightness `lightness` (0 to 1). Its chroma is kept as it was, and is brought in only where the colour is made (`rgb`): a pull of the
    /// slider to black, where there is none, and back finds the colour it left.
    pub fn with_lightness(self, lightness: f64) -> Pick {
        Pick { l: lightness.clamp(0.0, 1.0), ..self }
    }

    /// The same colour with chroma `chroma`, or as much of it as the colours of this lightness and hue have.
    pub fn with_chroma(self, chroma: f64) -> Pick {
        Pick { c: chroma.clamp(0.0, most_chroma(self.l, self.h)), ..self }
    }

    /// The colour at the point of the plane (`x` from the left, `y` from the top, each from 0 to 1) in this lightness: its hue and its chroma are the point's, and
    /// the chroma is brought in to the edge of the colours there are where the point is past it.
    pub fn at_plane(self, x: f64, y: f64) -> Pick {
        let (a, b) = axes_at(x, y);
        let c = a.hypot(b);
        let h = if c < HUELESS { self.h } else { b.atan2(a).rem_euclid(TAU) };
        Pick { l: self.l, c: c.min(most_chroma(self.l, h)), h }
    }

    /// Where this colour is on the plane, `(x, y)` as `at_plane` has them: always on it, as the plane reaches past every colour of the screen.
    pub fn on_plane(self) -> (f64, f64) {
        let (a, b) = self.axes();
        ((0.5 + a / (2.0 * REACH)).clamp(0.0, 1.0), (0.5 - b / (2.0 * REACH)).clamp(0.0, 1.0))
    }

    /// The colour that the plane is painted with at a point, in this lightness, or none where the screen has no such colour.
    pub fn plane_colour(self, x: f64, y: f64) -> Option<Rgb> {
        let (a, b) = axes_at(x, y);
        fits(self.l, a, b).then(|| encoded(linear_of(self.l, a, b)))
    }

    /// Where the lightness slider has this colour, from 0 at its left end to 1 at its right.
    pub fn lightness_at(self) -> f64 {
        self.l.clamp(0.0, 1.0)
    }

    /// The colour that the lightness slider is painted with at `t` (0 to 1): this colour at that lightness.
    pub fn lightness_colour(self, t: f64) -> Rgb {
        self.with_lightness(t).rgb()
    }

    /// Where the chroma slider has this colour, from 0 at its left end to 1 at its right (`CHROMA_TOP`).
    pub fn chroma_at(self) -> f64 {
        (self.c / CHROMA_TOP).clamp(0.0, 1.0)
    }

    /// What a press at `t` (0 to 1) of the chroma slider makes of this colour.
    pub fn at_chroma_slider(self, t: f64) -> Pick {
        self.with_chroma(t.clamp(0.0, 1.0) * CHROMA_TOP)
    }

    /// The colour that the chroma slider is painted with at `t` (0 to 1), in the lightness and hue of this colour, or none where they have no such chroma.
    pub fn chroma_colour(self, t: f64) -> Option<Rgb> {
        let (sin, cos) = self.h.sin_cos();
        let chroma = t.clamp(0.0, 1.0) * CHROMA_TOP;
        fits(self.l, chroma * cos, chroma * sin).then(|| encoded(linear_of(self.l, chroma * cos, chroma * sin)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    /// A spread of the colours of the screen: the corners of the cube, the greys, and a grid through the middle.
    fn colours() -> Vec<Rgb> {
        let steps = [0_u8, 1, 17, 64, 100, 128, 129, 200, 254, 255];
        let mut all = Vec::new();
        for r in steps {
            for g in steps {
                for b in steps {
                    all.push(rgb(r, g, b));
                }
            }
        }
        all
    }

    #[test]
    fn a_colour_of_the_screen_goes_through_the_picker_and_comes_back_as_it_was() {
        for colour in colours() {
            assert_eq!(Pick::of(colour, 0.0).rgb(), colour, "{colour:?}");
        }
    }

    #[test]
    fn a_grey_has_no_hue_of_its_own_and_keeps_the_one_the_picker_had() {
        for level in (0..=255).step_by(5) {
            let grey = Pick::of(rgb(level, level, level), 1.25);
            assert_eq!(grey.h, 1.25, "grey {level}");
            assert!(grey.c < HUELESS, "grey {level} has chroma {}", grey.c);
        }
        let blue = Pick::of(rgb(0, 0, 255), 1.25);
        assert!((blue.h - 1.25).abs() > 1.0 && blue.c > 0.3, "{blue:?}");
    }

    #[test]
    fn the_edge_of_the_colours_there_are_is_where_the_most_chroma_says() {
        for lightness in [0.05, 0.2, 0.45, 0.7, 0.9, 0.98] {
            for step in 0..24 {
                let hue = f64::from(step) * TAU / 24.0;
                let most = most_chroma(lightness, hue);
                let (sin, cos) = hue.sin_cos();
                assert!(fits(lightness, (most - 1e-6).max(0.0) * cos, (most - 1e-6).max(0.0) * sin), "L {lightness} hue {hue}: just inside");
                assert!(!fits(lightness, (most + 1e-3) * cos, (most + 1e-3) * sin), "L {lightness} hue {hue}: just outside");
                assert!(most <= CHROMA_TOP, "L {lightness} hue {hue}: {most}");
            }
        }
        assert_eq!(most_chroma(0.0, 1.0), 0.0, "black has no chroma");
        assert_eq!(most_chroma(1.0, 1.0), 0.0, "white has no chroma");
    }

    #[test]
    fn a_press_on_the_plane_makes_the_hue_and_the_chroma_of_the_point_and_keeps_the_lightness() {
        let start = Pick { l: 0.7, c: 0.05, h: 3.0 };
        // Across it goes green to red and up it goes blue to yellow: to the right of the middle is the hue of red, above it is the hue of yellow.
        let right = start.at_plane(0.8, 0.5);
        assert!(right.h < 0.05 || right.h > TAU - 0.05, "{right:?}");
        let above = start.at_plane(0.5, 0.2);
        assert!((above.h - TAU / 4.0).abs() < 0.05, "{above:?}");
        let left = start.at_plane(0.2, 0.5);
        assert!((left.h - TAU / 2.0).abs() < 0.05, "{left:?}");
        for (x, y) in [(0.8, 0.5), (0.5, 0.2), (0.2, 0.5), (0.5, 0.9), (0.95, 0.95), (0.0, 0.0), (1.0, 0.3)] {
            let made = start.at_plane(x, y);
            assert_eq!(made.l, 0.7, "({x}, {y})");
            assert!(made.c <= most_chroma(0.7, made.h) + 1e-12, "({x}, {y}): {made:?}");
        }
        // The middle is a grey, with the hue the picker had.
        let middle = start.at_plane(0.5, 0.5);
        assert!(middle.c < HUELESS && middle.h == 3.0, "{middle:?}");
    }

    #[test]
    fn what_the_plane_is_painted_with_is_what_a_press_there_makes_and_there_is_none_where_there_is_no_colour() {
        let pick = Pick { l: 0.6, c: 0.1, h: 0.5 };
        let (mut painted, mut holes) = (0, 0);
        for column in 0..20 {
            for row in 0..20 {
                let (x, y) = ((f64::from(column) + 0.5) / 20.0, (f64::from(row) + 0.5) / 20.0);
                match pick.plane_colour(x, y) {
                    Some(colour) => {
                        painted += 1;
                        assert_eq!(pick.at_plane(x, y).rgb(), colour, "({x}, {y})");
                    }
                    None => {
                        holes += 1;
                        // A press in a hole is brought in to the edge, which is a colour of the screen with less chroma than the point had.
                        let (a, b) = axes_at(x, y);
                        assert!(pick.at_plane(x, y).c < a.hypot(b), "({x}, {y})");
                    }
                }
            }
        }
        assert!(painted > 40 && holes > 40, "the colours at one lightness are some of the plane and not all of it: {painted} painted, {holes} not");
    }

    #[test]
    fn a_colour_is_on_the_plane_where_a_press_would_have_put_it() {
        for colour in [rgb(200, 30, 30), rgb(30, 200, 90), rgb(60, 60, 220), rgb(240, 220, 40), rgb(128, 128, 128)] {
            let pick = Pick::of(colour, 0.0);
            let (x, y) = pick.on_plane();
            assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y), "{colour:?}: ({x}, {y})");
            let again = pick.at_plane(x, y);
            assert_eq!(again.rgb(), colour, "{colour:?}");
        }
    }

    #[test]
    fn a_colour_that_the_screen_has_not_is_brought_in_along_its_chroma_with_its_lightness_and_hue_as_they_were() {
        let wanted = Pick { l: 0.5, c: 0.32, h: 0.5 };
        assert!(!fits(wanted.l, wanted.axes().0, wanted.axes().1), "the premise: there is no such colour");
        let made = Pick::of(wanted.rgb(), 0.0);
        assert!((made.l - wanted.l).abs() < 0.01, "{made:?}");
        assert!((made.h - wanted.h).abs() < 0.05, "{made:?}");
        assert!(made.c < wanted.c && made.c > 0.1, "{made:?}");
    }

    #[test]
    fn the_sliders_keep_the_other_two_of_the_colour_and_have_no_chroma_at_black_and_at_white() {
        let pick = Pick { l: 0.6, c: 0.1, h: 4.0 };
        let lighter = pick.with_lightness(0.8);
        assert_eq!((lighter.h, lighter.l), (4.0, 0.8));
        assert!(lighter.c <= 0.1 + 1e-12);
        let paler = pick.with_chroma(0.02);
        assert_eq!((paler.l, paler.h, paler.c), (0.6, 4.0, 0.02));
        let most = pick.with_chroma(10.0);
        assert_eq!((most.l, most.h), (0.6, 4.0));
        assert!(most.c > 0.1 && most.c <= most_chroma(0.6, 4.0) + 1e-12, "{most:?}");
        for end in [0.0, 1.0] {
            let there = pick.with_lightness(end);
            assert_eq!(there.rgb(), if end == 0.0 { rgb(0, 0, 0) } else { rgb(255, 255, 255) });
            assert_eq!(there.with_lightness(0.6).rgb(), pick.rgb(), "{end}: the chroma that was there is there again");
        }
        // The sliders say where the colour is on them and a press there makes it again.
        assert!((pick.lightness_at() - 0.6).abs() < 1e-12);
        let again = pick.at_chroma_slider(pick.chroma_at());
        assert!((again.c - 0.1).abs() < 1e-12 && again.l == 0.6, "{again:?}");
        // The chroma slider is painted where the colours are and left bare past them.
        assert!(pick.chroma_colour(0.0).is_some(), "no chroma is a grey, always there");
        assert_eq!(pick.chroma_colour(1.0), None, "a third of chroma is more than the colours of 0.6 have in this hue");
    }
}
