//! What the lines that a command printed are set on: the height of a line, which the box of a command's card (`rich::shell_card`) and the other cards of code (`rows::details_ink`,
//! `json_tree`) lay their rows out on. The well that a command's output used to be in (nine whole lines at rest, a fade over the last of them, a rule down their left edge and a quiet count of
//! the lines under its edge, `b2030`, `b2031`, `b2034`) went with the box that Cursor's card is: what a command printed is scrolled in that box, which is at most `rich::SHELL_MOST` tall.

use super::*;

/// The height of a line of the code, as a multiple of the font size: what `rows::details_ink` sets its rows on, so that the rows of every card of code are made of the
/// same number.
pub(super) const LINE_RATIO: f32 = 1.45;

/// How tall one line of a card of code is, for an interface at 100 % (`px` scales it), and for the code at the size that the person asked for (`font.code_size`).
pub(super) fn line() -> f32 {
    code_text_size() * LINE_RATIO
}
