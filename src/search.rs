//! Looking for text in the screen and the history.
//!
//! The search is for what was typed, letter for letter, ignoring case; the three
//! switches of the find bar change that (`Options`, which the Thread's find bar
//! has too): capitals that count, a match that stands by itself, and a query
//! that is a regular expression. It follows lines that wrapped at the edge of
//! the window, so what is found does not depend on how wide the window happens
//! to be.

use crate::find_kit::{fold, pattern, stands_alone, stands_alone_in};
use crate::lines::{self, Logical};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Scroll};
use alacritty_terminal::index::{Line, Point};
use alacritty_terminal::term::Term;
use regex::Regex;
use std::ops::Range;

/// How a query is read: the three switches of the find bar, which are the kit's (see `find_kit::Options`). In the terminal a regular expression is
/// matched against a line as it was written, the rows that wrapped joined: `^` and `$` are the ends of that line and not of a row of the window,
/// and the blanks that end a row do not count.
pub use crate::find_kit::Options;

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

/// What a search found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Every place the query occurs, oldest first; at most `limit` of them.
    pub matches: Vec<Match>,
    /// There were older ones that were left out.
    pub truncated: bool,
    /// The query is a regular expression that does not parse (or is too big to be made): nothing was looked for.
    pub invalid: bool,
}

/// A query made ready for the lines it is looked for in.
enum Reader {
    /// The letters of the query, folded where capitals do not count (a line is folded the same way before it is compared); with `whole`, a
    /// match counts where it stands by itself (`find_kit::stands_alone`).
    Plain { needle: Vec<char>, folded: bool, whole: bool },
    /// A regular expression, matched against the text of a line; with `whole`, a hit counts where it stands by itself (`find_kit::stands_alone_in`).
    Pattern { regex: Regex, whole: bool },
}

/// Room for one line, kept from line to line so that a long history does not ask for it again at every one.
#[derive(Default)]
struct Scratch {
    text: Vec<char>,
    line: String,
    starts: Vec<usize>,
}

impl Reader {
    /// `None` where a regular expression does not parse.
    fn new(query: &str, options: Options) -> Option<Reader> {
        // In the one form of the letters, as a line is read (`lines::read_line`): `й` typed as `и` and a breve is the `й` that the cells hold.
        let query = crate::fold::form(query);
        if options.regex {
            return pattern(&query, options).map(|regex| Reader::Pattern { regex, whole: options.word });
        }
        let folded = !options.case;
        Some(Reader::Plain { needle: query.chars().map(|ch| if folded { fold(ch) } else { ch }).collect(), folded, whole: options.word })
    }

    /// Puts the matches of the line `logical` after those in `into`, oldest first.
    fn scan(&self, logical: &Logical, scratch: &mut Scratch, into: &mut Vec<Match>) {
        match self {
            Reader::Plain { needle, folded, whole } => {
                let text = &mut scratch.text;
                text.clear();
                text.extend(logical.glyphs.iter().map(|glyph| if *folded { fold(glyph.ch) } else { glyph.ch }));
                let glyphs = &logical.glyphs;
                let mut at = 0;
                while at + needle.len() <= text.len() {
                    let end = at + needle.len();
                    // The letters on the two sides are those of the line as it was printed, whatever is made small to be compared.
                    let stands = || {
                        !*whole
                            || stands_alone(at.checked_sub(1).map(|b| glyphs[b].ch), glyphs[at].ch, glyphs[end - 1].ch, glyphs.get(end).map(|g| g.ch))
                    };
                    if text[at..end] == needle[..] && stands() {
                        into.push(Match { start: glyphs[at].first, end: glyphs[end - 1].last });
                        at = end;
                    } else {
                        at += 1;
                    }
                }
            }
            Reader::Pattern { regex, whole } => {
                // The cells that end the last row are blank, and `$` is the end of what was printed.
                let shown = logical.glyphs.iter().rposition(|glyph| glyph.ch != ' ').map_or(0, |last| last + 1);
                scratch.line.clear();
                scratch.starts.clear();
                for glyph in &logical.glyphs[..shown] {
                    scratch.starts.push(scratch.line.len());
                    scratch.line.push(glyph.ch);
                }
                for hit in regex.find_iter(&scratch.line) {
                    if hit.is_empty() || (*whole && !stands_alone_in(&scratch.line, hit.start(), hit.end())) {
                        continue;
                    }
                    // A hit begins and ends between two letters, and each letter is one glyph: the glyphs are found by where they begin.
                    let first = scratch.starts.partition_point(|&begins| begins < hit.start());
                    let last = scratch.starts.partition_point(|&begins| begins < hit.end()) - 1;
                    into.push(Match { start: logical.glyphs[first].first, end: logical.glyphs[last].last });
                }
            }
        }
    }
}

/// Looks for `query` in the whole history and screen, letter for letter, ignoring case: the way in that the tests of the search read, with no switch of the find bar
/// (the bar asks for `find_all_with`).
#[cfg(test)]
pub fn find_all<T: EventListener>(term: &Term<T>, query: &str, limit: usize) -> Found {
    find_all_with(term, query, Options::default(), limit)
}

