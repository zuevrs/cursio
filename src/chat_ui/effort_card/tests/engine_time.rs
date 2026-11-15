//! The show in time (`build41_effort_show_polish`, e1 and e3): the picture that the window gets at a moment is a pure function of the kind, the
//! seed and the time, every kind is a continuous function of the time (a head, a sprite or a wave stands between the cells and gives each a share
//! of its light), and no cell jumps whatever the pace of the frames. The old engine drew the picture of a tick and held it for a twelfth of a
//! second, so a comet's head moved a whole cell at once.

use crate::chat_ui::effort_card::engine::{LEAST_COLS, MOST_COLS, ROWS, STILL_T, frame};
use crate::vendors::effort_look::Show;

const COLS: usize = 44;

/// The most that a cell may change in a 240th of a second: from off to the full in two frames of a display of 60 hertz at the fastest.
const STEP_LIMIT: f32 = 0.12;
/// The most that the glow of the head may change in the same time: it rises in a few hundredths of a second and never steps.
const HEAD_LIMIT: f32 = 0.06;

#[test]
fn a_seed_and_a_time_give_the_same_picture_every_time_for_every_kind() {
    const TIMES: [f32; 9] = [0.0, 0.01, 0.0417, 0.5, 1.999, 2.0, 7.31, 600.07, 7_200.5];
    for show in Show::ALL {
        for seed in [1_u64, 41, 9_000] {
            // Asked in one order and then in the other, with another seed asked in between: a picture that kept anything of what was asked before would differ.
            let first: Vec<_> = TIMES.iter().map(|&t| frame(show, seed, t, COLS)).collect();
            for (&t, was) in TIMES.iter().zip(&first).rev() {
                let _ = frame(show, seed + 1, t, COLS);
                assert_eq!(&frame(show, seed, t, COLS), was, "{show:?} seed {seed} at {t} s");
            }
        }
    }
}

#[test]
fn every_light_is_between_off_and_full_at_every_moment_and_the_count_of_cells_is_bounded() {
    for show in Show::ALL {
        for cols in [0_usize, 9, 10, 33, 44, 48, 49, 400] {
            for k in 0..160 {
                let t = k as f32 * 0.0731;
                let picture = frame(show, 7, t, cols);
                assert!((LEAST_COLS..=MOST_COLS).contains(&picture.cols), "{show:?} asked {cols} columns and drew {}", picture.cols);
                assert_eq!(picture.light.len(), picture.cols * ROWS, "{show:?}: a cell for each place and no more");
                assert!(picture.light.len() <= MOST_COLS * ROWS, "the count of cells is bounded: {}", picture.light.len());
                assert!(picture.light.iter().all(|light| (0.0..=1.0).contains(light)), "{show:?} at {t} s: a light out of 0 to 1");
                assert!((0.0..=1.0).contains(&picture.head), "{show:?} at {t} s: the glow of the head is out of 0 to 1: {}", picture.head);
            }
        }
    }
}

#[test]
fn no_cell_changes_by_more_than_the_limit_in_a_240th_of_a_second_so_nothing_steps_at_the_pace_of_the_frames() {
    let step = 1.0 / 240.0;
    for show in Show::ALL {
        for seed in [2_u64, 41] {
            let mut last = frame(show, seed, 0.0, COLS);
            let mut worst = 0.0_f32;
            for k in 1..=2_880 {
                let now = frame(show, seed, k as f32 * step, COLS);
                for (before, after) in last.light.iter().zip(&now.light) {
                    worst = worst.max((after - before).abs());
                }
                assert!((now.head - last.head).abs() <= HEAD_LIMIT, "{show:?}: the glow of the head steps at {k}: {} to {}", last.head, now.head);
                last = now;
            }
            assert!(worst <= STEP_LIMIT, "{show:?} seed {seed}: a cell changed by {worst} in a 240th of a second");
        }
    }
}

#[test]
fn a_show_at_a_time_before_it_began_is_its_first_picture() {
    for show in Show::ALL {
        assert_eq!(frame(show, 5, -3.0, COLS), frame(show, 5, 0.0, COLS), "{show:?}");
    }
}

#[test]
fn every_kind_moves_within_a_quarter_of_a_second_and_lights_a_cell_to_the_full_within_six_seconds() {
    for show in Show::ALL {
        let first = frame(show, 5, STILL_T, COLS);
        let moved = (1..=15).any(|k| frame(show, 5, STILL_T + k as f32 / 60.0, COLS) != first);
        assert!(moved, "{show:?} stands still for a quarter of a second");
        let peak = (0..720).flat_map(|k| frame(show, 5, k as f32 / 120.0, COLS).light).fold(0.0_f32, f32::max);
        assert!(peak >= 0.95, "{show:?} never lights a cell to the full in six seconds: {peak}");
    }
}

