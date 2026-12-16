//! The effort card (`design16_effort_slider`, the owner's words of 2026-10-24 23:30, "хочу такое сделать. можно для разного агента по своему"):
//! the control for how much an agent thinks, a track with a stop for each level the agent has and a handle; the cells of the track play a small
//! show of the agent's own look at every level that is on, the faster and the brighter the higher the level, and the stop that turns thinking off is a still
//! rail. It stood in a card beside the lit `Effort` row of the model's menu; since `build43_effort_in_menu` (the owner's
//! "Перенести внутрь меню") it is a block of the menu's own panel, under the rows (`model_menu`), and the name of the card stays for its body.
//! One engine serves every agent; what differs between them is a row of their card (`vendors::effort_look`: the word of the top stop, the kind of show, the shape of the
//! handle). The colour is one steel-blue accent of the theme for every agent.
//!
//! The slices: `stops` (which agents' levels get the slider, in the agent's own order, which stop is its own default, which stop turns thinking off and how strong each
//! level is), `engine` (the show as arithmetic: a seed and a time in, the lights of the cells out), `colours` (every colour of the card from the theme),
//! `paint` (the one canvas of the track: the rail, the cells, the stops, the handle), `rhythm` (when a frame is asked for and which moment of the show is drawn), `drag` (the
//! handle under a hand: its trail, its press and its light), `name` (the name of the lit level coming out of its blur), `sprite` and `life` (the creatures of two agents' shows
//! and handles), `bars` (the sign of a level that is not a slider) and `card` (the view that holds them and the keys, the hand and the choice). The slider replaces the
//! row and its list only where the agent's levels have an order (`takes_a_card`); every other list keeps its rows.

mod bars;
mod card;
mod colours;
mod drag;
mod engine;
mod life;
mod name;
mod paint;
mod rhythm;
mod sprite;
mod stops;

pub(super) use bars::{Sign, element as bars_element, sign_of};
pub(super) use card::{Aim, CardEvent, EffortCard, STRIP_BLOCK};
pub(super) use paint::CARD_W;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use card::{STRIP_PAD, look_of};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use colours::colours;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use sprite::cell_pixels;
#[cfg(test)]
pub(super) use stops::Stops;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use paint::{CARD_PAD, Drawn, HANDLE, PITCH, drawn, x_of};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use engine::STILL_T;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use rhythm::frames_asked;
pub(super) use stops::takes_a_card;

#[cfg(test)]
mod tests;
