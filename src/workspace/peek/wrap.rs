//! How a line of a change that is wider than the body goes on in the rows under it (b5173). A person who looks at what an agent did reads every line, and a line of a
//! lock file, of a generated table or of a long sentence was cut at the edge of the body, with no way to read the rest of it. The line is broken the way an editor
//! wraps one: by columns of the code font (a wide letter is two), after a space or a closing bracket and before an opening one where that can be, and in the middle
//! of a word only where there is nowhere else; the rows after the first are moved in by the indent of the line and one step more, so that they read as its
//! continuation and not as lines of their own; and a letter that is made of several marks is never taken apart.
//!
//! Everything here is a function of the text and of the count of columns, so that the number of rows of a line is known before a row is drawn (the body stands for
//! the rows that are far from the eye by a gap of their height: `near`) and a test reads it without a window.

use super::*;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// The columns that a tab takes: a row shows a tab as that many spaces (`expand`, and the places of the find are told in them).
pub(super) const TAB: usize = 4;

/// The fewest columns a line is broken at. A body that is narrower than this would break a line into slivers that read worse than a line that is cut.
pub(super) const LEAST_COLUMNS: usize = 8;

/// The letters after which a line may go on in the next row (a space, a closing bracket, a path's slash, the marks of a sentence, and the closing marks of the wide scripts).
const AFTER: &str = " \t})]?|/&.,;\u{3001}\u{3002}\u{ff0c}\u{ff0e}\u{ff1a}\u{ff1b}\u{ff1f}\u{ff01}\u{ff09}\u{300d}\u{300f}\u{3011}\u{300b}\u{3009}";

/// The letters before which a line may go on in the next row (an opening bracket, a plus, and the opening marks of the wide scripts).
const BEFORE: &str = "([{+\u{ff08}\u{300c}\u{300e}\u{3010}\u{300a}\u{3008}";

/// One row of a line that was broken: the bytes of its text that it holds, and how many columns the first of its letters is moved in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) indent: usize,
}

/// The text of a line as a row draws it: each tab is four spaces (what `find` tells its places in).
pub(super) fn expand(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\t') { std::borrow::Cow::Owned(text.replace('\t', &" ".repeat(TAB))) } else { std::borrow::Cow::Borrowed(text) }
}

/// How many columns of the code font a text takes.
fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Whether a text of one line takes no more than `columns`. A letter takes at most as many columns as it has bytes, so the length answers for most lines without looking at a letter.
fn fits(text: &str, columns: usize) -> bool {
    text.len() <= columns || width(text) <= columns
}

/// Whether the line may go on in a new row between two letters (`before` is the one that ends the row, `after` the one that begins the next).
fn may_break(before: &str, after: &str) -> bool {
    let (last, first) = (before.chars().last().unwrap_or(' '), after.chars().next().unwrap_or(' '));
    let wide = |letter: &str| width(letter) == 2;
    // After a space or a closing mark, but not into a run of them: the break is after the last of the run.
    (AFTER.contains(last) && !AFTER.contains(first))
        // Before an opening mark, but not between two of them.
        || (BEFORE.contains(first) && !BEFORE.contains(last))
        // Between two wide letters, as the scripts that have no spaces are wrapped; a mark that closes does not begin a row and one that opens does not end it.
        || (wide(before) && wide(after) && !AFTER.contains(first) && !BEFORE.contains(last))
}

