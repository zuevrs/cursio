//! The name of the lit level in the head of the block, as the post's video draws it (`build64_effort_show_details`, s3): when the name changes the old
//! word goes out into a blur and the new one comes out of one, in about a fifth of a second, and Claude Code's top word, `Ultrathink`, is a rainbow whose
//! colours run along its letters and turn.
//!
//! THE BLUR. The window has no blur for text (a shadow is blurred, a glyph is not), so a blur here is the word drawn again at a few offsets round its
//! place, each copy faint: where the copies overlap, in the body of a stroke, the word is whole, and where they do not, at its edges, it is soft. The
//! sum of the copies is the word blurred by a bell of the sigma that the curves below say, sampled at thirteen points (one at the middle and two rings
//! of six): that is what `copies` gives, and `coming` and `going` say how wide and how faint. The numbers are the video's (`measure.md`: its words blur
//! from a sigma of 2.5 points to none in 0.15 s while they rise from 0.6 to 0.97 of their strength).
//!
//! THE RAINBOW. The hue of a letter is its place in the word times a step, plus the time times a speed, so that the colours run along the word and
//! turn through it (43 degrees a letter and 105 a second in the video, which is a turn in 3.4 s); the colour of a letter is taken by `theme::readable`
//! to 4.5 : 1 on the card, so that the word is read on every scheme as any word of the card is.

use super::colours::WORDS;
use crate::theme;
use gpui_kit::{Div, HighlightStyle, Hsla, ParentElement, SharedString, Styled, StyledText, div, hsla, px};
use std::f32::consts::TAU;
use unicode_segmentation::UnicodeSegmentation;

/// How wide the widest blur is, as the sigma of its bell in points.
pub const SIGMA_MOST: f32 = 2.5;
/// How long the new word takes to come out of its blur to a sharp word, and the old one to go into one, in seconds.
pub const COMES: f32 = 0.17;
pub const GOES: f32 = 0.07;
/// How faint the new word is at first, and how long it takes to come to its whole strength, in seconds.
pub const ALPHA_FROM: f32 = 0.6;
pub const ALPHA_IN: f32 = 0.22;
/// How long a change of name lasts, the longest of its parts.
pub const TAKES: f32 = ALPHA_IN;

/// How blurred a word is (the sigma of the bell, in points) and how strong it is, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blur {
    pub sigma: f32,
    pub alpha: f32,
}

fn smooth(x: f32) -> f32 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// How near to a stop the handle has to be, as a share of the way between two stops, for the name to be the stop's: the name is of the stop that the
/// handle has come to (`build73_effort_signatures`, t3: in the video's drag the new word is at its widest blur 17 ms after the handle lands).
pub const NEAR: f32 = 0.2;

/// Whether the handle, `place` along the track, has come to the stop at `stop` (the stops are `spacing` apart).
pub fn comes_to(place: f32, stop: f32, spacing: f32) -> bool {
    (place - stop).abs() <= NEAR * spacing.abs()
}

/// The blur of the new word by the seconds since the name changed, as the video's frames give it (measure.tsv, "label blur": 2.5 pt, 1.5, 1.0,
/// 0.37 and 0.12 at 0, 33, 67, 100 and 133 ms), joined by straight lines and gone at `COMES`: a curve of one power was too slow at the end.
const SHARPENS: [(f32, f32); 6] = [(0.0, SIGMA_MOST), (0.033, 1.5), (0.067, 1.0), (0.100, 0.37), (0.133, 0.12), (COMES, 0.0)];

fn sigma_at(age: f32) -> f32 {
    for pair in SHARPENS.windows(2) {
        let ((from_t, from_s), (to_t, to_s)) = (pair[0], pair[1]);
        if age <= to_t {
            return from_s + (to_s - from_s) * ((age - from_t) / (to_t - from_t)).clamp(0.0, 1.0);
        }
    }
    0.0
}

/// The new word, `age` seconds after the name changed: the widest blur at once, sharp at `COMES`, whole at `ALPHA_IN`.
pub fn coming(age: f32) -> Blur {
    Blur { sigma: sigma_at(age), alpha: ALPHA_FROM + (1.0 - ALPHA_FROM) * smooth(age / ALPHA_IN) }
}

