//! The effort card (`design16_effort_slider`, the owner's words of 2026-10-24 23:30, "хочу такое сделать. можно для разного агента по своему"):
//! the control beside the lit `Effort` row of the model's menu, a track with a stop for each level the agent has and a handle, which at the top
//! stop plays a small show of the agent's own look. One engine serves all nine agents; what differs between them is a row of their card
//! (`vendors::effort_look`: the word of the top stop, a palette for Dark and for Light, the kind of show, the shape of the handle).
//!
//! The slices: `stops` (which agents' levels get a card, in the agent's own order, and which stop is its own default), `engine` (the show as
//! arithmetic: a seed and a time in, the lights of the cells out), `colours` (every colour of the card from the theme and the look), `paint`
//! (the one canvas of the track), `rhythm` (when a frame is asked for), `arrival` (what the track does as the handle comes to the top stop and
//! leaves it: the sweep that brings the grid in and takes it out, the burst, the ring and the sparks), `place` (where it stands sideways: inside the
//! pane at any width) and
//! `card` (the view that holds them and the keys, the hand and the choice). The card replaces the list only where the agent's levels have an
//! order (`takes_a_card`); every other list keeps its rows.

mod arrival;
mod card;
mod colours;
mod engine;
mod paint;
mod place;
mod rhythm;
mod stops;

pub(super) use card::{CardEvent, EffortCard};
pub(super) use paint::CARD_W;
pub(super) use place::{FIELD_INSET, left_edge};
#[cfg(test)]
pub(super) use arrival::{LONGEST as ARRIVAL_LONGEST, SWEEP_IN, SWEEP_OUT};
#[cfg(test)]
pub(super) use paint::{CARD_PAD, HANDLE, drawn, x_of};
#[cfg(test)]
pub(super) use rhythm::frames_asked;
pub(super) use stops::takes_a_card;

#[cfg(test)]
mod tests;
