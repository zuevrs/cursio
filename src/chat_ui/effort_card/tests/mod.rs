//! Tests of the effort card, by topic, one file for each so that whoever adds to one never collides with another: `stops` (which agents get a card, in what order, with which
//! default), `strength` (how strong each level is, and which stop turns thinking off, whatever the number of levels), `geometry` (where the zones, the stops and the handle
//! stand, and what a drag gives), `engine_time` (the show in time: pure, continuous, bounded, and each figure its own), `names` (the name of the lit level, cut whole),
//! `figures` (what a figure of the show does in time), `sprite` (Claude's creature: its cells on the device's pixels and the smear), `mark_stretch` (the agent's mark is asked
//! of the window at one size and stretched on the way to the screen), `real_levels` (the file of the levels that each agent says today, which the golden scenes' stand-ins
//! must give: equal to the fixtures of `stops`), `backwards_levels`, `real_shapes`, `bars` and `courier` (the show of Hermes Agent: a function of the seed and the time, on
//! the track at every width, and a picture at the still moment).

mod backwards_levels;
mod engine_time;
mod figures;
mod geometry;
mod mark_stretch;
mod names;
mod sprite;
mod stops;
mod strength;
mod real_levels;
mod real_shapes;
mod courier;
mod bars;
