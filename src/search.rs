//! Looking for text in the screen and the history.
//!
//! The search is for what was typed, letter for letter, ignoring case. It
//! follows lines that wrapped at the edge of the window, so what is found does
//! not depend on how wide the window happens to be.

use crate::lines::{self, Logical};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Scroll};
use alacritty_terminal::index::{Line, Point};
use alacritty_terminal::term::Term;
use std::ops::Range;

/// More than this is not worth listing: the window shows a number and the
/// next one is a key press away. When there are more, the newest are kept.
pub const LIMIT: usize = 10_000;

/// A place where the text was found: the first and the last cell, both
/// included. It may run over several rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub start: Point,
    pub end: Point,
}

impl Match {
    /// The columns of row `line` that the match covers, if it covers any.
    pub fn columns_on(&self, line: Line, columns: usize) -> Option<Range<usize>> {
        if line < self.start.line || line > self.end.line {
            return None;
        }
        let from = if line == self.start.line { self.start.column.0 } else { 0 };
        let to = if line == self.end.line {
            self.end.column.0 + 1
        } else {
            columns
        };
        let to = to.min(columns);
        (from < to).then_some(from..to)
    }
}

fn fold(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

/// What a search found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Every place the query occurs, oldest first; at most `limit` of them.
    pub matches: Vec<Match>,
    /// There were older ones that were left out.
    pub truncated: bool,
}

/// Looks for `query` in the whole history and screen.
pub fn find_all<T: EventListener>(term: &Term<T>, query: &str, limit: usize) -> Found {
    let needle: Vec<char> = query.chars().map(fold).collect();
    let mut found = Found::default();
    if needle.is_empty() || limit == 0 {
        return found;
    }
    let grid = term.grid();
    let bottom = grid.bottommost_line();
    let mut line = grid.topmost_line();
    let mut logical = Logical::default();
    let mut text: Vec<char> = Vec::new();
    while line <= bottom {
        logical.clear();
        let next = lines::read_line(term, line, &mut logical);
        text.clear();
        text.extend(logical.glyphs.iter().map(|glyph| fold(glyph.ch)));

        let mut at = 0;
        while at + needle.len() <= text.len() {
            if text[at..at + needle.len()] == needle[..] {
                found.matches.push(Match {
                    start: logical.glyphs[at].first,
                    end: logical.glyphs[at + needle.len() - 1].last,
                });
                at += needle.len();
            } else {
                at += 1;
            }
        }
        // Old ones are let go in batches, so that what is held stays small
        // without moving the list at every match.
        if found.matches.len() >= limit * 2 {
            found.matches.drain(..limit);
            found.truncated = true;
        }
        line = next;
    }
    if found.matches.len() > limit {
        let extra = found.matches.len() - limit;
        found.matches.drain(..extra);
        found.truncated = true;
    }
    found
}

/// Where a row is counted from the top of the history, which does not change
/// as output pushes lines up.
pub fn absolute(point: Point, history: usize) -> (i32, usize) {
    (point.line.0 + history as i32, point.column.0)
}

