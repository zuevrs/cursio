//! Alt-click on the line that is being typed (`terminal.alt_click_moves_cursor`, b3631): how many presses of an arrow take the shell's cursor to the cell that was clicked.
//!
//! A shell owns the line it reads; a terminal cannot put its cursor somewhere in it. What a terminal can do is press the arrow keys for the person, one for each character between where
//! the cursor is and where the click was, and let the shell move as it does for the keys. So the answer is a direction and a count (`Move`), worked out from the screen alone: the
//! cell of the click has to be on the same logical line as the cursor (a line that the screen wrapped over rows is one line), and the steps are the characters between them, a wide
//! character counting once. It is a way that works for the shells that read a line the usual way and for none that draw the line themselves in a way that is not the screen's text; the
//! view only asks it at a prompt, on the live screen, for a program that does not take the mouse (`view::alt_click`).
//!
//! A move to the right never goes past the last character that is on the line: a shell that has no more line to move over may take another key for it (fish takes the right arrow at the
//! end of a line as "use the suggestion"), and the blank cells after the text are not part of the line.

use crate::lines::{self, Logical};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::{Term, TermMode};

/// Which way the shell's cursor goes, and how many characters it goes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left(usize),
    Right(usize),
}

impl Move {
    /// The keys that make the move on a screen that is in `mode`: the arrow as many times as there are characters, in the form that the program asked for (`ESC O D` for the cursor keys of an
    /// application, `ESC [ D` otherwise, or the kitty keyboard protocol's own words), all as one piece so that the shell hears them together.
    pub fn keys(self, mode: TermMode) -> Vec<u8> {
        let (word, count) = match self {
            Move::Left(count) => ("left", count),
            Move::Right(count) => ("right", count),
        };
        crate::keys::word_bytes(word, mode).map(|key| key.repeat(count)).unwrap_or_default()
    }
}

