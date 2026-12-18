//! The setting `diff_colours`: the two colours of a change, the one of a line that was added and the one of a line that was taken away, for a person who cannot tell a green from a red
//! or who wants more of them.
//!
//! It is a pass over a theme that is made already, as `text_contrast` is (`text_contrast.rs`), and never a part of making one, so that `standard` is every look exactly as it was:
//! `with_diff_colours` hands the theme back as it is, and every place that draws a change asks the theme for the colour of an added line and of a removed one (`diff_add`,
//! `diff_del`) and for how much of it the fill behind a line holds (`diff_wash`), which are the marks of a state, `ok` and `danger`, and the shares that were always used, until a setting
//! has chosen others.
//!
//! `colour_blind` is the pair that stays two colours where green and red do not: a blue and an orange (the pair that Okabe and Ito picked for it), each moved only as far as it takes to
//! read on every surface a change is drawn on. `high_contrast` keeps the hues of the look, takes them part of the way to the end of the scale that is far from what is behind them and then
//! as far as 7 to 1 asks, and lays a heavier fill under a changed line as long as the words of the line still read on it. Where that would make the added and the removed one colour (a look of the
//! middle has no ink that reads 7 to 1 on every surface but the end of the scale itself), it asks a little less, down to the 4.5 of words, and where even that leaves them one colour the look keeps the marks it has.
//!
//! The surfaces are the ones the words of the window are read on, and on two kinds of them an ink is asked less than the rest, for there it cannot be asked more and stay a colour: the ones that are
//! pointed at, picked or pressed (`LIT_MOST`), and, on the Glass, the ones over the worst desktop that could be behind the window (white behind a dark look, black behind a light one), where a mark is
//! asked 3 to 1 (`QUIET_WORST_LEAST`) as the quiet words are held there (`glassy_held`); over a typical desktop (`TYPICAL_DESKTOP`) the Glass is asked all that is asked. Held to 7 to 1 on such a surface
//! a dark look's inks would all be white, and the added and the removed would be one colour.

use super::*;
use crate::config::DiffColours;

/// The least that the colour of a changed line reads at `colour_blind`, on every surface a change is drawn on: what is asked of words (4.5 to 1), and the mark of a line is no
/// less than that.
pub const BLIND_LEAST: f32 = 4.5;

/// The least that it reads at `high_contrast`: the enhanced level of WCAG.
pub const HIGH_LEAST: f32 = 7.0;

/// How many times a fill behind a changed line may be what it was at `high_contrast`, at the most.
pub const HIGH_WASH: f32 = 2.0;

/// How far the colours of the look go towards the end of the scale that is far from what is behind them at `high_contrast`, before anything is asked of them.
const HIGH_MIX: f32 = 0.35;

/// How far apart the added and the removed must stand at `high_contrast`, as the distance between them in CIELAB (`lab_apart`; about 2 is the least that an eye sees as a difference): two colours
/// that are 20 apart are never taken for one.
pub(super) const APART: f32 = 20.0;

/// What the words of a changed line must still read, on the fill that is laid behind it at `high_contrast` (the fill is heavier, and the words are on it).
const WORDS_ON_FILL_LEAST: f32 = 7.0;

/// The share of the colour that the fill behind a changed line holds in the Thread, as the places that draw one have always had it.
const LINE_SHARE: f32 = 0.16;

/// No fill is more of its colour than this, whatever the setting multiplies it by.
const MOST_SHARE: f32 = 0.6;

/// The colours that a change is drawn with once a setting other than `standard` has chosen them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffInks {
    /// A line that was added: its mark, its numbers and its colour in the code of a block.
    pub add: Hsla,
    /// A line that was taken away.
    pub del: Hsla,
    /// How many times the fill behind a line is what it was: 1 is the share that every place has always used.
    pub wash: f32,
}

/// How many different pairs of colours are kept for the run. A pair is made when a window is dressed, which is a person's choice of a look or of a setting, and a pair is 40 bytes that are never given back; but
/// a swatch that is dragged in the editor of a look of one's own, with a setting of the diff colours on, dresses the window at every step, and each step is a pair. Past this many a look is left with the
/// marks of a state (`ok` and `danger`, which read 4.5 to 1 on every surface), as `extended` leaves a palette with xterm's colours: the setting still stands for the pairs that are kept.
pub(super) const MOST_KEPT: usize = 512;

