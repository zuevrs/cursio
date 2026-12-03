//! The folders that stay at the top of the Files tree while its rows scroll under them (b5188).
//!
//! A folder that is open and whose first row has gone up out of sight keeps one row at the top of the list, so that a person who is deep in `src/ui/` still reads where he is. The rows
//! stack the way the folders nest (a folder, the folder in it, the folder in that), at most seven of them and never more than two fifths of the list's height, and the last row of a
//! folder pushes its own sticky row up and out as it goes by. This file is the arithmetic only: it takes the depth of each row and whether it is an open folder, the scroll position and the
//! height of a row, and says which rows stick and how far down each one stands. `files_list::view` draws them.

/// What the stack needs to know of one row of the list, in the order the list has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// How many folders the row is inside of.
    pub depth: usize,
    /// The row is a folder that is open.
    pub open_folder: bool,
}

/// One row that sticks: which row of the list it is, and where its top stands, in points from the top of the list. That is the place that it has in the stack (its number in the stack times
/// the height of a row) or higher, where the end of its own folder is pushing it up and out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuck {
    pub index: usize,
    pub top: f32,
}

/// The most rows that stick at once.
pub const MOST_ROWS: usize = 7;

/// The most of the list's height that the stack may take.
pub const MOST_OF_THE_LIST: f32 = 0.4;

/// How far down the list a row's own place is, on the screen in the list's own points, never less than a half point from the row that is just under the stack: below that the row is at
/// the place that it would have anyway and is not stuck.
const SAME_PLACE: f32 = 0.5;

/// The row that has the one at `at` among the folders it is in: the nearest row above it that is less deep.
fn parent_of(lines: &[Line], at: usize) -> Option<usize> {
    let depth = lines.get(at)?.depth;
    (0..at).rev().find(|&above| lines[above].depth < depth)
}

/// The last row that is inside the folder at `at` (the folder's own row when it has nothing in it): the rows after a folder are in it for as long as they are deeper.
fn last_inside(lines: &[Line], at: usize) -> usize {
    let Some(line) = lines.get(at) else { return at };
    lines.iter().enumerate().skip(at + 1).find(|(_, row)| row.depth <= line.depth).map_or(lines.len().saturating_sub(1), |(ix, _)| ix - 1)
}

/// Which row of the stack a row of the list stands under: the one of the folders `under` is in that comes right after `stuck` (the folder that already sticks above it), the outermost one when
/// nothing sticks yet. `under` itself when it is in no folder that is not stuck already; none when `stuck` is not one of the folders it is in.
fn outermost_not_stuck(lines: &[Line], under: usize, stuck: Option<usize>) -> Option<usize> {
    let (mut row, mut up) = (under, parent_of(lines, under));
    while let Some(parent) = up {
        if Some(parent) == stuck {
            return Some(row);
        }
        row = parent;
        up = parent_of(lines, row);
    }
    stuck.is_none().then_some(row)
}

/// Where the top of a sticky row stands when it is `place` points down the stack: there, unless the last row of its folder comes by within one row's height of the place, which pushes the row
/// up by as much as the folder's end has come into its way.
fn pushed_up(last: usize, pitch: f32, scroll_top: f32, place: f32) -> f32 {
    let end = last as f32 * pitch - scroll_top + pitch;
    if place + pitch > end && place <= end { end - pitch } else { place }
}

