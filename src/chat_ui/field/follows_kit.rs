//! What the card does with the rows that the kit's text area laid the words out in (`rows_planned`): the row only while the kit has the words in one row, the stacked card in the very next frame after it has
//! them in more, and no going back and forth at the edge of a line, whether the line grows or shrinks.

use super::*;

/// How wide the bar of the walks is.
const BAR: f32 = 700.0;
/// What the words of a walk ask of the row more with each letter.
const STEP: f32 = 9.0;
/// What the chip whole leaves the words in the walks: words that ask for less than this have all of it.
const WHOLE: f32 = 300.0;
/// What the chip cut down to its mark leaves them at the most: words that ask for more than this are no line of the row.
const MOST: f32 = 420.0;

/// A card whose estimate is `short` points short of what the kit's text area needs of a room to keep a line in one row (a negative number is an estimate that asks for more than the kit needs), and the frames
/// that it draws.
struct Walker {
    short: f32,
    kept: Option<Refusal>,
    last: Last,
}

impl Walker {
    fn new(short: f32) -> Self {
        Walker { short, kept: None, last: Last::default() }
    }

    /// The room that the bar gives words that ask `wanted`: all that the chip whole leaves, and where they ask for more the chip is cut to give them exactly that, to the most that it can.
    fn room(wanted: f32) -> f32 {
        wanted.clamp(WHOLE, MOST)
    }

    /// One frame of words that ask `wanted` of the row, planned as the window plans it (`rows_planned`, `shape`): what the card is, and how many rows the kit has the words in once it has laid them out. The stacked
    /// card has all its width for them, so the kit has them in one row there.
    fn frame(&mut self, wanted: f32) -> (Shape, usize) {
        let room = Self::room(wanted);
        let (rows, refused) = rows_planned(wanted <= room + EPS, wanted, BAR, self.last, self.kept);
        self.kept = refused;
        let now = shape(rows, false, Some(room));
        let kit_rows = if now == Shape::OneRow && wanted + self.short > room + EPS { REST_ROWS + 1 } else { REST_ROWS };
        self.last = Last { row: now == Shape::OneRow, kit_rows, wanted };
        (now, kit_rows)
    }

    /// The frames that words that ask `wanted` are drawn in until the kit has them in one row, as the window draws the frame after the one in which the kit wraps them.
    fn frames(&mut self, wanted: f32) -> Vec<(Shape, usize)> {
        let mut drawn = Vec::new();
        loop {
            let frame = self.frame(wanted);
            drawn.push(frame);
            if frame.1 <= REST_ROWS || drawn.len() > 4 {
                return drawn;
            }
        }
    }
}

/// Whether words that ask `wanted` are the row where the kit needs `short` points more than the card asks for them: where the bar can give them what they ask, and the kit is content with what it is given.
fn row_where_the_kit_agrees(wanted: f32, short: f32) -> bool {
    wanted <= Walker::room(wanted) + EPS && wanted + short <= Walker::room(wanted) + EPS
}

#[test]
fn the_shape_fed_with_the_rows_that_the_kit_laid_out_is_the_row_for_one_and_the_stacked_card_for_more() {
    for kit_rows in 0..=20 {
        for (attached, room) in [(false, Some(300.0)), (false, Some(TEXT_FLOOR)), (false, Some(TEXT_FLOOR - 1.0)), (false, None), (true, Some(300.0)), (true, None)] {
            let last = Last { row: true, kit_rows, wanted: 200.0 };
            let (rows, _) = rows_planned(true, 200.0, BAR, last, None);
            let row = kit_rows <= REST_ROWS && !attached && room.is_some_and(|room| room + EPS >= TEXT_FLOOR);
            assert_eq!(
                shape(rows, attached, room),
                if row { Shape::OneRow } else { Shape::Stacked },
                "the kit has the words in {kit_rows} rows, attached {attached}, room {room:?}"
            );
        }
    }
}

#[test]
fn the_rows_of_the_kit_count_only_where_the_frame_before_was_the_row_and_the_kit_laid_the_words_out() {
    // (the frame before was the row, the kit's rows in it, the card is refused the row now)
    let table = [(true, 0, false), (true, 1, false), (true, 2, true), (true, 7, true), (false, 1, false), (false, 2, false), (false, 20, false)];
    for (row, kit_rows, refused) in table {
        let (rows, kept) = rows_planned(true, 250.0, BAR, Last { row, kit_rows, wanted: 250.0 }, None);
        assert_eq!(kept.is_some(), refused, "the frame before was the row: {row}, the kit's rows: {kit_rows}");
        assert_eq!(rows > REST_ROWS, refused, "the frame before was the row: {row}, the kit's rows: {kit_rows}");
    }
    // The estimate that says more than one line is not made one line by the kit.
    for kit_rows in [0, 1, 2] {
        let (rows, _) = rows_planned(false, 250.0, BAR, Last { row: true, kit_rows, wanted: 250.0 }, None);
        assert_eq!(rows, REST_ROWS + 1, "the estimate says two lines, the kit's rows: {kit_rows}");
    }
}