/// The pairs that were made, each once, up to `most` of them. The program has one (`kept`); a test that wants to see the bound makes a small one of its own, so that it never fills the program's.
pub(super) struct Kept {
    most: usize,
    pub(super) pairs: Vec<&'static DiffInks>,
}

impl Kept {
    pub(super) const fn new(most: usize) -> Kept {
        Kept { most, pairs: Vec::new() }
    }

    pub(super) fn pair(&mut self, inks: DiffInks) -> Option<&'static DiffInks> {
        if let Some(same) = self.pairs.iter().copied().find(|same| **same == inks) {
            return Some(same);
        }
        if self.pairs.len() >= self.most {
            return None;
        }
        let made: &'static DiffInks = Box::leak(Box::new(inks));
        self.pairs.push(made);
        Some(made)
    }
}

/// The pair of colours `inks`, kept for as long as the program runs, and the one kept before where there is one that is the same. A theme holds its pair by this reference (8 bytes) and not by the colours (40), for
/// a theme is copied into every row that a list draws and a menu of two thousand models is two thousand of them. None when `MOST_KEPT` pairs are kept and this is none of them: the theme then has no pair, which is
/// the marks of a state.
fn kept(inks: DiffInks) -> Option<&'static DiffInks> {
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Kept::new(MOST_KEPT));
    KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pair(inks)
}

/// The most that an ink is asked to read on a surface that is pointed at, picked or pressed (4.5 to 1, what is asked of words): such a fill is the surface at rest taken a tenth or so of the way to
/// the words, and on a dark look the lightest of them is nearly as light as the words are, where 7 to 1 is only the end of the scale itself, for the added and the removed alike.
const LIT_MOST: f32 = 4.5;

/// A surface that a change is drawn on, as the one colour it comes to, and the most that an ink is asked to read on it (`asked`): no most at all (`f32::MAX`) on a surface at rest.
pub(super) type Stand = (Hsla, f32);

/// What an ink is asked on a surface where `least` is asked of it: `least`, and no more than the most of the surface.
pub(super) fn asked(least: f32, stand: Stand) -> f32 {
    least.min(stand.1)
}

/// The colours of the surfaces, one by one.
fn grounds(surfaces: &[Stand]) -> Vec<Hsla> {
    surfaces.iter().map(|stand| stand.0).collect()
}

impl Theme {
    /// This theme with the colours of a change the setting asks: `standard` is the theme itself.
    pub fn with_diff_colours(self, choice: DiffColours) -> Theme {
        match choice {
            DiffColours::Standard => Theme { diff: None, ..self },
            DiffColours::ColourBlind => self.blind(),
            DiffColours::HighContrast => self.high(),
        }
    }

    /// That the setting has chosen the colours of a change (`colour_blind`, `high_contrast`): false at `standard`, where a place that has colours of its own for a change draws them.
    pub fn diff_chosen(&self) -> bool {
        self.diff.is_some()
    }

    /// The colour of a line that was added: the mark of a state that is fine (`ok`) until the setting has chosen another.
    pub fn diff_add(&self) -> Hsla {
        self.diff.map_or(self.ok, |inks| inks.add)
    }

    /// The colour of a line that was taken away: the mark of a state that is wrong (`danger`) until the setting has chosen another.
    pub fn diff_del(&self) -> Hsla {
        self.diff.map_or(self.danger, |inks| inks.del)
    }

    /// The colour that a FILL behind a changed line is made of (the rows of a patch, the highlight of a line in the file's view): the mark's own colour (`diff_add`, `diff_del`) in a dark look and wherever
    /// the setting has chosen the marks, and in a light look with the standard marks the same hue at a middle tone. A light look's marks are the dark end of their hue (they are words, and read 4.5 to 1 on the
    /// card), and a share of a dark ink laid on a pale ground is a grey that has only a hint of the hue (the rows of a patch were 3 to 5 of chroma, the added one and the removed one 7 apart); the same share of
    /// the hue at a middle tone is a pale tint that still has the hue, as Cursor's rows are (`TINT_LIGHTNESS`, `TINT_CHROMA`).
    ///
    /// A mark that has lost its hue is not the tint: on a ground of the middle no mark that reads is anything but the end of the scale (`readable_on`), both marks are white (or black) and a fill of
    /// either would be the same grey for an added line and a removed one. The fill is then made of the family's own green and red (`own_change`), as a look with room for a hue has it.
    pub fn diff_tint(&self, added: bool) -> Hsla {
        let ink = if added { self.diff_add() } else { self.diff_del() };
        let ink = if self.diff.is_none() && lch_of(ink).1 < LOST_HUE { own_change(self.appearance, added) } else { ink };
        if self.diff.is_some() || self.appearance == Appearance::Dark {
            return ink;
        }
        middle_tone_of(ink)
    }

