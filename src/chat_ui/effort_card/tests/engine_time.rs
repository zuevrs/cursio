//! The show between two ticks (`build41_effort_show_polish`, e1): the picture that the window gets at a moment is a pure function of the kind, the
//! seed and the time, it is the mix of the two ticks that the moment falls between, and no cell jumps whatever the pace of the frames. The old
//! engine drew the picture of a tick and held it for a twelfth of a second, so a comet's head moved a whole cell at once.

use crate::chat_ui::effort_card::engine::{LEAST_COLS, MOST_COLS, ROWS, STILL_T, TICKS_A_SECOND, frame, frame_at};
use crate::vendors::effort_look::Show;

const COLS: usize = 33;

#[test]
fn a_seed_and_a_time_give_the_same_picture_every_time_for_every_kind_also_between_ticks() {
    for show in Show::ALL {
        for seed in [1_u64, 41, 9_000] {
            for t in [0.0_f32, 0.01, 0.0417, 0.5, 1.999, 2.0, 7.31, 600.07, 86_400.5] {
                assert_eq!(frame_at(show, seed, t, COLS), frame_at(show, seed, t, COLS), "{show:?} seed {seed} at {t} s");
            }
        }
    }
}

#[test]
fn every_light_is_between_off_and_full_at_every_moment_and_the_count_of_cells_is_bounded() {
    for show in Show::ALL {
        for cols in [0_usize, 9, 10, 33, 48, 400] {
            for k in 0..120 {
                let t = k as f32 * 0.0731;
                let picture = frame_at(show, 7, t, cols);
                assert!((LEAST_COLS..=MOST_COLS).contains(&picture.cols), "{show:?} asked {cols} columns and drew {}", picture.cols);
                assert_eq!(picture.light.len(), picture.cols * ROWS, "{show:?}: a cell for each place and no more");
                assert!(picture.light.iter().all(|light| (0.0..=1.0).contains(light)), "{show:?} at {t} s: a light out of 0 to 1");
                assert!((0.0..=1.0).contains(&picture.head), "{show:?} at {t} s: the glow of the head is out of 0 to 1: {}", picture.head);
            }
        }
    }
}

#[test]
fn a_whole_tick_is_the_picture_of_that_tick_and_the_middle_of_two_is_their_mean() {
    let tick = 1.0 / TICKS_A_SECOND as f32;
    for show in Show::ALL {
        for k in [0_u32, 1, 5, 24, 71] {
            let t = k as f32 * tick;
            assert_eq!(frame_at(show, 3, t, COLS).light, frame(show, 3, k, COLS).light, "{show:?} at tick {k}");
            let (a, b, middle) = (frame(show, 3, k, COLS), frame(show, 3, k + 1, COLS), frame_at(show, 3, t + tick / 2.0, COLS));
            for ((from, to), now) in a.light.iter().zip(&b.light).zip(&middle.light) {
                assert!((now - (from + to) / 2.0).abs() < 1e-3, "{show:?} between tick {k} and the next: {now} is not the mean of {from} and {to}");
            }
        }
    }
}

#[test]
fn the_still_moment_is_a_whole_tick_so_that_a_still_picture_is_the_picture_of_one_tick() {
    let ticks = STILL_T * TICKS_A_SECOND as f32;
    assert_eq!(ticks, ticks.floor(), "{ticks} ticks");
}

#[test]
fn no_cell_changes_by_more_than_a_twentieth_in_a_240th_of_a_second_so_nothing_steps_at_the_pace_of_the_frames() {
    // A cell can go from off to the full between two ticks (a twelfth of a second) and no faster, so in a 240th of a second it moves by a twentieth
    // at the most. The old engine moved it by the whole of that in the one frame that crossed a tick.
    let step = 1.0 / 240.0;
    for show in Show::ALL {
        for seed in [2_u64, 41] {
            let mut last = frame_at(show, seed, 0.0, COLS);
            let mut worst = 0.0_f32;
            for k in 1..=1_440 {
                let now = frame_at(show, seed, k as f32 * step, COLS);
                for (before, after) in last.light.iter().zip(&now.light) {
                    worst = worst.max((after - before).abs());
                }
                assert!((now.head - last.head).abs() <= 0.0501, "{show:?}: the head's glow steps at {k}");
                last = now;
            }
            assert!(worst <= 0.0501, "{show:?} seed {seed}: a cell changed by {worst} in a 240th of a second");
        }
    }
}

#[test]
fn a_show_at_a_time_before_it_began_is_its_first_picture() {
    for show in Show::ALL {
        assert_eq!(frame_at(show, 5, -3.0, COLS), frame(show, 5, 0, COLS), "{show:?}");
    }
}