/// The old word, `age` seconds after the name changed: sharp and whole at once, into the widest blur and gone at `GOES`. None once it is gone.
pub fn going(age: f32) -> Option<Blur> {
    if age >= GOES {
        return None;
    }
    let u = smooth(age / GOES);
    Some(Blur { sigma: SIGMA_MOST * u, alpha: 1.0 - u })
}

/// The share of the light that a copy at the middle takes, the six of the inner ring together and the six of the outer ring together.
const WEIGHTS: [f32; 3] = [0.28, 0.46, 0.26];
/// How far the rings are from the middle, in sigmas.
const RINGS: [f32; 2] = [0.8, 1.8];

/// The copies of a word that make a blur of `sigma` points: how far right and down of its place each stands, and its share of the light (the shares
/// sum to 1). Under half a tenth of a point the word is sharp and is one copy.
pub fn copies(sigma: f32) -> Vec<(f32, f32, f32)> {
    if sigma < 0.1 {
        return vec![(0.0, 0.0, 1.0)];
    }
    let mut all = vec![(0.0, 0.0, WEIGHTS[0])];
    for (ring, (&reach, &share)) in RINGS.iter().zip(&WEIGHTS[1..]).enumerate() {
        for k in 0..6 {
            let angle = TAU * (k as f32 / 6.0 + 0.0833 * (1 + 2 * ring) as f32);
            all.push((reach * sigma * angle.cos(), reach * sigma * angle.sin(), share / 6.0));
        }
    }
    all
}

/// The alpha of one copy that has `share` of the light, so that all of them laid over each other where they overlap give `alpha` of the word:
/// `1 - (1 - a)^share` for each, which multiplies back to `1 - (1 - a)` when the copies lie on each other.
pub fn copy_alpha(alpha: f32, share: f32) -> f32 {
    1.0 - (1.0 - 0.97 * alpha.clamp(0.0, 1.0)).powf(share)
}

/// The degrees of hue from one letter of the rainbow to the next and how many the whole word turns in a second (the video's: 43 and 105).
pub const HUE_PER_LETTER: f32 = 43.0;
pub const HUE_PER_SECOND: f32 = 105.0;
/// Where the first letter starts, in degrees, at the moment the show begins: a warm one, as the video's U.
const HUE_START: f32 = 28.0;

/// The hue of the `letter`th letter at `t` seconds, 0 to 1.
pub fn rainbow_hue(letter: usize, t: f32) -> f32 {
    ((HUE_START + HUE_PER_LETTER * letter as f32 + HUE_PER_SECOND * t) / 360.0).rem_euclid(1.0)
}

/// The degrees of hue from one column of the rainbow grid to the next and how many it drifts in a second (the video's: 15.3 and -68).
pub const GRID_HUE_PER_COLUMN: f32 = 15.3;
pub const GRID_HUE_PER_SECOND: f32 = -68.0;

/// The hue of the `column`th column of the rainbow grid at `t` seconds, 0 to 1.
pub fn grid_hue(column: usize, t: f32) -> f32 {
    ((HUE_START + GRID_HUE_PER_COLUMN * column as f32 + GRID_HUE_PER_SECOND * t) / 360.0).rem_euclid(1.0)
}

/// How a name is coloured: one colour, or the rainbow of a top word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Flat(Hsla),
    /// `t` seconds of the show's clock, on a dark scheme or a light one, over `card` (the colour the word is read on).
    Rainbow { t: f32, dark: bool, card: Hsla },
}

impl Ink {
    /// The colour of the `letter`th letter.
    pub fn of(self, letter: usize) -> Hsla {
        match self {
            Ink::Flat(ink) => ink,
            Ink::Rainbow { t, dark, card } => {
                // Soft colours, as the video's: about 0.4 of the saturation of the full hue at 0.83 of the value on a dark ground; the deeper ones on a light one.
                let (saturation, lightness) = if dark { (0.50, 0.66) } else { (0.62, 0.34) };
                theme::readable(hsla(rainbow_hue(letter, t), saturation, lightness, 1.0), card, WORDS)
            }
        }
    }
}

