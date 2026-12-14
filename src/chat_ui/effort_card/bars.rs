//! The bars that the chip of the model wears for how much the model thinks, where it used to say a word.
//!
//! A word after the name (`Xhigh`) is the widest thing in the chip after the name itself and means little until it is read: is `Xhigh` a lot? Bars that rise, lit up to the level in use, say it at a
//! glance and take a third of the room. They are the track of the menu's strip (`stops`) in miniature: the same levels, in the agent's own order, one bar for each that is a point of the scale (three to
//! five of them: a longer scale shares its bars), and `Off` is the scale with none lit. Nothing is made up. Where the levels make no track (two of them, more than eight, words that have no order) or the
//! level is a switch (`Thinking on`), the chip keeps the agent's word, and where the agent is at its own default it says nothing, as it always did. The word is in the tip of the chip, and in the menu.
//!
//! The bars are the quiet ink of the chip while the level is where the agent usually works, and the ink of the name when the person has moved it away from there (`Bars::away`): the agent's own default,
//! or the level that it recommends where it says one (`Stops::default`). An agent that names no level of its own has none to be away from, so its bars are always quiet.
//!
//! The level is told by the height of the bars as well as by their ink: the lit ones rise up the scale and the others stand as low stubs, so that how many of them stand up is the level, and `high` is
//! told from `xhigh` by one bar that stands or does not, in the quiet ink as in the loud one (`heights`).

use super::stops::Stops;
use crate::chat_options::ModelControl;
use crate::chat_ui::cards::level_words;
use crate::design::{Form, Shaped};
use gpui_kit::{Div, Hsla, ParentElement, Styled, div, px};

/// The fewest bars of a chip and the most: a scale of three levels has three, one of four has four and one of five has five; a longer scale shares the five among its levels.
pub const LEAST_BARS: usize = 3;
pub const MOST_BARS: usize = 5;

/// How the chip says how much the model thinks, as bars: how many there are, how many of them are lit from the left, and whether the level is away from where the agent usually works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bars {
    pub of: usize,
    pub lit: usize,
    pub away: bool,
}

/// The bars for the level that this control is at, or none where the chip does not say its level in bars: it says none at all (`level_words`), or the levels make no track, or the level is
/// the agent's own choice (no point of the scale) or the scale has fewer than two points, and the chip keeps the word.
pub fn bars_of(control: &ModelControl) -> Option<Bars> {
    level_words(control)?;
    let stops = Stops::of(control)?;
    if stops.stops.get(stops.current)?.own {
        return None;
    }
    // The points of the scale: what is neither the agent's own choice nor the one that turns thinking off (it is the scale with nothing lit).
    let points: Vec<usize> = (0..stops.len()).filter(|&at| !stops.stops[at].own && !stops.stops[at].is_off()).collect();
    if points.len() < 2 {
        return None;
    }
    let of = points.len().clamp(LEAST_BARS, MOST_BARS);
    let lit = match points.iter().position(|&at| at == stops.current) {
        Some(place) => 1 + (place as f32 * (of - 1) as f32 / (points.len() - 1) as f32).round() as usize,
        // `Off`: no bar is lit.
        None => 0,
    };
    let away = stops.default.is_some_and(|usual| usual != stops.current);
    Some(Bars { of, lit, away })
}

/// What the chip says of how much the model thinks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sign {
    /// The agent says no level.
    Nothing,
    /// The agent's word for it, where its levels make no track to light bars on.
    Word(String),
    Bars(Bars),
}

/// How the chip says the level of this control.
pub fn sign_of(control: &ModelControl) -> Sign {
    let Some(word) = level_words(control) else { return Sign::Nothing };
    bars_of(control).map_or(Sign::Word(word), Sign::Bars)
}

/// How wide a bar is and how far apart they stand, in points.
const WIDE: f32 = 3.0;
const APART: f32 = 2.0;
/// How tall the bars that are lit are, from the first to the last of the scale: the last reaches a little over a capital of the chip's words (`META`).
const LIT_LOWEST: f32 = 5.0;
const TALLEST: f32 = 10.0;
/// How tall a bar that is not lit is: a stub, lower than the first that is lit.
const STUB: f32 = 3.0;
const _: () = assert!(STUB < LIT_LOWEST && LIT_LOWEST < TALLEST, "a stub is lower than every bar that is lit, and the lit ones rise");
/// How far under the middle of the chip the feet of the bars stand: the baseline of the words, which is a little under the middle of their x-height (`field::lifted` puts that on the axis).
const FOOT_UNDER_AXIS: f32 = 3.0;
/// The room under the feet that puts them there where the box is centred on the axis: its middle is `BELOW / 2` under the middle of the bars.
const BELOW: f32 = TALLEST - 2.0 * FOOT_UNDER_AXIS;
const _: () = assert!(BELOW >= 0.0, "the feet are no further under the axis than half the tallest bar");
/// How much of the ink the bars that are not lit keep: enough to see how many there are, and less than the lit ones by a clear step.
const UNLIT: f32 = 0.4;

/// How tall each bar stands, from the left: the lit ones rise along the whole scale (so that the same place on the chip is the same level wherever the chip is), and the ones that are not lit are
/// stubs. How many of them stand up is the level, whatever ink the chip has in a theme that keeps its quiet words close to its background.
pub fn heights(bars: Bars) -> Vec<f32> {
    (0..bars.of)
        .map(|at| if at < bars.lit { LIT_LOWEST + (TALLEST - LIT_LOWEST) * at as f32 / (bars.of - 1).max(1) as f32 } else { STUB })
        .collect()
}

/// The bars, drawn in `ink` (the lit ones) and a fainter step of it (the others). They stand on one line with the words of the chip, their feet on its baseline.
pub fn element(bars: Bars, ink: Hsla) -> Div {
    let mut row = div().flex().flex_row().flex_none().items_end().gap(px(APART)).h(px(TALLEST + BELOW)).pb(px(BELOW));
    for (at, tall) in heights(bars).into_iter().enumerate() {
        let colour = if at < bars.lit { ink } else { ink.opacity(UNLIT) };
        row = row.child(div().w(px(WIDE)).h(px(tall)).flex_none().shaped(Form::Round).bg(colour));
    }
    row
}
