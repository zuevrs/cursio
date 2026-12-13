//! The effort card (`design16_effort_slider`, the owner's words of 2026-10-24 23:30, "хочу такое сделать. можно для разного агента по своему"):
//! the control for how much an agent thinks, a track with a stop for each level the agent has and a handle, which at the top stop plays a small
//! show of the agent's own look. It stood in a card beside the lit `Effort` row of the model's menu; since `build43_effort_in_menu` (the owner's
//! "Перенести внутрь меню") it is a block of the menu's own panel, under the rows (`model_menu`), and the name of the card stays for its body.
//! One engine serves every agent; what differs between them is a row of their card (`vendors::effort_look`: the word of the top stop, a
//! palette for Dark and for Light, the kind of show, the shape of the handle).
//!
//! The slices: `stops` (which agents' levels get the slider, in the agent's own order, and which stop is its own default), `engine` (the show as
//! arithmetic: a seed and a time in, the lights of the cells out), `glyph_fill` (the fill as a field of small characters that thicken towards the handle, and
//! the wave of characters that a change of level plays: the same arithmetic, a fill and a seed in, a grid of characters out; `design49_effort_ascii_track`),
//! `colours` (every colour of the card from the theme and the look), `paint`
//! (the one canvas of the track), `rhythm` (when a frame is asked for), `arrival` (what the track does as the handle comes to the top stop and
//! leaves it: the sweep that brings the grid in and takes it out, the heat and the ring), `sparkles` (the little icons and the dotted rays that a landing throws and the trickle that goes on), `signatures` (the small things that each kind of show throws of its own) and `card` (the view that holds them and the
//! keys, the hand and the choice). The slider replaces the row and its list only where the agent's levels have an order (`takes_a_card`); every
//! other list keeps its rows.

mod arrival;
mod bars;
mod card;
mod colours;
mod drag;
mod engine;
mod glyph_fill;
mod life;
mod name;
mod paint;
mod rays;
mod rhythm;
mod signatures;
mod sparkles;
mod sprite;
mod stops;

pub(super) use bars::{Sign, element as bars_element, sign_of};
pub(super) use card::{Aim, CardEvent, EffortCard, STRIP_BLOCK};
pub(super) use paint::CARD_W;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use arrival::{LONGEST as ARRIVAL_LONGEST, SWEEP_IN, SWEEP_OUT};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use card::{STRIP_PAD, look_of};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use colours::colours;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use engine::columns_for;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use sprite::cell_pixels;
#[cfg(test)]
pub(super) use stops::Stops;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use paint::{CARD_PAD, GLYPH_PITCH, HANDLE, PITCH, drawn, field_cols, field_drawn, x_of};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use glyph_fill::{DURATION as WAVE_DURATION, weight_of};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use rhythm::frames_asked;
pub(super) use stops::takes_a_card;

#[cfg(test)]
mod tests;
