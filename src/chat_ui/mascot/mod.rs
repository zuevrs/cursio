//! The creature of the icon on the empty Thread: a leaning pebble with two pill eyes, drawn in one ink of dither, 96 points high in the lower
//! right corner of the pane. The study is `design12_mascot_empty_thread` (`.par/ref/design12_mascot_empty_thread/`); the owner lifted it on
//! 2026-10-24 for way M exactly: the corner, 96 points, a creature that blinks, glances and settles to rest, and whose eyes do not follow what is
//! typed.
//!
//! It is built in three slices. The first is the part that is arithmetic and has no window in it, so that every number of it is pinned by a
//! test: `tables` holds the cells of the two looks, and `engine` the creature's life (a time and a seed in, a state out, and when the picture
//! next changes), its place in the corner and the shape of its eyes. The second (`build18_mascot_paint`, this one) puts it in the window:
//! `paint` is the layer that draws it and the rule of where it may stand, and `rhythm` is when it moves and when it rests. The pictures and
//! the scripts are `build18_mascot_pictures`.

/// The creature's life as arithmetic, its place in the corner and the shape of its eyes.
pub(super) mod engine;
/// The layer that paints the creature in the corner of a plain empty Thread, and the rule of where it may stand.
pub(super) mod paint;
/// When the creature moves and when it rests, and what asks the window for a frame.
pub(super) mod rhythm;
/// The creature's cells: 13 poses of a turn, in each of two looks.
pub(super) mod tables;
