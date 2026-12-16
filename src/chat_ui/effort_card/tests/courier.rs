//! The courier, the show of Hermes Agent (b2795): a messenger flies along one row of the track, leaves a line of light behind it, and lands a letter at the handle. What is pinned here is
//! arithmetic: the picture is a function of the seed and the time, it stays on the track at every width, two panes do not fly in step, it runs to the handle, and the still moment (where motion
//! is off: the card's clock stands at `STILL_T`, `rhythm::ShowClock`) is a picture of the show and not an empty track. How it looks (a colour, a size, how many cells) is for a person to judge and no test's.

use crate::chat_ui::effort_card::engine::{LEAST_COLS, MOST_COLS, ROWS, STILL_T, frame};
use crate::vendors::effort_look::Show;

const COLS: usize = 44;

#[test]
fn the_courier_is_a_function_of_the_seed_and_the_time_and_two_panes_do_not_fly_in_step() {
    for seed in [1_u64, 41, 9_000] {
        for t in [0.0_f32, 0.3, STILL_T, 3.77, 600.07] {
            // Asked with another seed in between: a picture that kept anything of what was asked before would differ.
            let first = frame(Show::Courier, seed, t, COLS);
            let _ = frame(Show::Courier, seed + 1, t, COLS);
            assert_eq!(frame(Show::Courier, seed, t, COLS), first, "seed {seed} at {t} s");
        }
    }
    assert!((0..40).any(|k| frame(Show::Courier, 3, k as f32 / 8.0, COLS) != frame(Show::Courier, 4, k as f32 / 8.0, COLS)), "two seeds give one picture");
}

#[test]
fn the_courier_stays_on_the_track_at_every_width_the_narrowest_included() {
    for cols in LEAST_COLS..=MOST_COLS {
        for seed in [2_u64, 77] {
            for k in 0..400 {
                let picture = frame(Show::Courier, seed, k as f32 * 0.043, cols);
                assert_eq!(picture.cols, cols, "the track keeps the width it was asked for");
                assert_eq!(picture.light.len(), cols * ROWS, "a cell for each place of the track and none beyond it");
                assert!(picture.light.iter().all(|light| light.is_finite() && (0.0..=1.0).contains(light)), "{cols} columns, seed {seed}, moment {k}: a light out of 0 to 1");
                assert!((0.0..=1.0).contains(&picture.head), "{cols} columns, seed {seed}, moment {k}: the glow of the head is out of 0 to 1");
            }
        }
    }
}

#[test]
fn the_courier_runs_to_the_handle_so_the_handles_end_of_the_track_has_more_light_than_the_far_end_over_the_laps() {
    for seed in [5_u64, 9, 31] {
        let (mut far, mut near) = (0.0_f32, 0.0_f32);
        for k in 0..720 {
            let picture = frame(Show::Courier, seed, k as f32 / 60.0, COLS);
            for row in 0..ROWS {
                far += (0..COLS / 4).map(|col| picture.at(col, row)).sum::<f32>();
                near += (COLS - COLS / 4..COLS).map(|col| picture.at(col, row)).sum::<f32>();
            }
        }
        assert!(near > far, "seed {seed}: the quarter at the handle ({near}) has no more light than the far quarter ({far})");
    }
}

#[test]
fn the_still_moment_is_a_picture_of_the_show_and_not_an_empty_track_for_any_seed_and_width() {
    // The faint light of the ground and of the lone cells that every kind has never reaches half (the ground is at most 0.16 here and a lone cell is lit to 0.35 at the most: the two together are 0.45), so a
    // cell that is lit past it is the figure: the courier in flight, or its letter.
    for cols in [LEAST_COLS, 24, COLS, MOST_COLS] {
        for seed in 0..40_u64 {
            let peak = frame(Show::Courier, seed, STILL_T, cols).light.iter().copied().fold(0.0_f32, f32::max);
            assert!(peak > 0.5, "{cols} columns, seed {seed}: nothing but the ground is lit at the still moment ({peak})");
        }
    }
}