/// One copy of the word with each of its letters (a whole grapheme cluster) in its own colour, at `alpha` of its strength.
fn word(label: &str, ink: Ink, alpha: f32) -> StyledText {
    let runs = label
        .grapheme_indices(true)
        .enumerate()
        .map(|(letter, (at, cluster))| {
            let colour = ink.of(letter);
            (at..at + cluster.len(), HighlightStyle { color: Some(Hsla { a: colour.a * alpha, ..colour }), ..Default::default() })
        })
        .collect::<Vec<_>>();
    StyledText::new(SharedString::from(label.to_string())).with_highlights(runs)
}

/// The word `label` blurred by `blur`: the copy at the middle is in the layout (so that the name has the room that the word has), the others stand over it
/// at their offsets and take none.
pub fn blurred(label: &str, ink: Ink, blur: Blur) -> Div {
    let mut holder = div().relative().flex_none().whitespace_nowrap();
    for (index, (dx, dy, share)) in copies(blur.sigma).into_iter().enumerate() {
        let text = word(label, ink, if blur.sigma < 0.1 { blur.alpha } else { copy_alpha(blur.alpha, share) });
        holder = if index == 0 { holder.child(text) } else { holder.child(div().absolute().top(px(dy)).left(px(dx)).whitespace_nowrap().child(text)) };
    }
    holder
}