/// The rows of one line of `columns` or fewer columns each (`text` is as a row draws it: `expand` first). A line that fits is one row. The first row has all the columns, the rest have what
/// the indent leaves: that of the line, and one step more where there is room for it (a body that is hardly wider than the indent moves nothing in).
pub(super) fn rows(text: &str, columns: usize) -> Vec<Piece> {
    let columns = columns.max(LEAST_COLUMNS);
    if fits(text, columns) {
        return vec![Piece { from: 0, to: text.len(), indent: 0 }];
    }
    let lead = text.chars().take_while(|letter| *letter == ' ').count();
    let indent = if lead + TAB + LEAST_COLUMNS <= columns { lead + TAB } else { 0 };
    let letters: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut start = 0;
    while start < letters.len() {
        let first = pieces.is_empty();
        let room = if first { columns } else { columns - indent };
        let (mut used, mut at, mut best, mut written) = (0, start, None, false);
        while at < letters.len() {
            let taken = width(letters[at].1);
            // A letter that is wider than the room is a row of its own rather than a row that never ends.
            if used + taken > room && at > start {
                break;
            }
            used += taken;
            written |= letters[at].1 != " ";
            at += 1;
            // The indent of a line is not a row of its own: nothing is broken until a letter that is not a space has been set.
            if written && at < letters.len() && may_break(letters[at - 1].1, letters[at].1) {
                best = Some(at);
            }
        }
        let end = if at >= letters.len() { letters.len() } else { best.unwrap_or(at) };
        let to = letters.get(end).map_or(text.len(), |(byte, _)| *byte);
        pieces.push(Piece { from: letters[start].0, to, indent: if first { 0 } else { indent } });
        start = end;
    }
    pieces
}

/// How many rows a line takes at `columns`: the same count as `rows(..).len()`, without making them for a line that fits.
pub(super) fn count(text: &str, columns: usize) -> usize {
    let columns = columns.max(LEAST_COLUMNS);
    if fits(text, columns) { 1 } else { rows(text, columns).len() }
}

/// How many columns of the code font go along a width, both in design points: at the least `LEAST_COLUMNS`, and a letter that has no width says there is no limit.
pub(super) fn columns_along(room: f32, letter: f32) -> usize {
    if letter <= 0.0 {
        return usize::MAX;
    }
    (((room / letter) + 1e-3).floor().max(0.0) as usize).max(LEAST_COLUMNS)
}

/// How wide one letter of the code font is at `size`, in design points: the width of an `x` as the window's text system sets it, and where it cannot say (a font that is not there) the
/// share of the size that a code font takes.
pub(super) fn letter(window: &Window, family: &SharedString, size: f32) -> f32 {
    let system = window.text_system();
    let font = system.resolve_font(&gpui_kit::font(family.to_string()));
    match system.advance(font, crate::scale::px(size), 'x') {
        Ok(advance) if f32::from(advance.width) > 0.0 => crate::scale::design(f32::from(advance.width)),
        _ => size * 0.6,
    }
}

/// How many rows each line of a change takes, kept for the count of columns they were made for. The lines of a change do not change between two frames, and a frame must not look at
/// every letter of fifteen hundred lines to know how tall they are: it asks here, and the lines are counted again only when the body gets another width (or the change is read
/// again: `forget`).
#[derive(Default)]
pub(super) struct Memo {
    columns: usize,
    rows: Vec<Vec<u16>>,
    made: bool,
}

impl Memo {
    /// The rows of every line of every piece of `shown`, as `rows[piece][line]`.
    pub(super) fn tall(&mut self, columns: usize, shown: &diff::Diff) -> &[Vec<u16>] {
        // A change that has the same number of lines in each piece as what was counted is the one that was counted: `Peek::see` lets go of the counts of a change that is not.
        let same = self.rows.len() == shown.hunks.len() && self.rows.iter().zip(&shown.hunks).all(|(rows, hunk)| rows.len() == hunk.lines.len());
        if !self.made || self.columns != columns || !same {
            self.rows = shown
                .hunks
                .iter()
                .map(|hunk| hunk.lines.iter().map(|line| count(&expand(&line.text), columns).min(usize::from(u16::MAX)) as u16).collect())
                .collect();
            self.columns = columns;
            self.made = true;
        }
        &self.rows
    }

    /// What was counted, as `rows[piece][line]`: for the tests, which read that what a frame draws is what was counted.
    #[cfg(test)]
    pub(super) fn counted(&self) -> &[Vec<u16>] {
        &self.rows
    }

    /// What was counted is of a change that is not the one that is shown now.
    pub(super) fn forget(&mut self) {
        self.made = false;
        self.rows = Vec::new();
    }
}

