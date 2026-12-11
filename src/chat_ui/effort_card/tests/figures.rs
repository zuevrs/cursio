//! The figures of the nine kinds, pinned to what the post's video shows where it has the same figure (`build64_effort_show_details`, s6; the numbers are
//! `measure.tsv`, `starfall_*`, from `tools/starfall_cells.py`).

use crate::chat_ui::effort_card::engine::{ROWS, frame};
use crate::vendors::effort_look::Show;

const COLS: usize = 44;

/// The column of the head of a streak in `row`, where there is one: a cell at nearly the full light with a dark left neighbour and a tail that holds to
/// its right (a sparkle has its neighbours lit on both sides and a lone cell has none, so neither is taken for a head).
fn head_of(show: Show, seed: u64, t: f32, row: usize) -> Option<usize> {
    let picture = frame(show, seed, t, COLS);
    (2..COLS - 8).find(|&col| {
        let here = picture.at(col, row);
        here >= 0.9 && picture.at(col - 1, row) < 0.6 && (1..=6).all(|k| picture.at(col + k, row) >= 0.3)
    })
}

#[test]
fn starfall_has_a_streak_in_the_air_most_of_the_time_and_never_a_head_for_each_row_at_once() {
    // The video: 1.9 heads at a frame on the average, found as it is found here (a cell at the full light with a tail, 10 frames a second of it).
    // A head that stands between two cells is not found, so the mean here reads a little under the true count of two or three.
    let mut total = 0;
    let frames = 600;
    for k in 0..frames {
        let t = k as f32 / 30.0;
        let heads = (0..ROWS).filter(|&row| head_of(Show::Starfall, 7, t, row).is_some()).count();
        assert!(heads < ROWS, "a head in every row at {t} s");
        total += heads;
    }
    let mean = total as f32 / frames as f32;
    assert!((0.5..=3.0).contains(&mean), "{mean} heads found at a frame on the average, the video's is 1.9");
}