/// The old word, laid over the place of the new one: it takes no room.
pub fn gone(label: &str, ink: Ink, blur: Blur) -> Div {
    let mut holder = div().absolute().top_0().left_0().whitespace_nowrap();
    for (dx, dy, share) in copies(blur.sigma) {
        let text = word(label, ink, if blur.sigma < 0.1 { blur.alpha } else { copy_alpha(blur.alpha, share) });
        holder = holder.child(div().absolute().top(px(dy)).left(px(dx)).whitespace_nowrap().child(text));
    }
    holder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_of_the_stop_that_the_handle_has_come_to_and_not_of_the_one_it_is_half_way_to() {
        // Five stops, a quarter of the track apart: the handle is within a fifth of that (5 hundredths) of the top stop, and not before.
        let spacing = 0.25;
        assert!(!comes_to(0.875, 1.0, spacing), "half way between two stops it has come to neither");
        assert!(!comes_to(0.93, 1.0, spacing), "seven hundredths short of it is still on the way");
        assert!(comes_to(0.96, 1.0, spacing) && comes_to(1.0, 1.0, spacing), "four hundredths short and on it");
        assert!(comes_to(0.71, 0.75, spacing) && !comes_to(0.65, 0.75, spacing), "the same on the way down: the stop's side does not matter");
    }

    #[test]
    fn the_new_word_comes_out_of_the_widest_blur_to_a_sharp_whole_word_in_the_videos_time() {
        let first = coming(0.0);
        assert!((first.sigma - SIGMA_MOST).abs() < 1e-6 && (first.alpha - ALPHA_FROM).abs() < 1e-6, "{first:?}");
        // measure.tsv, "label blur": 2.5 pt, 1.5, 1.0, 0.37, 0.12 at 0, 33, 67, 100, 133 ms (the video: sigma by frame).
        let at = |ms: f32| coming(ms / 1000.0).sigma;
        assert!((1.1..=1.9).contains(&at(33.0)), "{}", at(33.0));
        assert!((0.55..=1.3).contains(&at(67.0)), "{}", at(67.0));
        assert!((0.1..=0.6).contains(&at(100.0)), "{}", at(100.0));
        assert!(at(133.0) < 0.2, "{}", at(133.0));
        assert_eq!(coming(COMES).sigma, 0.0);
        assert_eq!(coming(ALPHA_IN).alpha, 1.0);
        let mut last = Blur { sigma: SIGMA_MOST + 1.0, alpha: 0.0 };
        for k in 0..=40 {
            let now = coming(k as f32 * 0.006);
            assert!(now.sigma <= last.sigma && now.alpha >= last.alpha - 1e-6, "it only sharpens and strengthens: {now:?} after {last:?}");
            assert!(now.sigma >= 0.0 && (0.0..=1.0).contains(&now.alpha), "a blur is never negative and a strength is 0 to 1: {now:?}");
            last = now;
        }
    }

    #[test]
    fn the_old_word_goes_into_the_widest_blur_and_is_gone_at_its_time() {
        assert_eq!(going(0.0), Some(Blur { sigma: 0.0, alpha: 1.0 }));
        assert!(going(GOES).is_none() && going(1.0).is_none());
        let middle = going(GOES / 2.0).unwrap();
        assert!((middle.sigma - SIGMA_MOST / 2.0).abs() < 0.05 && (middle.alpha - 0.5).abs() < 0.05, "{middle:?}");
        for k in 0..70 {
            if let Some(now) = going(k as f32 * 0.001) {
                assert!(now.sigma >= 0.0 && (0.0..=1.0).contains(&now.alpha), "{now:?}");
            }
        }
        const { assert!(TAKES <= 0.25 + 1e-6, "a name changes in a quarter of a second at the most") };
    }

    #[test]
    fn the_copies_of_a_blur_have_the_light_of_one_word_and_stand_within_two_sigmas() {
        for sigma in [0.0_f32, 0.05, 0.2, 1.0, SIGMA_MOST] {
            let all = copies(sigma);
            let light: f32 = all.iter().map(|c| c.2).sum();
            assert!((light - 1.0).abs() < 1e-5, "sigma {sigma}: the shares sum to {light}");
            assert!(all.iter().all(|&(dx, dy, _)| (dx * dx + dy * dy).sqrt() <= 1.8 * sigma + 1e-4), "sigma {sigma}");
            assert_eq!(all.len(), if sigma < 0.1 { 1 } else { 13 }, "a sharp word is one copy, a blurred one thirteen");
        }
    }

    #[test]
    fn the_copies_laid_on_each_other_give_the_strength_of_the_word_and_never_more() {
        for alpha in [0.0_f32, 0.3, 0.6, 0.97, 1.0] {
            let all = copies(2.0);
            let left: f32 = all.iter().map(|&(_, _, share)| 1.0 - copy_alpha(alpha, share)).product();
            let whole = 1.0 - left;
            assert!(whole <= 0.97 * alpha + 1e-4 && whole >= 0.97 * alpha - 1e-4, "alpha {alpha}: {whole}");
        }
    }

    #[test]
    fn the_rainbow_runs_along_the_word_and_turns_at_the_videos_pace() {
        // measure.tsv, "rainbow": 43 degrees a letter along the word and about 105 a second in time (a turn in 3.4 s).
        let step = (rainbow_hue(1, 0.0) - rainbow_hue(0, 0.0)).rem_euclid(1.0) * 360.0;
        assert!((step - HUE_PER_LETTER).abs() < 0.01, "{step}");
        let turn = (rainbow_hue(0, 1.0) - rainbow_hue(0, 0.0)).rem_euclid(1.0) * 360.0;
        assert!((turn - HUE_PER_SECOND).abs() < 0.01, "{turn}");
        let whole = 360.0 / HUE_PER_SECOND;
        assert!((3.0..=3.8).contains(&whole), "one turn takes {whole} s");
        for letter in 0..12 {
            for k in 0..40 {
                let hue = rainbow_hue(letter, k as f32 * 0.37);
                assert!((0.0..1.0).contains(&hue), "{hue}");
            }
        }
    }

    #[test]
    fn every_letter_of_the_rainbow_reads_on_the_card_in_both_looks() {
        for (dark, card) in [(true, hsla(0.62, 0.10, 0.12, 1.0)), (false, hsla(0.62, 0.10, 0.97, 1.0))] {
            for letter in 0..10 {
                for k in 0..36 {
                    let ink = Ink::Rainbow { t: k as f32 * 0.1, dark, card }.of(letter);
                    let seen = theme::contrast(ink, card);
                    assert!(seen >= WORDS - 0.05, "dark {dark}: letter {letter} at {} s reads {seen:.2} : 1", k as f32 * 0.1);
                }
            }
        }
    }
}