/// The rows that stick when the list is scrolled `scroll_top` points (how far its first row is above the top of the list), `viewport` points tall, with `pitch` points to a row.
/// The first row that sticks is the outermost folder that the row at the top is in; the next is the row under it among that row's own folders, and so on, each row of the stack taking the
/// place of the next row under it. None at the very top of the list, where nothing has scrolled out of sight.
pub fn stack(lines: &[Line], scroll_top: f32, viewport: f32, pitch: f32) -> Vec<Stuck> {
    if scroll_top <= 0.0 || viewport <= 0.0 || pitch <= 0.0 || lines.is_empty() {
        return Vec::new();
    }
    let mut stuck: Vec<Stuck> = Vec::new();
    let mut taken = 0.0f32;
    let mut above = None::<usize>;
    while stuck.len() < MOST_ROWS {
        let seen = ((scroll_top + taken) / pitch).floor();
        if seen < 0.0 || seen as usize >= lines.len() {
            break;
        }
        let under = seen as usize;
        let Some(row) = outermost_not_stuck(lines, under, above) else { break };
        if row == under {
            // The row that is right under the stack is itself what is there: it sticks only when it is an open folder that has been scrolled a little past its own place.
            let at_its_place = (scroll_top - (row as f32 * pitch - taken)).abs() < SAME_PLACE;
            if !lines[row].open_folder || at_its_place {
                break;
            }
        }
        stuck.push(Stuck { index: row, top: pushed_up(last_inside(lines, row), pitch, scroll_top, taken) });
        taken += pitch;
        above = Some(row);
    }
    let room = viewport * MOST_OF_THE_LIST;
    if let Some(too_far) = stuck.iter().position(|row| row.top + pitch > room) {
        stuck.truncate(too_far);
    }
    stuck
}

/// How far down the list the rows under the stack begin to show: the foot of the last row that sticks (not the foot of the places of the stack, a row that is pushed up has its foot higher).
pub fn foot(stuck: &[Stuck], pitch: f32) -> f32 {
    stuck.last().map_or(0.0, |last| (last.top + pitch).max(0.0))
}

