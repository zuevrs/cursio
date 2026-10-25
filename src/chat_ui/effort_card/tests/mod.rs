//! Tests of the effort card, by topic, one file for each so that a worker who adds to one never collides with another: `stops` (which agents
//! get a card, in what order, with which default), `geometry` (where the zones, the stops and the handle stand, and what a drag gives) and
//! `place` (where the card stands sideways, inside the pane at every width).

mod geometry;
mod place;
mod stops;