    /// The fill behind a changed line laid on `ground` (a solid colour), where the place has always held `share` of the colour: what every place that fills a line asks.
    pub fn diff_fill(&self, ground: Hsla, added: bool, share: f32) -> Hsla {
        mix(ground, self.diff_tint(added), self.diff_wash(share))
    }

    /// How much of its colour the fill of a changed line of the Peek and of the Changes panel holds, at rest and under the pointer. In a dark look it is Cursor's own 7.8 per cent and its double. In a light
    /// look the same share of a middle tone is less far from a white ground than it is from a dark one (6.6 against 8.2 in the distance of CIE L*a*b*), and Cursor's value for a light look is not in what was
    /// read, so a light look holds the share that is as far from its ground as the dark one is (9.7 and 19.4 per cent).
    pub fn line_wash(&self) -> (f32, f32) {
        match self.appearance {
            Appearance::Dark => (0.078, 0.156),
            Appearance::Light => (0.097, 0.194),
        }
    }

    /// How much of its colour the fill behind a changed line holds, where the place has always held `share` of it: the same share until the setting has chosen a heavier fill.
    pub fn diff_wash(&self, share: f32) -> f32 {
        match self.diff {
            Some(inks) => (share * inks.wash).min(MOST_SHARE),
            None => share,
        }
    }

    /// Every surface a change is drawn on: the ones the words of the window are read on, with the most that an ink is asked on each (`asked`). On the Glass each is read over a typical desktop, where
    /// all is asked, and over the worst one, where a mark's 3 to 1 is the most; elsewhere the ones that are pointed at, picked or pressed have `LIT_MOST`.
    pub(super) fn changes_stand_on(&self) -> Vec<Stand> {
        if self.glass {
            let worst = if self.appearance == Appearance::Dark { white() } else { black() };
            let read_over = |desktop: Hsla, most: f32| self.glass_surfaces(self.held_desktop(desktop)).into_iter().map(move |surface| (surface, most));
            return read_over(typical_desktop(), f32::MAX).chain(read_over(worst, QUIET_WORST_LEAST)).collect();
        }
        let (held, pressed) = self.words_stand_on();
        let lit = self.lit_surfaces();
        held.into_iter().chain(pressed).map(|surface| (surface, if lit.contains(&surface) { LIT_MOST } else { f32::MAX })).collect()
    }

    /// The surfaces of a look that are pointed at, picked or pressed, as `ink_surfaces` has them: the two pills laid on the ground, and for each tone its fill when it is pointed at, when it is picked and
    /// when it is pressed.
    fn lit_surfaces(&self) -> Vec<Hsla> {
        use crate::design::{self, Tone};
        let ground = to_hsla(self.term.bg);
        let mut lit = vec![over(self.pill_active, ground), over(self.pill_hover, ground)];
        for tone in [Tone::Ground, Tone::Raised, Tone::Sunken, Tone::Floating, Tone::Card] {
            lit.extend([design::hover(self, tone), design::selected(self, tone), design::pressed(self, tone)]);
        }
        lit
    }

    /// `ink` as a solid colour, moved towards the end of the scale that the surfaces are far from, no further than it takes to read `least` to 1 where that is asked of it (`asked`) on each of them. Where not
    /// even that end reads so on every surface (a look that is neither dark nor light), it is the end itself, as `readable_on` has it.
    fn held_on(ink: Hsla, surfaces: &[Stand], least: f32) -> Hsla {
        let towards = pole_of(&grounds(surfaces));
        let solid = Hsla { a: 1.0, ..ink };
        (0..=25).map(|step| mix(solid, towards, step as f32 * 0.04)).find(|moved| surfaces.iter().all(|stand| contrast(*moved, stand.0) >= asked(least, *stand))).unwrap_or(towards)
    }

