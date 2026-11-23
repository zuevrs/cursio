//! What the well of a command's output says of itself: how many lines stand in it at rest, how tall that is, and what it says of the lines under
//! its edge (`b2031` with `b2034`). A well that stopped at a height of 200 points cut a line in half wherever the
//! 200 happened to fall (the `test result: FAILED` line of a failed run stood half a line high). Its box is the room over the first line and a
//! whole number of lines now, so a line is shown whole or not at all; where more lines are under the edge, the last of them fades into the ground of
//! the well (on a solid window only: a see-through one ends on the whole line and draws no gradient) and a quiet count under the well says how many
//! lines are left, which a press opens the well to.

use super::*;

/// How many lines of what a command printed stand in its well at rest (200 points held nine and a half of them): the box of a well that holds more
/// is the room over its first line and this many whole lines.
pub(super) const LINES: usize = 9;

/// The height of a line of the well, as a multiple of the font size: what `rows::details_ink` sets its rows on, so that the box is made of the
/// same number as the rows are.
pub(super) const LINE_RATIO: f32 = 1.45;

/// How tall one line of the well is, for an interface at 100 % (`px` scales it), and for the code at the size that the person asked for (`font.code_size`).
pub(super) fn line() -> f32 {
    code_text_size() * LINE_RATIO
}

/// How tall the well is at rest when it holds more than `LINES` lines: the room over the first line and `LINES` whole lines. The room under the last
/// line is not in it, so that no part of the line after it stands in the box.
pub(super) fn cap() -> f32 {
    S2 + LINES as f32 * line()
}

/// Whether a well of `rows` rows holds more than stands in it at rest.
pub(super) fn capped(rows: usize) -> bool {
    rows > LINES
}

/// How tall the fade over the last line is: most of the line, so that the line is still read at its top.
pub(super) fn fade_height() -> f32 {
    line() * 0.8
}

/// Whether more of the well lies under its edge now: `most` is how far the box can be scrolled and `at` where it is (0 at rest, going down to `-most`).
/// A box that has not been laid out yet (`most` still 0) is taken to have more, since a well that is capped holds more than it shows.
pub(super) fn more_below(most: f32, at: f32) -> bool {
    most <= 0.0 || most + at > 0.5
}

/// How many lines of what a command printed are not in view of its well at rest: the lines that it printed (`kept`, as `rich::counted` counts them
/// where the whole is told) less the lines of what it shows at rest among its first `LINES` rows (a row that says that lines were left out is not a
/// line that is seen).
pub(super) fn lines_below(rest: &[Detail], kept: usize) -> usize {
    let seen = rest.iter().take(LINES).filter(|line| matches!(line, Detail::Output(_))).count();
    kept.saturating_sub(seen)
}

/// What the quiet line under a capped well says: `12 more lines` (`1 more line` for one), with its thousands told apart.
pub(super) fn more_words(count: usize) -> String {
    if count == 1 { tr!("1 more line").to_string() } else { tr_f!("{n} more lines", n = crate::diff::thousands(count)) }
}