/// The move that takes the cursor of the shell to the cell `target`, or none: the click is on the cursor's own character, on a line that is not the one the cursor is on, or there is no
/// character to be at. The screen is the live one (the cell is a point of the grid as it is drawn). `floor` is the cell where the typed part of the line begins, when the view knows it
/// (the end of the prompt that the shell marked): a click on the prompt goes to the first typed character and no further, so that a shell that rings when it cannot move left
/// (readline) is not asked to. A `floor` that is not on the cursor's line, or is after the cursor, says nothing.
pub fn steps_to<T: EventListener>(term: &Term<T>, target: Point, floor: Option<Point>) -> Option<Move> {
    let cursor = term.grid().cursor.point;
    let start = lines::line_start(term, cursor.line);
    if lines::line_start(term, target.line) != start {
        return None;
    }
    let mut logical = Logical::default();
    lines::read_line(term, start, &mut logical);
    let from = logical.index_of(cursor)?;
    let to = logical.index_of(target)?;
    let first = floor.filter(|floor| lines::line_start(term, floor.line) == start).and_then(|floor| logical.index_of(floor)).filter(|first| *first <= from).unwrap_or(0);
    // The line ends at its last character that is not a blank: the cells after it are the screen's, and a cursor that stands past it (a line that ends in a space) is where it is.
    let end = logical.glyphs.iter().rposition(|glyph| !glyph.ch.is_whitespace()).map_or(0, |last| last + 1).max(from);
    let to = to.max(first).min(end);
    match to.cmp(&from) {
        std::cmp::Ordering::Less => Some(Move::Left(from - to)),
        std::cmp::Ordering::Greater => Some(Move::Right(to - from)),
        std::cmp::Ordering::Equal => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::testing::{Quiet, feed, terminal};
    use alacritty_terminal::index::{Column, Line};

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    /// The move to a cell when the view knows nothing of where the typed line begins.
    fn steps(term: &Term<Quiet>, target: Point) -> Option<Move> {
        steps_to(term, target, None)
    }

    #[test]
    fn a_click_to_the_left_of_the_cursor_on_the_line_is_that_many_steps_left() {
        let mut term = terminal(40, 4);
        feed(&mut term, "$ echo hello");
        // The cursor is after the `o`, in column 12; the `h` is in column 7.
        assert_eq!(steps(&term, at(0, 7)), Some(Move::Left(5)));
        assert_eq!(steps(&term, at(0, 2)), Some(Move::Left(10)), "on the first letter typed");
        assert_eq!(steps(&term, at(0, 0)), Some(Move::Left(12)), "on the prompt: the shell stops at the start of its line");
    }

    #[test]
    fn a_click_to_the_right_of_the_cursor_is_that_many_steps_right() {
        let mut term = terminal(40, 4);
        // The cursor goes back over `llo`, to column 9.
        feed(&mut term, "$ echo hello\x1b[3D");
        assert_eq!(term.grid().cursor.point, at(0, 9));
        assert_eq!(steps(&term, at(0, 11)), Some(Move::Right(2)));
        assert_eq!(steps(&term, at(0, 12)), Some(Move::Right(3)), "on the cell after the last letter");
    }

    #[test]
    fn a_click_on_the_cursor_or_past_the_end_of_the_text_goes_nowhere() {
        let mut term = terminal(40, 4);
        feed(&mut term, "$ echo hello");
        assert_eq!(steps(&term, at(0, 12)), None, "on the cursor's own cell");
        assert_eq!(steps(&term, at(0, 30)), None, "in the blank cells after the text: the line has no more to move over");
        feed(&mut term, "\x1b[4D");
        assert_eq!(steps(&term, at(0, 39)), Some(Move::Right(4)), "from inside the text, past its end: to the end and no further");
    }

    #[test]
    fn a_click_on_another_line_goes_nowhere() {
        let mut term = terminal(40, 4);
        feed(&mut term, "output of a command\r\n$ echo hello");
        assert_eq!(steps(&term, at(0, 3)), None, "the line above is the output of the command before");
        assert_eq!(steps(&term, at(2, 3)), None, "and a row below is nothing");
        assert_eq!(steps(&term, at(1, 2)), Some(Move::Left(10)));
    }

    #[test]
    fn a_line_that_the_screen_wrapped_is_one_line_and_the_steps_count_across_the_rows() {
        let mut term = terminal(10, 5);
        // Twenty-five letters over three rows of ten; the cursor is after the last, on the third row.
        feed(&mut term, "abcdefghijklmnopqrstuvwxy");
        assert_eq!(term.grid().cursor.point, at(2, 5));
        assert_eq!(steps(&term, at(0, 3)), Some(Move::Left(22)), "from the first row to the third: every character between them");
        assert_eq!(steps(&term, at(1, 9)), Some(Move::Left(6)));
        // The cursor goes back to the first cell of the third row: the cell before it is the last of the second row, one step away, and the fifth cell on is four steps on.
        feed(&mut term, "\x1b[5D");
        assert_eq!(term.grid().cursor.point, at(2, 0));
        assert_eq!(steps(&term, at(1, 9)), Some(Move::Left(1)));
        assert_eq!(steps(&term, at(2, 4)), Some(Move::Right(4)));
    }

    #[test]
    fn a_wide_character_is_one_step_and_not_two() {
        let mut term = terminal(20, 3);
        feed(&mut term, "a\u{4e16}b\u{754c}c");
        // a (0) \u{4e16} (1, 2) b (3) \u{754c} (4, 5) c (6); the cursor is in column 7.
        assert_eq!(steps(&term, at(0, 0)), Some(Move::Left(5)));
        assert_eq!(steps(&term, at(0, 1)), Some(Move::Left(4)), "on the first cell of the wide letter");
        assert_eq!(steps(&term, at(0, 2)), Some(Move::Left(4)), "and on its second: it is the same character");
        assert_eq!(steps(&term, at(0, 3)), Some(Move::Left(3)));
    }

    #[test]
    fn a_line_that_ends_in_a_blank_keeps_the_cursor_where_it_is_and_goes_no_further_right() {
        let mut term = terminal(30, 3);
        feed(&mut term, "echo ");
        assert_eq!(steps(&term, at(0, 20)), None, "the cursor stands after the blank: that is the end of the line");
        // Once the cursor has left the blank, the screen cannot tell it from the cells after it: the line ends at its last letter.
        feed(&mut term, "\x1b[2D");
        assert_eq!(steps(&term, at(0, 20)), Some(Move::Right(1)));
    }

    #[test]
    fn a_click_on_the_prompt_goes_to_where_the_typed_part_begins_and_no_further_when_the_view_knows_it() {
        let mut term = terminal(40, 4);
        feed(&mut term, "$ echo hello");
        let typed = Some(at(0, 2));
        assert_eq!(steps_to(&term, at(0, 0), typed), Some(Move::Left(10)), "on the prompt: to the first letter typed, which is ten steps back");
        assert_eq!(steps_to(&term, at(0, 1), typed), Some(Move::Left(10)));
        assert_eq!(steps_to(&term, at(0, 2), typed), Some(Move::Left(10)), "on the first letter itself");
        assert_eq!(steps_to(&term, at(0, 7), typed), Some(Move::Left(5)), "a click inside the typed part is where it was");
    }

    #[test]
    fn a_start_that_is_on_another_line_or_after_the_cursor_says_nothing() {
        let mut term = terminal(40, 4);
        feed(&mut term, "old line\r\n$ echo hello");
        assert_eq!(steps_to(&term, at(1, 0), Some(at(0, 3))), Some(Move::Left(12)), "a start on the line above is not this line's");
        assert_eq!(steps_to(&term, at(1, 0), Some(at(1, 30))), Some(Move::Left(12)), "a start after the cursor cannot keep the cursor from going left");
        assert_eq!(steps_to(&term, at(1, 0), Some(at(1, 0))), Some(Move::Left(12)), "a start at the first cell is no limit");
    }

    #[test]
    fn the_keys_are_the_arrow_as_many_times_as_the_count_in_the_form_the_program_asked_for() {
        let plain = TermMode::empty();
        assert_eq!(Move::Left(3).keys(plain), b"\x1b[D\x1b[D\x1b[D");
        assert_eq!(Move::Right(2).keys(plain), b"\x1b[C\x1b[C");
        assert_eq!(Move::Left(2).keys(TermMode::APP_CURSOR), b"\x1bOD\x1bOD", "a program that asked for the cursor keys of an application");
        assert_eq!(Move::Right(1).keys(TermMode::APP_CURSOR), b"\x1bOC");
    }
}