/// Brings `at` into view. A place that is already shown stays where it is;
/// one that is not is brought to the middle. The first `covered` rows count
/// as not shown, for there is a bar over them.
pub fn reveal<T: EventListener>(term: &mut Term<T>, at: Point, covered: i32) {
    let offset = term.grid().display_offset() as i32;
    let rows = term.screen_lines() as i32;
    let covered = covered.clamp(0, rows / 4);
    if (covered..rows).contains(&(at.line.0 + offset)) {
        return;
    }
    let history = term.grid().history_size() as i32;
    let wanted = (rows / 2 - at.line.0).clamp(0, history);
    term.scroll_display(Scroll::Delta(wanted - offset));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::testing::{feed, terminal};
    use alacritty_terminal::index::Column;

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    #[test]
    fn finds_every_place_in_order_ignoring_case() {
        let mut term = terminal(40, 5);
        feed(&mut term, "Error one\r\nfine\r\nsome ERROR and error\r\n");
        let found = find_all(&term, "error", 100).matches;
        assert_eq!(
            found,
            vec![
                Match { start: at(0, 0), end: at(0, 4) },
                Match { start: at(2, 5), end: at(2, 9) },
                Match { start: at(2, 15), end: at(2, 19) },
            ]
        );
        assert!(find_all(&term, "", 100).matches.is_empty());
        assert!(find_all(&term, "nothing like it", 100).matches.is_empty());
    }

    #[test]
    fn other_alphabets_are_matched_too() {
        let mut term = terminal(40, 3);
        feed(&mut term, "Привет, МИР\r\n");
        let found = find_all(&term, "мир", 10).matches;
        assert_eq!(found, vec![Match { start: at(0, 8), end: at(0, 10) }]);
    }

    #[test]
    fn text_that_wrapped_is_found_across_the_edge() {
        let mut term = terminal(10, 4);
        feed(&mut term, "0123456789abcdef\r\n");
        let found = find_all(&term, "89ab", 10).matches;
        assert_eq!(found, vec![Match { start: at(0, 8), end: at(1, 1) }]);
        // The two rows each cover their part.
        let one = found[0];
        assert_eq!(one.columns_on(Line(0), 10), Some(8..10));
        assert_eq!(one.columns_on(Line(1), 10), Some(0..2));
        assert_eq!(one.columns_on(Line(2), 10), None);
        assert_eq!(one.columns_on(Line(-1), 10), None);
    }

    #[test]
    fn the_history_is_searched_and_a_wide_character_ends_on_its_second_cell() {
        let mut term = terminal(20, 3);
        for number in 0..10 {
            feed(&mut term, &format!("row {number}\r\n"));
        }
        feed(&mut term, "世界\r\n");
        // "row 0" scrolled far above the screen.
        let found = find_all(&term, "row 0", 10).matches;
        assert_eq!(found.len(), 1);
        assert!(found[0].start.line.0 < 0, "{:?}", found[0]);
        let wide = find_all(&term, "世", 10).matches;
        assert_eq!(wide.len(), 1);
        assert_eq!(wide[0].end.column.0, wide[0].start.column.0 + 1);
    }

    #[test]
    fn a_pile_of_matches_keeps_the_newest() {
        let mut term = terminal(40, 3);
        feed(&mut term, "a a a a a a a a a a\r\n");
        let all = find_all(&term, "a", 100);
        assert_eq!(all.matches.len(), 10);
        assert!(!all.truncated);

        let some = find_all(&term, "a", 4);
        assert_eq!(some.matches.len(), 4);
        assert!(some.truncated);
        assert_eq!(some.matches, all.matches[6..]);

        // Across many lines, so that the old ones are let go along the way.
        let mut term = terminal(20, 4);
        for number in 0..40 {
            feed(&mut term, &format!("n{number} x\r\n"));
        }
        let all = find_all(&term, "x", 1000).matches;
        assert_eq!(all.len(), 40);
        let newest = find_all(&term, "x", 7);
        assert!(newest.truncated);
        assert_eq!(newest.matches, all[33..]);
    }

    #[test]
    fn revealing_moves_only_what_is_hidden() {
        let mut term = terminal(20, 4);
        for number in 0..30 {
            feed(&mut term, &format!("line {number}\r\n"));
        }
        let history = term.grid().history_size() as i32;
        assert!(history > 20);

        // Visible: nothing moves.
        reveal(&mut term, at(1, 0), 0);
        assert_eq!(term.grid().display_offset(), 0);

        // Far up: the place ends up in the middle of the screen.
        let target = at(-20, 0);
        reveal(&mut term, target, 0);
        let offset = term.grid().display_offset() as i32;
        let row = target.line.0 + offset;
        assert!((1..3).contains(&row), "row {row}");

        // A place that is shown now stays.
        reveal(&mut term, target, 0);
        assert_eq!(term.grid().display_offset() as i32, offset);

        // The top of the history cannot go further than there is.
        reveal(&mut term, at(-history, 0), 0);
        assert!(term.grid().display_offset() as i32 <= history);
    }

    #[test]
    fn rows_under_a_bar_are_not_shown() {
        let mut term = terminal(20, 20);
        for number in 0..60 {
            feed(&mut term, &format!("line {number}\r\n"));
        }
        // Scrolled so that line -10 is on the first row.
        term.scroll_display(Scroll::Delta(10));
        assert_eq!(term.grid().display_offset(), 10);
        // The first row is shown, unless something covers it.
        reveal(&mut term, at(-10, 0), 0);
        assert_eq!(term.grid().display_offset(), 10);
        reveal(&mut term, at(-10, 0), 3);
        let row = -10 + term.grid().display_offset() as i32;
        assert!((3..20).contains(&row), "row {row}");
    }

    #[test]
    fn rows_are_counted_from_the_top_of_the_history() {
        assert_eq!(absolute(at(-3, 7), 10), (7, 7));
        assert_eq!(absolute(at(2, 0), 10), (12, 0));
    }
}