/// How many rows of the top of the list are kept free for a row that is walked to, so that it does not come to rest under the folders that stick for it, as Cursor's tree does when it walks to a row
/// (it leaves a row for each folder that the row is in, and no more than two fifths of the list): one for each folder the row is in, at most seven, at most what two fifths of the list holds.
pub fn kept_free(depth: usize, viewport: f32, pitch: f32) -> usize {
    let room = if viewport > 0.0 && pitch > 0.0 { (viewport * MOST_OF_THE_LIST / pitch).floor() as usize } else { MOST_ROWS };
    depth.min(MOST_ROWS).min(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PITCH: f32 = 10.0;
    const VIEW: f32 = 100.0;

    /// A tree of three folders at the first level and two in the first of them, as a list of rows would hold it:
    ///   0 src            open
    ///   1   ui           open
    ///   2     a.rs
    ///   3     b.rs
    ///   4     c.rs
    ///   5   model        open
    ///   6     x.rs
    ///   7     y.rs
    ///   8 tests          open
    ///   9   t1.rs
    ///  10 README         (a file)
    fn tree() -> Vec<Line> {
        let folder = |depth| Line { depth, open_folder: true };
        let file = |depth| Line { depth, open_folder: false };
        vec![folder(0), folder(1), file(2), file(2), file(2), folder(1), file(2), file(2), folder(0), file(1), file(0)]
    }

    fn at(stuck: &[Stuck]) -> Vec<(usize, f32)> {
        stuck.iter().map(|row| (row.index, row.top)).collect()
    }

    #[test]
    fn nothing_sticks_at_the_top_of_the_list() {
        assert_eq!(stack(&tree(), 0.0, VIEW, PITCH), []);
        assert_eq!(stack(&tree(), -4.0, VIEW, PITCH), []);
        // Nothing to draw it in, nothing to draw it from.
        assert_eq!(stack(&tree(), 20.0, 0.0, PITCH), []);
        assert_eq!(stack(&tree(), 20.0, VIEW, 0.0), []);
        assert_eq!(stack(&[], 20.0, VIEW, PITCH), []);
    }

    #[test]
    fn the_folders_a_row_is_in_stick_from_the_outermost_inward() {
        // The list is scrolled to its third row: `a.rs` is at the top, in `ui`, in `src`.
        assert_eq!(at(&stack(&tree(), 20.0, VIEW, PITCH)), [(0, 0.0), (1, 10.0)]);
        // At `c.rs` it is the same two: `model` is the next row under them and sits at its own place, so it is not stuck yet.
        assert_eq!(at(&stack(&tree(), 40.0, VIEW, PITCH)), [(0, 0.0)]);
    }

    #[test]
    fn a_folder_sticks_once_it_is_a_little_past_its_own_place() {
        // `model` (row 5) is at the place under the stack when the list is at 40: it is not stuck; five points further it is.
        assert_eq!(at(&stack(&tree(), 40.0, VIEW, PITCH)), [(0, 0.0)]);
        assert_eq!(at(&stack(&tree(), 45.0, VIEW, PITCH)), [(0, 0.0), (5, 10.0)]);
    }

    #[test]
    fn the_end_of_a_folder_pushes_its_row_up_and_out_as_it_goes_by() {
        // At 65 the last row of `model` (row 7) is 15 points down, 5 under the place of `model` in the stack: `model` is pushed up by five.
        assert_eq!(at(&stack(&tree(), 65.0, VIEW, PITCH)), [(0, 0.0), (5, 5.0)]);
        // And `src` itself is pushed up when its last row (row 7 as well) is within a row of its place: at 75 its foot is at 5.
        let late = stack(&tree(), 75.0, VIEW, PITCH);
        assert_eq!(late[0].index, 0);
        assert!(late[0].top < 0.0, "the first row is pushed up out of the list: {late:?}");
    }

    #[test]
    fn a_folder_that_is_shut_or_a_file_never_sticks() {
        // `ui` is shut: a row with nothing under it. It stands right under the stack when the list is scrolled one point, and it does not stick.
        let folder = |depth, open_folder| Line { depth, open_folder };
        let rows = vec![folder(0, true), folder(1, false), folder(1, true), folder(2, false), folder(2, false), folder(1, false)];
        assert_eq!(at(&stack(&rows, 1.0, VIEW, PITCH)), [(0, 0.0)]);
        // A list of files only has nothing to stick.
        let flat: Vec<Line> = (0..30).map(|_| folder(0, false)).collect();
        assert_eq!(stack(&flat, 100.0, VIEW, PITCH), []);
    }

    #[test]
    fn at_most_seven_rows_stick() {
        // Nine folders, each in the one before it, and a file at the bottom.
        let mut rows: Vec<Line> = (0..9).map(|depth| Line { depth, open_folder: true }).collect();
        rows.extend((0..30).map(|_| Line { depth: 9, open_folder: false }));
        let stuck = stack(&rows, 200.0, 2000.0, PITCH);
        assert_eq!(stuck.len(), MOST_ROWS);
        assert_eq!(stuck.iter().map(|row| row.index).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_stack_takes_two_fifths_of_the_list_at_most() {
        let mut rows: Vec<Line> = (0..9).map(|depth| Line { depth, open_folder: true }).collect();
        rows.extend((0..30).map(|_| Line { depth: 9, open_folder: false }));
        // A list of 100 points holds 40 for the stack: rows that end at 10, 20, 30 and 40 are four, and the fifth would end at 50.
        let stuck = stack(&rows, 200.0, 100.0, PITCH);
        assert_eq!(stuck.len(), 4, "{stuck:?}");
    }

    #[test]
    fn the_foot_is_where_the_last_row_that_sticks_ends() {
        assert_eq!(foot(&[], PITCH), 0.0);
        assert_eq!(foot(&stack(&tree(), 20.0, VIEW, PITCH), PITCH), 20.0);
        // A row that is pushed up ends higher than its place does.
        assert_eq!(foot(&stack(&tree(), 65.0, VIEW, PITCH), PITCH), 15.0);
    }

    #[test]
    fn a_row_walked_to_keeps_one_row_free_for_each_folder_it_is_in_and_no_more_than_may_stick() {
        // `b.rs` is in `ui`, in `src`: two rows are kept free, and two rows are what stick when it is the first row under them (the list is at 10, its own row being the fourth, at 30, less the two).
        assert_eq!(kept_free(tree()[3].depth, VIEW, PITCH), 2);
        assert_eq!(stack(&tree(), 10.0, VIEW, PITCH).len(), 2);
        // A row of the first level is in no folder.
        assert_eq!(kept_free(0, VIEW, PITCH), 0);
        // A deep row keeps the two fifths of a list of 100 points (four rows of ten), and seven in a tall one.
        assert_eq!(kept_free(9, VIEW, PITCH), 4);
        assert_eq!(kept_free(9, 2000.0, PITCH), MOST_ROWS);
        // A list that has not been drawn yet has no height to take two fifths of.
        assert_eq!(kept_free(3, 0.0, PITCH), 3);
        assert_eq!(kept_free(30, 0.0, PITCH), MOST_ROWS);
    }
}