/// How many rows the line `at` of the piece `piece` takes, where `tall` is what `Memo::tall` gave: one where it is not known.
pub(super) fn rows_of(tall: &[Vec<u16>], piece: usize, at: usize) -> usize {
    tall.get(piece).and_then(|lines| lines.get(at)).map_or(1, |rows| usize::from(*rows).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(text: &str, pieces: &[Piece]) -> Vec<String> {
        pieces.iter().map(|piece| format!("{}{}", " ".repeat(piece.indent), &text[piece.from..piece.to])).collect()
    }

    /// The letters of the rows put back together are the line, with nothing lost or twice: a row is a cut of it at a place between letters.
    fn whole(text: &str, pieces: &[Piece]) -> bool {
        let mut at = 0;
        for piece in pieces {
            if piece.from != at || piece.to < piece.from || !text.is_char_boundary(piece.to) {
                return false;
            }
            at = piece.to;
        }
        at == text.len()
    }

    #[test]
    fn a_line_that_fits_is_one_row_and_the_lines_of_an_empty_and_a_narrow_body_are_never_broken_to_slivers() {
        assert_eq!(rows("short", 40), [Piece { from: 0, to: 5, indent: 0 }]);
        assert_eq!(rows("", 40), [Piece { from: 0, to: 0, indent: 0 }]);
        assert_eq!(count("exactly ten", 11), 1);
        assert_eq!(count("exactly ten!", 11), 2);
        // 3 columns are asked for, 8 are given: a body that is hardly there does not turn a line into one row for each letter.
        assert_eq!(count(&"x".repeat(16), 3), 2);
        assert_eq!(columns_along(10.0, 7.0), LEAST_COLUMNS);
        assert_eq!(columns_along(700.0, 7.0), 100);
        assert_eq!(columns_along(10.0, 0.0), usize::MAX, "a letter with no width has no limit");
    }

    #[test]
    fn a_long_line_goes_on_after_a_space_and_the_rows_after_the_first_are_moved_in_by_the_indent_and_a_step() {
        let text = "    let message = format!(\"the rows of a long line go on under it\", first, second, third);";
        let pieces = rows(text, 40);
        assert!(whole(text, &pieces), "{pieces:?}");
        let said = text_of(text, &pieces);
        assert!(said.len() >= 3, "{said:?}");
        for (ix, row) in said.iter().enumerate() {
            assert!(UnicodeWidthStr::width(row.as_str()) <= 40, "row {ix} is {} columns: {row:?}", UnicodeWidthStr::width(row.as_str()));
        }
        assert_eq!(pieces[0].indent, 0);
        assert!(pieces[1..].iter().all(|piece| piece.indent == 4 + TAB), "the line is indented by 4, its rest by 4 and a step: {pieces:?}");
        // A row ends where a space was and does not begin with one, but for the indent.
        for piece in &pieces[1..] {
            assert!(!text[piece.from..piece.to].starts_with(' '), "{:?}", &text[piece.from..piece.to]);
        }
        assert_eq!(count(text, 40), pieces.len());
    }

    #[test]
    fn a_word_with_no_place_to_break_is_broken_at_the_columns_and_goes_on_in_rows_that_hold_what_the_indent_leaves() {
        let token = "a".repeat(95);
        let pieces = rows(&token, 30);
        assert!(whole(&token, &pieces));
        let lengths: Vec<usize> = pieces.iter().map(|piece| piece.to - piece.from).collect();
        // No indent in the line: the rows after the first are moved in by one step, so they hold a step fewer.
        assert_eq!(lengths, [30, 26, 26, 13], "{pieces:?}");
        assert!(pieces[1..].iter().all(|piece| piece.indent == TAB));
        // An indent that leaves no room moves nothing in: the rows are as wide as the first.
        let deep = format!("{}{}", " ".repeat(30), "b".repeat(70));
        let pieces = rows(&deep, 36);
        assert!(whole(&deep, &pieces));
        assert!(pieces.iter().all(|piece| piece.indent == 0), "{pieces:?}");
    }

    #[test]
    fn a_path_goes_on_after_its_slash_and_a_bracket_opens_the_next_row() {
        let path = "src/workspace/peek/some_very_long_name_of_a_module/and_another_one_after_it/file.rs";
        let pieces = rows(path, 36);
        assert!(whole(path, &pieces));
        for piece in &pieces[..pieces.len() - 1] {
            assert!(path[piece.from..piece.to].ends_with('/'), "a row of a path ends after a slash: {:?}", &path[piece.from..piece.to]);
        }
        let call = "call_something_with(first_argument, second_argument, third_argument_here)";
        let pieces = rows(call, 30);
        assert!(whole(call, &pieces));
        assert_eq!(&call[pieces[0].from..pieces[0].to], "call_something_with", "the row ends where the bracket opens: {pieces:?}");
        assert!(call[pieces[1].from..].starts_with('('), "{pieces:?}");
    }

    #[test]
    fn wide_letters_count_two_and_a_script_with_no_spaces_goes_on_anywhere_between_letters() {
        let text = "日本語のとても長い文章はスペースがなくても折り返されます";
        let pieces = rows(text, 20);
        assert!(whole(text, &pieces));
        for piece in &pieces {
            let row = &text[piece.from..piece.to];
            assert!(UnicodeWidthStr::width(row) + piece.indent <= 20, "{row:?} takes {} columns", UnicodeWidthStr::width(row));
        }
        assert!(pieces.len() >= 3, "{pieces:?}");
        // The closing mark stays with the letter before it.
        let closing = "日本語日本語日本語日本語。日本語";
        for piece in rows(closing, 20) {
            assert!(!closing[piece.from..piece.to].starts_with('。'), "a row does not begin with the mark that closes a sentence");
        }
    }

    #[test]
    fn a_letter_made_of_several_marks_is_never_taken_apart_and_the_rows_always_hold_the_whole_line() {
        // A family (joined by zero-width joiners), a flag (two regional indicators), a letter with accents that are marks of their own, and a skin tone.
        let cluster = ["\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "\u{1f1e9}\u{1f1ea}", "e\u{301}\u{302}", "\u{1f44d}\u{1f3fd}"];
        for columns in [8, 9, 10, 11, 12, 13] {
            for offset in 0..6 {
                let text = format!("{}{}", "x".repeat(offset), cluster.iter().cycle().take(40).copied().collect::<String>());
                let pieces = rows(&text, columns);
                assert!(whole(&text, &pieces), "{columns} columns, {offset}: {pieces:?}");
                for piece in &pieces {
                    for edge in [piece.from, piece.to] {
                        assert!(
                            text.grapheme_indices(true).any(|(byte, _)| byte == edge) || edge == text.len(),
                            "a row begins or ends inside a letter at byte {edge} ({columns} columns, {offset} in): {text:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_tab_is_four_spaces_in_what_is_counted_as_in_what_is_drawn() {
        assert_eq!(expand("a\tb"), "a    b");
        assert_eq!(expand("plain"), "plain");
        let tabbed = format!("\t\t{}", "word ".repeat(30));
        assert!(count(&expand(&tabbed), 40) > 1);
        assert_eq!(count(&expand("\t\tx"), 40), 1);
    }

    #[test]
    fn the_count_of_rows_is_kept_for_a_width_and_counted_again_for_another_and_forgotten_with_the_change() {
        let shown = diff::parse("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n short\n+a line that is a good deal longer than the body that it is in, so it goes on\n");
        let mut memo = Memo::default();
        assert_eq!(memo.tall(100, &shown), &[vec![1, 1]]);
        assert_eq!(memo.tall(30, &shown), &[vec![1, 3]]);
        assert_eq!(rows_of(memo.tall(30, &shown), 0, 1), 3);
        assert_eq!(rows_of(memo.tall(30, &shown), 0, 9), 1, "a line that is not there is one row");
        assert_eq!(rows_of(memo.tall(30, &shown), 4, 0), 1);
        memo.forget();
        assert_eq!(memo.tall(30, &diff::Diff::default()), &[] as &[Vec<u16>]);
    }
}