    /// The blue and the orange of `colour_blind`: the pair that is told apart by the eye of a person who does not see red or green, in the shade of the look (the lighter pair on a dark one).
    fn blind(self) -> Theme {
        let dark = self.appearance == Appearance::Dark;
        let (add, del): (Hsla, Hsla) = if dark { (rgb(0x56b4e9).into(), rgb(0xe69f00).into()) } else { (rgb(0x0072b2).into(), rgb(0xd55e00).into()) };
        let surfaces = self.changes_stand_on();
        let (add, del) = (Self::held_on(add, &surfaces, BLIND_LEAST), Self::held_on(del, &surfaces, BLIND_LEAST));
        Theme { diff: kept(DiffInks { add, del, wash: 1.0 }), ..self }
    }

    /// The marks of the look taken part of the way to the end of the scale that is far from what is behind them and then as far as `HIGH_LEAST` asks (as little less as keeps them two colours, see `high_pair`),
    /// and the fill behind a changed line made as heavy as the words of the line allow (at most `HIGH_WASH` times).
    fn high(self) -> Theme {
        let surfaces = self.changes_stand_on();
        let Some((add, del)) = self.high_pair(&surfaces) else {
            return Theme { diff: None, ..self };
        };
        // The heaviest fill, of the tenths from `HIGH_WASH` down to 1, that the words of the line still read on: the line's own share of either colour over every surface.
        let words = Hsla { a: 1.0, ..self.text };
        let wash = (10..=(HIGH_WASH * 10.0) as u32)
            .rev()
            .map(|tenth| tenth as f32 / 10.0)
            .find(|wash| {
                surfaces.iter().all(|stand| [add, del].into_iter().all(|ink| contrast(words, mix(stand.0, ink, (LINE_SHARE * wash).min(MOST_SHARE))) >= asked(WORDS_ON_FILL_LEAST, *stand)))
            })
            .unwrap_or(1.0);
        Theme { diff: kept(DiffInks { add, del, wash }), ..self }
    }

    /// The marks of the look at `high_contrast` when `least` is what each must read on every surface: the look's `ok` and `danger`, taken part of the way to the end of the scale that is far from the
    /// surfaces and then as far as `least` asks.
    pub(super) fn high_marks(&self, surfaces: &[Stand], least: f32) -> (Hsla, Hsla) {
        let towards = pole_of(&grounds(surfaces));
        (Self::held_on(mix(self.ok, towards, HIGH_MIX), surfaces, least), Self::held_on(mix(self.danger, towards, HIGH_MIX), surfaces, least))
    }

    /// The pair that `high_contrast` draws with: the marks at `HIGH_LEAST`, and, where they are not `APART` (a look of the middle, a pink ground or a grey one, has no ink that reads so on every
    /// surface but the end of the scale itself, and both marks are taken there, to one colour), at half a point less each time down to `BLIND_LEAST`, the most that words are asked. None where they
    /// are one colour at that too: such a look keeps the marks it has, as `higher` leaves a look of the middle as it was.
    pub(super) fn high_pair(&self, surfaces: &[Stand]) -> Option<(Hsla, Hsla)> {
        let mut least = HIGH_LEAST;
        loop {
            let (add, del) = self.high_marks(surfaces, least);
            if lab_apart(add, del) >= APART {
                return Some((add, del));
            }
            if least <= BLIND_LEAST {
                return None;
            }
            least = (least - 0.5).max(BLIND_LEAST);
        }
    }
}

/// How far apart two colours look: the distance between them in CIELAB, the unit that `lch_of` measures in (the alpha is not read).
pub(super) fn lab_apart(one: Hsla, other: Hsla) -> f32 {
    let lab = |colour: Hsla| {
        let (lightness, chroma, hue) = lch_of(colour);
        (lightness, chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin())
    };
    let (one, other) = (lab(one), lab(other));
    ((one.0 - other.0).powi(2) + (one.1 - other.1).powi(2) + (one.2 - other.2).powi(2)).sqrt()
}

