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
//! as far as 7 to 1 asks, and lays a heavier fill under a changed line as long as the words of the line still read on it.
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

/// The pair of colours `inks`, kept for as long as the program runs, and the one kept before where there is one that is the same. A theme holds its pair by this reference (8 bytes) and not by the
/// colours (40), for a theme is copied into every row that a list draws and a menu of two thousand models is two thousand of them. A pair is made when a window is dressed, which is a person's choice
/// of a look or of a setting, so there are few of them.
fn kept(inks: DiffInks) -> &'static DiffInks {
    static KEPT: std::sync::Mutex<Vec<&'static DiffInks>> = std::sync::Mutex::new(Vec::new());
    let mut all = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(same) = all.iter().copied().find(|same| **same == inks) {
        return same;
    }
    let made: &'static DiffInks = Box::leak(Box::new(inks));
    all.push(made);
    made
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

    /// The colour of a line that was added: the mark of a state that is fine (`ok`) until the setting has chosen another.
    pub fn diff_add(&self) -> Hsla {
        self.diff.map_or(self.ok, |inks| inks.add)
    }

    /// The colour of a line that was taken away: the mark of a state that is wrong (`danger`) until the setting has chosen another.
    pub fn diff_del(&self) -> Hsla {
        self.diff.map_or(self.danger, |inks| inks.del)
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
        Theme { diff: Some(kept(DiffInks { add, del, wash: 1.0 })), ..self }
    }

    /// The marks of the look taken part of the way to the end of the scale that is far from what is behind them and then as far as `HIGH_LEAST` asks, and the fill behind a changed line made
    /// as heavy as the words of the line allow (at most `HIGH_WASH` times).
    fn high(self) -> Theme {
        let surfaces = self.changes_stand_on();
        let towards = pole_of(&grounds(&surfaces));
        let (add, del) = (Self::held_on(mix(self.ok, towards, HIGH_MIX), &surfaces, HIGH_LEAST), Self::held_on(mix(self.danger, towards, HIGH_MIX), &surfaces, HIGH_LEAST));
        // The heaviest fill, of the tenths from `HIGH_WASH` down to 1, that the words of the line still read on: the line's own share of either colour over every surface.
        let words = Hsla { a: 1.0, ..self.text };
        let wash = (10..=(HIGH_WASH * 10.0) as u32)
            .rev()
            .map(|tenth| tenth as f32 / 10.0)
            .find(|wash| {
                surfaces.iter().all(|stand| [add, del].into_iter().all(|ink| contrast(words, mix(stand.0, ink, (LINE_SHARE * wash).min(MOST_SHARE))) >= asked(WORDS_ON_FILL_LEAST, *stand)))
            })
            .unwrap_or(1.0);
        Theme { diff: Some(kept(DiffInks { add, del, wash })), ..self }
    }
}
