//! The numbers beside the rows of a change in the Thread (b2200): the line that each row is at in the file as it was and in the file as it is. They come from the place that an exact patch told
//! (`Detail::At`, `acp::transcript::patch`), moved on by each row, so a change that came as text, which has no place in its file, has none and its rows are as they were.

use super::*;
use gpui_kit::Hsla;

/// How wide a figure is, in the share of the code's size that the column of a number is given for each of its digits: a figure of a monospaced face is about 0.6 of its size, and a little more
/// leaves room for a face that is wider. The numbers are set to the right of their column, so the room that is left stands at its left.
pub(super) const DIGIT: f32 = 0.62;

/// The numbers of one row: its line in the file as it was and in the file as it is. A line that was put in has no number in the old file, and a line that was taken away has none in the new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Numbers {
    pub(super) old: Option<usize>,
    pub(super) new: Option<usize>,
}

/// The numbers of the rows that a card draws of `lines`, one for each row (`Detail::At` is no row: it only says where the rows begin). `starts` is where the first row is when `lines` begin after the
/// place was told, as the lines of a hunk do (`ToolHunk::starts`); an `At` among `lines` says it again from there. A row that is no line of the file (a name, a gap) has none, and so has every row
/// where the place is not known.
pub(super) fn numbers(lines: &[Detail], starts: Option<(usize, usize)>) -> Vec<Option<Numbers>> {
    let mut place = starts;
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        if !matches!(line, Detail::At(_)) {
            rows.push(match (line, place) {
                (Detail::Same(_), Some((old, new))) => Some(Numbers { old: Some(old), new: Some(new) }),
                (Detail::Removed(_), Some((old, _))) => Some(Numbers { old: Some(old), new: None }),
                (Detail::Added(_), Some((_, new))) => Some(Numbers { old: None, new: Some(new) }),
                _ => None,
            });
        }
        place = line.place_after(place);
    }
    rows
}

/// How many digits the widest number of a card has, which is how wide each of its two columns is: none where no row is numbered, and then the card has no gutter at all.
pub(super) fn digits(rows: &[Option<Numbers>]) -> usize {
    rows.iter().flatten().flat_map(|row| [row.old, row.new]).flatten().max().map_or(0, |most| most.to_string().len())
}

/// The two cells of a row's gutter, the old line and the new, set to the right in columns that are `digits` wide, in the quiet colour of the lines that did not change. A row with none has the
/// cells empty, so that the words of every row of the card stand at one edge. A number is known as `chat-hunk-no-old-N` or `chat-hunk-no-new-N`.
pub(super) fn cells(row: Option<Numbers>, digits: usize, ink: Hsla) -> [AnyElement; 2] {
    let side = |number: Option<usize>, which: &'static str| -> AnyElement {
        let cell = div().flex_none().w(px(digits as f32 * DIGIT * CODE)).text_right().text_color(ink);
        match number {
            Some(number) => named(cell.child(SharedString::from(number.to_string())), move || format!("chat-hunk-no-{which}-{number}")).into_any_element(),
            None => cell.into_any_element(),
        }
    };
    [side(row.and_then(|row| row.old), "old"), side(row.and_then(|row| row.new), "new")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(text: &str) -> Detail {
        Detail::Same(text.into())
    }
    fn gone(text: &str) -> Detail {
        Detail::Removed(text.into())
    }
    fn new(text: &str) -> Detail {
        Detail::Added(text.into())
    }
    fn both(old: usize, new: usize) -> Option<Numbers> {
        Some(Numbers { old: Some(old), new: Some(new) })
    }
    fn only_old(old: usize) -> Option<Numbers> {
        Some(Numbers { old: Some(old), new: None })
    }
    fn only_new(new: usize) -> Option<Numbers> {
        Some(Numbers { old: None, new: Some(new) })
    }

    #[test]
    fn a_line_that_was_put_in_has_a_new_number_only_and_one_that_was_taken_away_an_old_one_only() {
        let lines = [Detail::At(41), same("a41"), same("a42"), gone("old43"), new("new43"), new("extra43"), same("a44")];
        // The place is no row, and the numbers go on from it: the old file's count moves for what was there, the new file's for what is there now.
        assert_eq!(numbers(&lines, None), vec![both(41, 41), both(42, 42), only_old(43), only_new(43), only_new(44), both(44, 45)]);
    }

    #[test]
    fn the_lines_of_a_hunk_are_numbered_from_where_the_hunk_begins() {
        let lines = [gone("x"), new("y"), same("z")];
        assert_eq!(numbers(&lines, Some((30, 32))), vec![only_old(30), only_new(32), both(31, 33)]);
        // A place that is told among the lines is the place from there, whatever the hunk was given.
        let told = [new("y"), Detail::At(7), same("z")];
        assert_eq!(numbers(&told, Some((30, 32))), vec![only_new(32), both(7, 7)]);
    }

    #[test]
    fn a_change_with_no_place_has_no_numbers_and_no_gutter() {
        let lines = [Detail::File("a.rs".into()), same("a"), gone("b"), new("B")];
        let rows = numbers(&lines, None);
        assert_eq!(rows, vec![None, None, None, None], "a snippet has no place in its file");
        assert_eq!(digits(&rows), 0);
    }

    #[test]
    fn a_gap_moves_the_count_and_is_no_line_and_lines_that_were_not_counted_take_the_place_away() {
        let skipped = [Detail::At(10), new("n"), Detail::Skip(16), same("c"), gone("d")];
        assert_eq!(numbers(&skipped, None), vec![only_new(10), None, both(26, 27), only_old(27)]);
        // The words of a cut stand for the lines that were put in and taken away: a line is put in 3 and taken away 2 places on.
        let cut = [Detail::At(5), same("a"), Detail::Cut { added: 3, removed: 2, files: 0 }, same("b")];
        assert_eq!(numbers(&cut, None), vec![both(5, 5), None, both(8, 9)]);
        // Lines that are left out and not counted, and the name of the next file, leave no place to number from.
        for lost in [Detail::More(4), Detail::Left(4), Detail::File("b.rs".into())] {
            let rows = numbers(&[Detail::At(3), same("a"), lost.clone(), same("b"), new("c")], None);
            assert_eq!(rows[0], both(3, 3));
            assert!(rows[2..].iter().all(Option::is_none), "{lost:?}: what follows has no number");
        }
        // What a command printed moves nothing and has no number.
        let printed = [Detail::At(1), Detail::Output("p".into()), same("a")];
        assert_eq!(numbers(&printed, None), vec![None, both(1, 1)]);
    }

    #[test]
    fn the_columns_are_as_wide_as_the_widest_number_of_the_card_and_none_where_nothing_is_numbered() {
        assert_eq!(digits(&[]), 0);
        assert_eq!(digits(&[None, None]), 0);
        assert_eq!(digits(&[both(9, 9), only_new(8)]), 1);
        assert_eq!(digits(&[both(9, 10), only_old(3)]), 2);
        // The widest of either side sets the width of both.
        assert_eq!(digits(&[only_old(7), only_new(12_000)]), 5);
    }

    #[test]
    fn numbers_cannot_run_over_whatever_the_place_is() {
        let lines = [Detail::At(usize::MAX), same("a"), same("b"), Detail::Skip(usize::MAX), new("c")];
        let rows = numbers(&lines, None);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], both(usize::MAX, usize::MAX));
    }
}
