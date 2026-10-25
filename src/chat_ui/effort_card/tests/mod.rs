//! Tests of the effort card, by topic, one file for each so that a worker who adds to one never collides with another: `stops` (which agents
//! get a card, in what order, with which default), `geometry` (where the zones, the stops and the handle stand, and what a drag gives),
//! `place` (where the card stands sideways, inside the pane at every width) and `engine_time` (the show between two ticks: continuous, bounded,
//! pure).

mod engine_time;
mod geometry;
mod place;
mod stops;