#[test]
fn a_kind_is_never_dark_nor_flooded_at_any_moment() {
    // The mean light of the grid says how much of the track is lit: a show that goes dark between its figures, or fills the track, is no show.
    for show in Show::ALL {
        for k in 0..300 {
            let picture = frame(show, 9, k as f32 * 0.07, COLS);
            let mean = picture.light.iter().sum::<f32>() / picture.light.len() as f32;
            assert!((0.04..=0.75).contains(&mean), "{show:?} at {} s: the mean light is {mean}", k as f32 * 0.07);
        }
    }
}

#[test]
fn two_panes_do_not_play_in_step_for_the_kinds_that_have_a_seed() {
    for show in [Show::Comet, Show::Critters, Show::Starfall, Show::Orbit, Show::Glyphs, Show::Bars] {
        assert!((0..24).any(|k| frame(show, 3, k as f32 / 12.0, COLS) != frame(show, 4, k as f32 / 12.0, COLS)), "{show:?}: two seeds give one picture");
    }
}

#[test]
fn no_two_kinds_draw_the_same_picture_at_any_of_forty_moments() {
    for k in 0..40 {
        let t = 0.4 + k as f32 * 0.37;
        let pictures: Vec<Vec<f32>> = Show::ALL.iter().map(|&show| frame(show, 5, t, COLS).light).collect();
        for (a, first) in pictures.iter().enumerate() {
            for (b, second) in pictures.iter().enumerate().skip(a + 1) {
                assert_ne!(first, second, "{:?} and {:?} draw the same picture at {t} s", Show::ALL[a], Show::ALL[b]);
            }
        }
    }
}

#[test]
fn the_kinds_have_figures_that_are_their_own_and_not_one_thing_in_nine_colours() {
    // How the light of a kind is spread over the rows and over the columns is its signature: two kinds that spread it alike are told apart by
    // nothing but their colour. The spread is the mean over three seconds of the light in each row and in each third of the track.
    let signature = |show: Show| -> Vec<f32> {
        let mut rows = [0.0_f32; ROWS];
        let mut thirds = [0.0_f32; 3];
        let mut busy = 0.0_f32;
        let moments = 360;
        for k in 0..moments {
            let picture = frame(show, 5, k as f32 / 120.0, COLS);
            for col in 0..COLS {
                for (row, sum) in rows.iter_mut().enumerate() {
                    *sum += picture.at(col, row);
                    thirds[col * 3 / COLS] += picture.at(col, row);
                }
            }
            busy += picture.light.iter().filter(|&&light| light > 0.6).count() as f32;
        }
        let all = (moments * COLS * ROWS) as f32;
        rows.iter().map(|sum| sum / all * ROWS as f32).chain(thirds.iter().map(|sum| sum / all * 3.0)).chain([busy / all]).collect()
    };
    let signatures: Vec<Vec<f32>> = Show::ALL.iter().map(|&show| signature(show)).collect();
    for (a, first) in signatures.iter().enumerate() {
        for (b, second) in signatures.iter().enumerate().skip(a + 1) {
            let apart: f32 = first.iter().zip(second).map(|(x, y)| (x - y).abs()).sum();
            assert!(apart > 0.05, "{:?} and {:?} spread their light alike (apart by {apart})", Show::ALL[a], Show::ALL[b]);
        }
    }
}

#[test]
fn the_end_that_is_the_handles_is_brighter_than_the_far_end_for_the_kinds_that_run_to_it() {
    for show in [Show::Comet, Show::Wave, Show::Pulse, Show::Starfall, Show::Bars, Show::Orbit, Show::Critters] {
        // Over seconds of pictures, so that no passing figure is missed at the one moment.
        let mut far = 0.0;
        let mut near = 0.0;
        for k in 0..360 {
            let picture = frame(show, 9, k as f32 / 60.0, COLS);
            for row in 0..ROWS {
                far += (0..COLS / 3).map(|col| picture.at(col, row)).sum::<f32>();
                near += (COLS - COLS / 3..COLS).map(|col| picture.at(col, row)).sum::<f32>();
            }
        }
        assert!(near > far, "{show:?}: the third at the handle ({near}) is not brighter than the far third ({far})");
    }
}

#[test]
fn the_scan_has_its_bar_in_the_middle_of_the_track_at_the_still_moment() {
    let picture = frame(Show::Scan, 5, STILL_T, COLS);
    let brightest = (0..COLS).max_by(|&a, &b| picture.at(a, 1).total_cmp(&picture.at(b, 1))).expect("a column");
    assert!((COLS / 4..COLS * 3 / 4).contains(&brightest), "the bar of the still picture stands at column {brightest} of {COLS}");
}
