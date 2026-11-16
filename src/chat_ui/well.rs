//! What the well of a command's output says of itself (`b2030`, the study `research105a`, R03): how tall one line of it is, so that the rows and the rule down
//! their left edge are made of the same number. The height of the well at rest and what it says of the lines under its edge come with the next commit.

use super::*;

/// The height of a line of the well, as a multiple of the font size: what `rows::details_ink` sets its rows on, so that the box is made of the
/// same number as the rows are.
pub(super) const LINE_RATIO: f32 = 1.45;

/// How tall one line of the well is, for an interface at 100 % (`px` scales it).
pub(super) fn line() -> f32 {
    CODE * LINE_RATIO
}
