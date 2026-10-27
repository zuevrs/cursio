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
fn a_starfall_head_flies_to_the_left_about_three_cells_in_a_tenth_of_a_second_as_in_the_video() {
    // measure.tsv: the shift of the rows between frames of a tenth of a second is -3 cells at the most (31 of 52 moving pairs; -2 and -4 are the next).
    let mut shifts = Vec::new();
    for k in 0..400 {
        let t = k as f32 / 30.0;
        for row in 0..ROWS {
            if let (Some(a), Some(b)) = (head_of(Show::Starfall, 5, t, row), head_of(Show::Starfall, 5, t + 0.1, row)) {
                if a.abs_diff(b) <= 6 {
                    shifts.push(b as i32 - a as i32);
                }
            }
        }
    }
    assert!(shifts.len() >= 30, "heads are seen in {} pairs of frames", shifts.len());
    shifts.sort_unstable();
    let median = shifts[shifts.len() / 2];
    assert!((-4..=-2).contains(&median), "the median shift in a tenth of a second is {median} cells, the video's is -3");
    assert!(shifts.iter().filter(|&&shift| shift > 0).count() * 10 < shifts.len(), "a head does not fly to the right");
}

#[test]
fn a_starfall_tail_is_half_as_bright_four_cells_behind_its_head_and_goes_on_thin_to_the_right() {
    // measure.tsv: the mean tail of 37 heads, as a share of the head: 1.0, 0.92, 0.78, 0.68, 0.60 ... 0.40 at ten cells, 0.28 at twenty, on a ground of
    // about a fifth. Over the ground of ours (a twentieth to a fifth) the same shape reads a little lower.
    let (mut near, mut far, mut seen) = (0.0_f32, 0.0_f32, 0);
    for k in 0..1_200 {
        let t = k as f32 / 30.0;
        for row in 0..ROWS {
            if let Some(col) = head_of(Show::Starfall, 5, t, row) {
                if col + 14 < COLS {
                    let picture = frame(Show::Starfall, 5, t, COLS);
                    let head = picture.at(col, row);
                    near += picture.at(col + 4, row) / head;
                    far += picture.at(col + 12, row) / head;
                    seen += 1;
                }
            }
        }
    }
    assert!(seen >= 20, "{seen} heads with room for a tail");
    let (near, far) = (near / seen as f32, far / seen as f32);
    assert!((0.40..=0.70).contains(&near), "four cells behind the head the light is {near} of it, the video's is 0.60");
    assert!((0.15..=0.45).contains(&far), "twelve cells behind it is {far}, the video's is about 0.37");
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
