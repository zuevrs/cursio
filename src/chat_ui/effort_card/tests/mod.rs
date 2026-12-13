//! Tests of the effort card, by topic, one file for each so that whoever adds to one never collides with another: `stops` (which agents
//! get a card, in what order, with which default), `geometry` (where the zones, the stops and the handle stand, and what a drag gives),
//! `engine_time` (the show in time: pure, continuous, bounded, and each figure its own), `names` (the name of the lit level, cut whole) and `palette`
//! (the colours of a cell of the show on every scheme and for every look), `landing` (the curves of an arrival: the heat, the swell, the ring and the fill), `sparkles` (the icons and the dotted rays that a landing throws, and the trickle after it),
//! `rainbow` (Claude's moving rainbow: the word and the grid, on every scheme), `figures` (what a figure of the show does in time, as the video's does),
//! `signatures` (the small things of each kind that leave the handle: how many, when, how far, and that none is the same as another kind's)
//! `resting_mark` (the agent's mark at the first stop, on the bare well), `sprite` (Claude's creature: its cells on the device's pixels and the smear) `dots` (the dots of the stops that the fill has passed) and `fall_off` (how the light of the grid falls along the track for each look) and `mark_stretch` (the agent's mark is asked of the window at one size and stretched on the way to the screen), and `real_levels` (the file of the levels that each agent says today, which the golden scenes' stand-ins must give: equal to the fixtures of `stops`), and `courier` (the show of Hermes Agent: a function of the seed and the time, on the track at every width, and a picture at the still moment).

mod backwards_levels;
mod dots;
mod engine_time;
mod fall_off;
mod figures;
mod geometry;
mod landing;
mod mark_stretch;
mod names;
mod palette;
mod rainbow;
mod resting_mark;
mod signatures;
mod sparkles;
mod sprite;
mod stops;
mod real_levels;
mod real_shapes;
mod courier;
mod bars;
