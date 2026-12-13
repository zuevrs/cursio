//! The bars that the chip of the model wears for how much the model thinks, where it used to say a word.
//!
//! A word after the name (`Xhigh`) is the widest thing in the chip after the name itself and means little until it is read: is `Xhigh` a lot? Bars that rise, lit up to the level in use, say it at a
//! glance and take a third of the room. They are the track of the menu's strip (`stops`) in miniature: the same levels, in the agent's own order, one bar for each that is a point of the scale (three to
//! five of them: a longer scale shares its bars), and `Off` is the scale with none lit. Nothing is made up. Where the levels make no track (two of them, more than eight, words that have no order) or the
//! level is a switch (`Thinking on`), the chip keeps the agent's word, and where the agent is at its own default it says nothing, as it always did. The word is in the tip of the chip, and in the menu.
//!
//! The bars are the quiet ink of the chip while the level is where the agent usually works, and the ink of the name when the person has moved it away from there (`Bars::away`): the agent's own default,
//! or the level that it recommends where it says one (`Stops::default`). An agent that names no level of its own has none to be away from, so its bars are always quiet.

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
const WIDE: f32 = 2.0;
const APART: f32 = 2.0;
/// How tall the shortest bar is and the tallest, which reaches as high as a capital of the chip's words (`META`).
const SHORTEST: f32 = 3.0;
const TALLEST: f32 = 8.0;
/// How far under the middle of the chip the feet of the bars stand: the baseline of the words, which is a little under the middle of their x-height (`field::lifted` puts that on the axis).
const FOOT_UNDER_AXIS: f32 = 3.0;
/// The room under the feet that puts them there where the box is centred on the axis: its middle is `BELOW / 2` under the middle of the bars.
const BELOW: f32 = TALLEST - 2.0 * FOOT_UNDER_AXIS;
const _: () = assert!(BELOW >= 0.0, "the feet are no further under the axis than half the tallest bar");
/// How much of the ink the bars that are not lit keep: enough to see how many there are, and less than the lit ones by a clear step.
const UNLIT: f32 = 0.4;

/// The bars, drawn in `ink` (the lit ones) and a fainter step of it (the others). They stand on one line with the words of the chip, their feet on its baseline.
pub fn element(bars: Bars, ink: Hsla) -> Div {
    let mut row = div().flex().flex_row().flex_none().items_end().gap(px(APART)).h(px(TALLEST + BELOW)).pb(px(BELOW));
    for at in 0..bars.of {
        let tall = SHORTEST + (TALLEST - SHORTEST) * at as f32 / (bars.of - 1).max(1) as f32;
        let colour = if at < bars.lit { ink } else { ink.opacity(UNLIT) };
        row = row.child(div().w(px(WIDE)).h(px(tall)).flex_none().shaped(Form::Round).bg(colour));
    }
    row
}