/// Looks for `query` in the whole history and screen, read as `options` say. A regular expression that does not parse finds nothing and says so
/// (`Found::invalid`).
pub fn find_all_with<T: EventListener>(term: &Term<T>, query: &str, options: Options, limit: usize) -> Found {
    let mut found = Found::default();
    if query.is_empty() || limit == 0 {
        return found;
    }
    let Some(reader) = Reader::new(query, options) else {
        found.invalid = true;
        return found;
    };
    let grid = term.grid();
    let bottom = grid.bottommost_line();
    let mut line = grid.topmost_line();
    let mut logical = Logical::default();
    let mut scratch = Scratch::default();
    while line <= bottom {
        logical.clear();
        let next = lines::read_line(term, line, &mut logical);
        reader.scan(&logical, &mut scratch, &mut found.matches);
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

/// Formats the find bar's match counter (`"3/3"`, `"2/3"`, `"No results"`, or `""` for an empty query).
pub fn count_text(query: &str, current: Option<usize>, total: usize, truncated: bool) -> String {
    if query.is_empty() {
        return String::new();
    }
    match current {
        None => tr!("No results").to_string(),
        Some(index) => format!(
            "{}/{}{}",
            index + 1,
            total,
            if truncated { "+" } else { "" }
        ),
    }
}

/// Searches `term` for `query`, keeping the active match anchored to `anchor` (counted from the top of history) when
/// present, or choosing the newest match otherwise. Scrolls the view only when `reveal_match` is true. The way in that the tests of the search read, with no
/// switch of the find bar (the bar asks for `research_with`).
#[cfg(test)]
pub fn research<T: EventListener>(
    term: &mut Term<T>,
    query: &str,
    limit: usize,
    anchor: Option<(i32, usize)>,
    reveal_match: bool,
    covered: i32,
) -> (Found, Option<usize>, Option<(i32, usize)>) {
    research_with(term, query, Options::default(), limit, anchor, reveal_match, covered)
}

/// `research`, with the query read as `options` say.
pub fn research_with<T: EventListener>(
    term: &mut Term<T>,
    query: &str,
    options: Options,
    limit: usize,
    anchor: Option<(i32, usize)>,
    reveal_match: bool,
    covered: i32,
) -> (Found, Option<usize>, Option<(i32, usize)>) {
    let history = term.grid().history_size();
    let found = find_all_with(term, query, options, limit);
    let current = if found.matches.is_empty() {
        None
    } else if let Some(anchor) = anchor {
        let before = found
            .matches
            .partition_point(|m| absolute(m.start, history) <= anchor);
        Some(before.saturating_sub(1))
    } else {
        Some(found.matches.len() - 1)
    };
    let next_anchor = current.map(|index| {
        let m = found.matches[index];
        if reveal_match {
            reveal(term, m.start, covered);
        }
        absolute(m.start, history)
    });
    (found, current, next_anchor)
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

    #[test]
    fn find_sees_a_word_that_wraps_and_updates_matches_and_count_as_output_arrives() {
        // 1. A word that wraps over the right edge of a 12-column grid is matched across both rows.
        let mut wrapped = terminal(12, 4);
        feed(&mut wrapped, "prefix_diagnostics_suffix\r\n");
        let (found_wrap, current_wrap, _) = research(&mut wrapped, "diagnostics", LIMIT, None, true, 0);
        assert_eq!(found_wrap.matches, vec![Match { start: at(0, 7), end: at(1, 5) }]);
        assert_eq!(found_wrap.matches[0].columns_on(Line(0), 12), Some(7..12));
        assert_eq!(found_wrap.matches[0].columns_on(Line(1), 12), Some(0..6));
        assert_eq!(count_text("diagnostics", current_wrap, found_wrap.matches.len(), found_wrap.truncated), "1/1");

        // 2. Re-search as new output arrives keeps the active match anchored, updates match rows and count ("3/3"),
        // and does not jump the scrollback position when `reveal_match` is false.
        let mut term = terminal(30, 4);
        feed(&mut term, "first error here\r\nsecond line\r\nthird ERROR here\r\n");
        let (found1, cur1, anchor1) = research(&mut term, "error", LIMIT, None, true, 0);
        assert_eq!(found1.matches.len(), 2);
        assert_eq!(cur1, Some(1));
        assert_eq!(count_text("error", cur1, found1.matches.len(), found1.truncated), "2/2");

        // Stream additional output lines (including a third match) so the previous lines scroll into history.
        feed(&mut term, "fourth line\r\nfifth line\r\nsixth error here\r\n");
        term.scroll_display(Scroll::Delta(2));
        let scrolled_offset = term.grid().display_offset();
        assert_eq!(scrolled_offset, 2);

        // Re-search on output (`reveal_match = false`) keeps the anchor on the second match ("2/3") without jumping scroll.
        let (found2, cur2, anchor2) = research(&mut term, "error", LIMIT, anchor1, false, 0);
        assert_eq!(found2.matches.len(), 3);
        assert_eq!(cur2, Some(1));
        assert_eq!(anchor2, anchor1);
        assert_eq!(term.grid().display_offset(), scrolled_offset, "re-search on new output does not jump scrollback");
        assert_eq!(count_text("error", cur2, found2.matches.len(), found2.truncated), "2/3");

        // Stepping or searching without a prior anchor lands on the newest match ("3/3").
        let (found3, cur3, _) = research(&mut term, "error", LIMIT, None, false, 0);
        assert_eq!(cur3, Some(2));
        assert_eq!(count_text("error", cur3, found3.matches.len(), found3.truncated), "3/3");
    }
}

#[cfg(test)]
mod long_line_tests;

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod options_tests;