#[test]
fn a_refusal_holds_for_words_that_ask_as_much_in_a_bar_as_wide_and_for_no_others() {
    let refusal = Refusal { wanted: 300.0, bar: 600.0 };
    for (wanted, bar, holds) in [
        (300.0, 600.0, true),
        (340.0, 600.0, true),
        (300.0, 480.0, true),
        (340.0, 360.0, true),
        (299.0, 600.0, false),
        (250.0, 480.0, false),
        (300.0, 601.0, false),
        (400.0, 900.0, false),
    ] {
        assert_eq!(refusal.holds(wanted, bar), holds, "words that ask {wanted} in a bar {bar} wide");
    }
    assert!(refusal.holds(300.0 - EPS / 2.0, 600.0), "a sum of fractions that comes to what was refused is what was refused");
    assert!(refusal.holds(300.0, 600.0 + BAR_NEAR / 2.0), "and a bar a fraction of a point wider is the same bar");
}

#[test]
fn a_refusal_is_kept_over_the_frames_of_the_same_words_and_let_go_when_they_say_less_or_the_bar_says_more() {
    let refused = rows_planned(true, 310.0, BAR, Last { row: true, kit_rows: 2, wanted: 310.0 }, None).1;
    assert!(refused.is_some(), "the kit wrapped the words in the row");
    // The frames that follow are the stacked card's: the kit has the words in one row there, and the estimate still says that they fit the row. The card does not go back to it.
    let mut kept = refused;
    for frame in 0..12 {
        let (rows, now) = rows_planned(true, 310.0, BAR, Last { row: false, kit_rows: 1, wanted: 310.0 }, kept);
        assert_eq!(shape(rows, false, Some(400.0)), Shape::Stacked, "frame {frame}: the same words are the stacked card in every frame, not the row in every other");
        kept = now;
    }
    // Words that say less are the estimate's again, and so are the same words in a wider bar; more words in a narrower bar are the kit's still.
    let was = Last { row: false, kit_rows: 1, wanted: 310.0 };
    assert_eq!(rows_planned(true, 300.0, BAR, was, kept).0, REST_ROWS, "fewer words in the same bar");
    assert_eq!(rows_planned(true, 310.0, BAR + 20.0, was, kept).0, REST_ROWS, "the same words in a wider bar");
    assert_eq!(rows_planned(true, 380.0, BAR - 20.0, was, kept).0, REST_ROWS + 1, "more words in a narrower bar");
}

#[test]
fn a_card_that_the_kit_wraps_in_the_row_is_the_stacked_one_in_the_next_frame_and_stays_so_while_the_line_grows_and_goes_back_where_it_went() {
    // The estimate is short of the kit by 4 points (it was, with the chip cut for the words) and by 1; where it is not short the kit never refuses anything, and where it asks for more it has room to spare.
    for short in [4.0f32, 1.0, 0.0, -3.0] {
        let mut walker = Walker::new(short);
        let lengths: Vec<f32> = (1..=60).map(|letters| 60.0 + STEP * letters as f32).collect();
        let mut settled: Vec<Shape> = Vec::new();
        for (growing, wanted) in lengths.iter().map(|wanted| (true, *wanted)).chain(lengths.iter().rev().map(|wanted| (false, *wanted))) {
            let way = if growing { "growing" } else { "shrinking" };
            let frames = walker.frames(wanted);
            let (last, rows) = *frames.last().expect("a frame was drawn");
            assert!(frames.len() <= 2, "{way}, words that ask {wanted}, short {short}: the kit has them in one row in the second frame at the latest, not in {frames:?}");
            assert_eq!(rows, REST_ROWS, "{way}, {wanted}, {short}: {frames:?}");
            assert_eq!(
                last == Shape::OneRow,
                row_where_the_kit_agrees(wanted, short),
                "{way}, words that ask {wanted}, short {short}: {frames:?}: the card is the row where the kit has the words in one row of what the bar gives them, and no other"
            );
            // The frame in which the kit wraps is the row's own, and the one after it is the stacked card.
            if frames.len() == 2 {
                assert_eq!((frames[0].0, frames[0].1 > REST_ROWS, frames[1].0), (Shape::OneRow, true, Shape::Stacked), "{way}, {wanted}, {short}: {frames:?}");
            }
            settled.push(last);
            // The frames that follow of the same words are the same: the card does not go back and forth.
            for _ in 0..6 {
                assert_eq!(walker.frame(wanted), (last, REST_ROWS), "{way}, {wanted}, {short}: the card is as it was in the frames that follow");
            }
        }
        let changes = settled.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert_eq!(changes, 2, "short {short}: the card is the row, then the stacked card, then the row again, in a line that grows and shrinks: two changes and no more ({settled:?})");
    }
}
