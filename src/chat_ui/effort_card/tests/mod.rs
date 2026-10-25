//! Tests of the effort card, by topic, one file for each so that a worker who adds to one never collides with another: `stops` (which agents
//! get a card, in what order, with which default), `geometry` (where the zones, the stops and the handle stand, and what a drag gives),
//! `place` (where the card stands sideways, inside the pane at every width), `engine_time` (the show in time: pure, continuous, bounded, and
//! each figure its own) and `palette` (the colours of a cell of the show on every scheme and for every look).

mod engine_time;
mod geometry;
mod palette;
mod place;
mod stops;