/// How light the colour of a fill behind a changed line is in a light look (CIELAB L*): a middle tone, so that a share of it laid on a pale ground keeps the ground's lightness and takes the hue. At 62 a red can
/// still have the whole `TINT_CHROMA` (at 66 it came to 59 and the removed row had a third less chroma than the added one).
pub const TINT_LIGHTNESS: f32 = 62.0;

/// How much chroma (CIELAB C*) it has, where the screen can show it: a red cannot have this much at this lightness, and has what it can, so the added and the removed rows come out as far
/// apart as the screen allows and not as far as a number says.
pub const TINT_CHROMA: f32 = 70.0;

/// How little chroma (CIELAB C*) a colour has before it is a grey: no hue to take a tint from.
const LOST_HUE: f32 = 4.0;

/// The green and the red of a change as the family itself has them, the colours that `Theme::derive` begins from before a ground moves them, for a fill whose mark has no hue left to give (`diff_tint`).
fn own_change(family: Appearance, added: bool) -> Hsla {
    match (family, added) {
        (Appearance::Dark, true) => rgb(0x62d08c).into(),
        (Appearance::Dark, false) => rgb(0xff6b63).into(),
        (Appearance::Light, true) => rgb(0x1a7a42).into(),
        (Appearance::Light, false) => rgb(0xe5352b).into(),
    }
}

/// The hue of `ink` at `TINT_LIGHTNESS` and `TINT_CHROMA`: the colour that the fill behind a changed line of a light look is made of. A mark with no hue (a grey one) is its own tint.
fn middle_tone_of(ink: Hsla) -> Hsla {
    let (_, chroma, hue) = lch_of(ink);
    if chroma < LOST_HUE {
        return ink;
    }
    Hsla { a: ink.a, ..from_lch(TINT_LIGHTNESS, TINT_CHROMA, hue) }
}

/// The lightness, the chroma and the hue (in degrees) of a colour in CIELAB under the D65 white, which is what the numbers of a look are measured in (a picture's L* and C*): the alpha is not read.
pub(super) fn lch_of(colour: Hsla) -> (f32, f32, f32) {
    let rgb = colour.to_rgb();
    let linear = |value: f32| if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (linear(rgb.r), linear(rgb.g), linear(rgb.b));
    let x = (0.412456 * r + 0.357576 * g + 0.180438 * b) / 0.95047;
    let y = 0.212673 * r + 0.715152 * g + 0.072175 * b;
    let z = (0.019334 * r + 0.119192 * g + 0.950304 * b) / 1.08883;
    let f = |t: f32| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    let (a, b) = (500.0 * (fx - fy), 200.0 * (fy - fz));
    (116.0 * fy - 16.0, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// The solid colour of lightness `l` and hue `hue` with as much chroma as the screen can show, up to `chroma` (the inverse of `lch_of`): chroma is taken off one step at a time until the three
/// channels fit, so that the lightness and the hue are what was asked and only the chroma gives way.
pub(super) fn from_lch(l: f32, chroma: f32, hue: f32) -> Hsla {
    let inverse = |t: f32| if t * t * t > 216.0 / 24389.0 { t * t * t } else { (116.0 * t - 16.0) / (24389.0 / 27.0) };
    let encode = |value: f32| if value <= 0.0031308 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
    let channels = |chroma: f32| {
        let (a, b) = (chroma * hue.to_radians().cos(), chroma * hue.to_radians().sin());
        let fy = (l + 16.0) / 116.0;
        let (x, y, z) = (0.95047 * inverse(fy + a / 500.0), inverse(fy), 1.08883 * inverse(fy - b / 200.0));
        [3.24045 * x - 1.53714 * y - 0.498531 * z, -0.969266 * x + 1.87601 * y + 0.041556 * z, 0.055643 * x - 0.204026 * y + 1.05723 * z]
    };
    let fits = |linear: [f32; 3]| linear.iter().all(|value| (-0.0005..=1.0005).contains(value));
    let mut chroma = chroma.max(0.0);
    while chroma > 0.0 && !fits(channels(chroma)) {
        chroma -= 1.0;
    }
    let [r, g, b] = channels(chroma.max(0.0)).map(|value| encode(value.clamp(0.0, 1.0)));
    gpui_kit::Rgba { r, g, b, a: 1.0 }.into()
}
