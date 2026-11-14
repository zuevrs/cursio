//! The fill of the effort track as a field of small characters (`design49_effort_ascii_track`, the owner's words of 2026-11-14: the part of a
//! slider that is left of the handle is a strip made of two rows of characters that thicken towards the handle, and when the level changes the
//! characters roll through their ramp and settle at the new place). This file is the field and its change as arithmetic: a number of columns, a
//! fill and a seed go in, a grid of characters comes out, and the same numbers give the same grid on every machine. It has no window and no
//! clock in it (`paint` draws the grid and `card` says which moment of a change is drawn), so every number of it is pinned by a test.
//!
//! THE SETTLED FIELD (`cells`). The track has `cols` columns and `rows` rows of cells (the card draws two rows, the second a half column to the right
//! of the first so that the field looks woven). The fill reaches `fill_to`, 0 to 1 of the track; a cell left of the handle has a character whose WEIGHT
//! rises with the cell's way along the fill: the far end is blank with a few specks, the middle is strokes, and the cells next to the handle are all
//! of the heaviest. The way along is measured over the fill and not over the track, so a fill that is short is as full of gradient as a long one, and the
//! characters of a cell move up and down the ramp as the handle moves. A little noise of the seed (never the same for two cells) keeps the field from
//! being a ruled scale. A cell that is right of the handle is blank.
//!
//! A CHANGE OF LEVEL (`frame`). The settled field of the old fill and the one of the new fill are two grids of the same cells. For `DURATION` after a
//! change each cell that is not the same in both steps through its ramp, one character at a time, from the old to the new (up for a cell that is
//! coming in, down for one that thins out because the handle has left it), and begins after a delay that grows with its distance from the NEW handle
//! (`delay`: the cells next to the new handle begin first and the front of the change runs away from it; the distance is measured over the farthest cell
//! that changes, so a long move and a short one both sweep what they change in the same time). A cell takes a step every `STEP` and hurries (never under
//! `MIN_STEP`) only if it begins so late that it would not be in place by `LAND`. At `DURATION` the frame is the settled field, and at 0 it is the old one:
//! no cell ever steps away from where it is going, so the change is a settling and not a flicker, and a field that is not changing is one still grid that
//! asks for no frame.

use super::engine::unit;
use crate::vendors::effort_look::Ramp;

/// A grid of characters, row by row (`grid[row][col]`): a space is a cell with nothing in it.
pub type Grid = Vec<Vec<char>>;

/// How many rows of characters the track has.
pub const ROWS: usize = 2;
/// How long a change of level takes to settle, in seconds. The last cell is in place by then.
pub const DURATION: f32 = 0.65;
/// How long one step of a ramp takes for a cell, in seconds, and the least it may take when a cell begins so late that it has to hurry to be in place.
const STEP: f32 = 0.05;
const MIN_STEP: f32 = 0.03;
/// The time by which every cell is in place, a little before `DURATION`, so that the last character does not come with the jump to the settled field.
const LAND: f32 = DURATION - 0.01;
/// How late the farthest cell of the change begins, in seconds, and how far each cell's own beginning may be off the line that goes with its distance, so
/// that the front of the change is not a ruled one.
const SPREAD: f32 = 0.30;
const JITTER: f32 = 0.06;
/// The longest ramp the times above are made for: the latest cell to begin (`SPREAD` and `JITTER`) can still take this many steps of `MIN_STEP` and be in
/// place by `LAND`.
pub const MOST_LEVELS: usize = 7;
const _: () = assert!(SPREAD + JITTER + MOST_LEVELS as f32 * MIN_STEP <= LAND, "the latest beginning and the most steps must fit in the time of a change");
/// How steeply the weight of the characters rises towards the handle: over 1 so that the far half of the fill is thin and the weight gathers at the
/// handle, and how much it is lifted so that the last tenth of the fill is the heaviest character all the way.
const RISE: f32 = 1.5;
const LIFT: f32 = 1.12;
/// How far a cell's weight may be off the line of the rise, in shares of the whole ramp: wide where the fill is thin and narrow at the handle.
const WOBBLE_FAR: f32 = 0.46;
const WOBBLE_NEAR: f32 = 0.12;
/// The streams of the seed: one for each thing that is made of it.
const STREAM_WEIGHT: u64 = 90;
const STREAM_BEGIN: u64 = 91;

/// A fill as the number the field takes it for: 0 for what is not a number or is under 0, 1 for what is over.
fn clean(fill_to: f32) -> f32 {
    if fill_to.is_nan() { 0.0 } else { fill_to.clamp(0.0, 1.0) }
}

/// Where the middle of the cell at `col`, `row` stands, in columns from the left end of the track: the second row stands half a column to the right.
pub fn middle(col: usize, row: usize) -> f32 {
    col as f32 + 0.5 + if row % 2 == 1 { 0.5 } else { 0.0 }
}

/// How heavy the character of the cell at `col`, `row` is, as a level of its ramp: 0 is a blank and `levels` the heaviest. `reach` is how many columns the
/// fill covers.
fn level_of_cell(seed: u64, col: usize, row: usize, reach: f32, levels: usize) -> usize {
    let x = middle(col, row);
    if x >= reach {
        return 0;
    }
    let along = (x / reach).clamp(0.0, 1.0);
    let wobble = (unit(seed, STREAM_WEIGHT, col as u64, row as u64) - 0.5) * (WOBBLE_NEAR + (WOBBLE_FAR - WOBBLE_NEAR) * (1.0 - along));
    let weight = (along.powf(RISE) * LIFT + wobble).clamp(0.0, 1.0);
    ((weight * (levels as f32 + 0.6)).floor() as usize).min(levels)
}

/// The level of a character of `ramp`: 0 for a blank (or anything that is not in the ramp), else its place in the ramp counted from 1.
pub fn level_of(ramp: Ramp, ch: char) -> usize {
    ramp.chars().iter().position(|&c| c == ch).map_or(0, |at| at + 1)
}

/// The character of `level` in `ramp`: a space for 0, the heaviest for a level past the end.
pub fn char_of(ramp: Ramp, level: usize) -> char {
    let chars = ramp.chars();
    if level == 0 { ' ' } else { chars[(level - 1).min(chars.len() - 1)] }
}

/// How heavy a character is, 0 for a blank to 1 for the heaviest of its ramp: the painter's ink is made of it.
pub fn weight_of(ramp: Ramp, ch: char) -> f32 {
    level_of(ramp, ch) as f32 / ramp.chars().len() as f32
}

/// The settled field of a track of `cols` columns and `rows` rows whose fill reaches `fill_to` (0 to 1 of the track): the same grid for the same
/// arguments, `rows` rows of `cols` characters each, nothing right of the handle.
pub fn cells(cols: usize, rows: usize, fill_to: f32, ramp: Ramp, seed: u64) -> Grid {
    let reach = clean(fill_to) * cols as f32;
    let levels = ramp.chars().len();
    (0..rows).map(|row| (0..cols).map(|col| char_of(ramp, level_of_cell(seed, col, row, reach, levels))).collect()).collect()
}

/// How long after a change a cell begins to step, in seconds, for a cell that is `distance` of the track from the new handle (0 to 1): the nearer to
/// the handle it is, the sooner. `own` is the cell's own 0 to 1 of the seed.
fn delay(distance: f32, own: f32) -> f32 {
    SPREAD * distance.clamp(0.0, 1.0) + JITTER * own
}

/// The field `t` seconds after the fill went from `from` to `to` (0 to 1 of the track): the old field at 0, the settled one from `DURATION` on, and in
/// between each cell that is not the same in both on its way from the one to the other (see the top of the file). A fill that did not change, a time that
/// is not a number and one that is past the end are the settled field at once.
pub fn frame(cols: usize, rows: usize, from: f32, to: f32, t: f32, ramp: Ramp, seed: u64) -> Grid {
    let (from, to) = (clean(from), clean(to));
    let now = cells(cols, rows, to, ramp, seed);
    if t.is_nan() || t >= DURATION || from == to {
        return now;
    }
    let t = t.max(0.0);
    let before = cells(cols, rows, from, ramp, seed);
    let new_handle = to * cols as f32;
    // How far the farthest cell that changes stands from the new handle: the way of the wave is measured over it, so that a long move and a short one both
    // sweep the whole of what changes in the same time.
    let span = (0..rows)
        .flat_map(|row| (0..cols).map(move |col| (row, col)))
        .filter(|&(row, col)| before[row][col] != now[row][col])
        .map(|(row, col)| (middle(col, row) - new_handle).abs())
        .fold(1.0_f32, f32::max);
    (0..rows)
        .map(|row| {
            (0..cols)
                .map(|col| {
                    let (was, goal) = (level_of(ramp, before[row][col]), level_of(ramp, now[row][col]));
                    if was == goal {
                        return now[row][col];
                    }
                    let own = unit(seed, STREAM_BEGIN, col as u64, row as u64);
                    let begins = delay((middle(col, row) - new_handle).abs() / span, own);
                    // A cell steps at the pace of `STEP`, and hurries (never below `MIN_STEP`) only if it begins so late that it would not be in place by `LAND`.
                    let steps = was.abs_diff(goal);
                    let step = STEP.min((LAND - begins) / steps as f32);
                    let taken = (((t - begins) / step).floor().max(0.0) as usize).min(steps);
                    char_of(ramp, if goal > was { was + taken } else { was - taken })
                })
                .collect()
        })
        .collect()
}

/// A grid as rows of text, a line for each row: how a test reads it and how `paint` hands it to the text system.
pub fn lines(grid: &[Vec<char>]) -> Vec<String> {
    grid.iter().map(|row| row.iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Ramp; 3] = Ramp::ALL;

    fn heaviest(ramp: Ramp) -> char {
        *ramp.chars().last().unwrap()
    }

    #[test]
    fn the_settled_field_is_the_same_grid_for_the_same_numbers_and_another_for_another_seed() {
        for ramp in ALL {
            let a = cells(44, ROWS, 0.7, ramp, 7);
            assert_eq!(a, cells(44, ROWS, 0.7, ramp, 7));
            assert_ne!(a, cells(44, ROWS, 0.7, ramp, 8), "{ramp:?}: a seed of its own makes the field the agent's own");
            assert_ne!(a, cells(44, ROWS, 0.6, ramp, 7), "{ramp:?}: a fill of its own makes another field");
        }
    }

    #[test]
    fn the_grid_has_the_rows_and_the_columns_that_were_asked_for_and_nothing_stands_right_of_the_handle() {
        for ramp in ALL {
            for (cols, rows) in [(44, 2), (10, 2), (48, 3), (1, 1), (7, 5)] {
                for fill in [0.0_f32, 0.25, 0.5, 0.999, 1.0] {
                    let grid = cells(cols, rows, fill, ramp, 3);
                    assert_eq!(grid.len(), rows);
                    assert!(grid.iter().all(|row| row.len() == cols), "{cols} x {rows} at {fill}");
                    let reach = fill * cols as f32;
                    for (row, line) in grid.iter().enumerate() {
                        for (col, &ch) in line.iter().enumerate() {
                            if middle(col, row) >= reach {
                                assert_eq!(ch, ' ', "{cols} x {rows} at {fill}: ({row}, {col}) is right of the handle and has `{ch}`");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_track_with_no_columns_or_no_rows_gives_an_empty_grid_and_does_not_panic() {
        for ramp in ALL {
            let no_columns = cells(0, 2, 0.5, ramp, 1);
            assert!(no_columns.len() == 2 && no_columns.iter().all(Vec::is_empty), "no columns: rows with nothing in them");
            assert!(cells(44, 0, 0.5, ramp, 1).is_empty(), "no rows: no grid");
            assert!(cells(0, 0, 0.5, ramp, 1).is_empty());
            assert_eq!(cells(1, 1, 1.0, ramp, 1).len(), 1);
            assert_eq!(cells(1, 2, 1.0, ramp, 1)[1].len(), 1);
            for t in [0.0_f32, 0.2, 0.7, f32::NAN] {
                assert!(frame(0, 2, 0.1, 0.9, t, ramp, 1).iter().all(Vec::is_empty));
                assert!(frame(44, 0, 0.1, 0.9, t, ramp, 1).is_empty());
                assert_eq!(frame(1, 2, 0.1, 0.9, t, ramp, 1).len(), 2);
            }
        }
    }

    #[test]
    fn a_fill_that_is_not_a_fill_is_the_nearest_one_that_is() {
        for ramp in ALL {
            assert_eq!(cells(44, ROWS, f32::NAN, ramp, 5), cells(44, ROWS, 0.0, ramp, 5), "NaN is no fill");
            assert_eq!(cells(44, ROWS, -3.0, ramp, 5), cells(44, ROWS, 0.0, ramp, 5), "under 0 is 0");
            assert_eq!(cells(44, ROWS, f32::NEG_INFINITY, ramp, 5), cells(44, ROWS, 0.0, ramp, 5));
            assert_eq!(cells(44, ROWS, 1.7, ramp, 5), cells(44, ROWS, 1.0, ramp, 5), "over 1 is 1");
            assert_eq!(cells(44, ROWS, f32::INFINITY, ramp, 5), cells(44, ROWS, 1.0, ramp, 5));
            assert!(cells(44, ROWS, 0.0, ramp, 5).iter().flatten().all(|&ch| ch == ' '), "no fill, no characters");
            assert!(cells(44, ROWS, 1.0, ramp, 5).iter().flatten().any(|&ch| ch != ' '), "a full fill has characters");
            // The fills of the two ends of a change that is asked with such numbers are numbers too.
            assert_eq!(frame(44, ROWS, f32::NAN, f32::NAN, 0.1, ramp, 5), cells(44, ROWS, 0.0, ramp, 5));
            assert_eq!(frame(44, ROWS, -1.0, 2.0, 0.65, ramp, 5), cells(44, ROWS, 1.0, ramp, 5));
        }
    }

    #[test]
    fn every_character_of_every_ramp_is_ascii_one_cell_wide_and_not_a_space() {
        for ramp in ALL {
            let chars = ramp.chars();
            assert!((4..=MOST_LEVELS).contains(&chars.len()), "{ramp:?}: {} characters", chars.len());
            for (at, &ch) in chars.iter().enumerate() {
                assert!(ch.is_ascii_graphic(), "{ramp:?}: `{ch}` is not a printable ASCII character that is not a space");
                assert_eq!(ch.len_utf8(), 1, "{ramp:?}: one byte, one cell");
                assert!(!chars[..at].contains(&ch), "{ramp:?}: `{ch}` twice");
            }
            // And everything the field puts in a grid is one of them or a space.
            for fill in [0.1_f32, 0.5, 1.0] {
                for ch in cells(48, ROWS, fill, ramp, 11).iter().flatten() {
                    assert!(*ch == ' ' || chars.contains(ch), "{ramp:?}: `{ch}` is not of the ramp");
                }
            }
        }
    }

    #[test]
    fn the_levels_and_the_characters_of_a_ramp_are_each_others_inverse() {
        for ramp in ALL {
            assert_eq!(level_of(ramp, ' '), 0);
            assert_eq!(level_of(ramp, '\u{2588}'), 0, "a character that is not of the ramp is a blank");
            assert_eq!(char_of(ramp, 0), ' ');
            for level in 1..=ramp.chars().len() {
                assert_eq!(level_of(ramp, char_of(ramp, level)), level);
            }
            assert_eq!(char_of(ramp, 99), heaviest(ramp), "a level past the end is the heaviest");
            assert_eq!(weight_of(ramp, ' '), 0.0);
            assert_eq!(weight_of(ramp, heaviest(ramp)), 1.0);
        }
    }

    #[test]
    fn the_weight_rises_towards_the_handle_and_the_cell_next_to_it_is_the_heaviest() {
        for ramp in ALL {
            for fill in [0.5_f32, 0.75, 1.0] {
                let grid = cells(48, ROWS, fill, ramp, 21);
                let reach = (fill * 48.0) as usize;
                // Thirds of the fill, counted over both rows: the weight of each is more than the one before it.
                let third = |part: usize| -> f32 {
                    let (from, to) = (reach * part / 3, reach * (part + 1) / 3);
                    grid.iter().map(|row| row[from..to].iter().map(|&ch| weight_of(ramp, ch)).sum::<f32>()).sum::<f32>() / (2 * (to - from)) as f32
                };
                assert!(third(0) < third(1) && third(1) < third(2), "{ramp:?} at {fill}: {} {} {}", third(0), third(1), third(2));
                assert_eq!(grid[0][reach - 1], heaviest(ramp), "{ramp:?} at {fill}: the first row ends in the heaviest character");
                // The far end is thin: more than half of the first fifth is blank.
                let blanks: usize = grid.iter().map(|row| row[..reach / 5].iter().filter(|&&ch| ch == ' ').count()).sum();
                assert!(blanks * 2 > 2 * (reach / 5), "{ramp:?} at {fill}: only {blanks} blanks in the far fifth");
            }
        }
    }

    #[test]
    fn a_fill_that_is_short_is_as_full_of_gradient_as_a_long_one() {
        // The way along is the way along the FILL: the first third of a short fill is as thin as the first third of a long one.
        for ramp in ALL {
            for fill in [0.25_f32, 0.5, 1.0] {
                let grid = cells(48, ROWS, fill, ramp, 4);
                let reach = (fill * 48.0).floor() as usize;
                assert_eq!(grid[0][reach - 1], heaviest(ramp), "{ramp:?} at {fill}");
                let first_third: f32 = grid.iter().map(|row| row[..reach / 3].iter().map(|&ch| weight_of(ramp, ch)).sum::<f32>()).sum::<f32>() / (2 * (reach / 3)) as f32;
                assert!(first_third < 0.3, "{ramp:?} at {fill}: the first third of the fill weighs {first_third}");
            }
        }
    }

    #[test]
    fn the_noise_makes_no_two_columns_alike_in_the_middle_of_the_fill() {
        for ramp in ALL {
            let line = lines(&cells(48, ROWS, 1.0, ramp, 9));
            let kinds = |row: &str| row.chars().skip(12).take(24).collect::<std::collections::HashSet<_>>().len();
            assert!(kinds(&line[0]) >= 3 && kinds(&line[1]) >= 3, "{ramp:?}: the middle of the fill is one or two characters: {line:?}");
            assert_ne!(line[0], line[1], "{ramp:?}: the two rows are woven, not copies");
        }
    }

    #[test]
    fn at_the_start_of_a_change_the_frame_is_the_old_field_and_at_its_end_the_new_one() {
        for ramp in ALL {
            for (from, to) in [(0.1_f32, 0.9), (0.9, 0.1), (0.3, 0.5), (0.0, 1.0), (1.0, 0.0)] {
                let old = cells(44, ROWS, from, ramp, 13);
                let new = cells(44, ROWS, to, ramp, 13);
                assert_eq!(frame(44, ROWS, from, to, 0.0, ramp, 13), old, "{ramp:?}: {from} to {to} at 0");
                assert_eq!(frame(44, ROWS, from, to, -1.0, ramp, 13), old, "a time before the change is the start of it");
                assert_eq!(frame(44, ROWS, from, to, DURATION, ramp, 13), new, "{ramp:?}: {from} to {to} at the end");
                assert_eq!(frame(44, ROWS, from, to, 9.0, ramp, 13), new);
                assert_eq!(frame(44, ROWS, from, to, f32::NAN, ramp, 13), new, "a time that is not a time is no wave");
                assert_eq!(frame(44, ROWS, from, to, f32::INFINITY, ramp, 13), new);
            }
        }
    }

    #[test]
    fn a_fill_that_did_not_change_is_the_settled_field_at_every_moment() {
        for ramp in ALL {
            let still = cells(44, ROWS, 0.6, ramp, 2);
            for t in [0.0_f32, 0.01, 0.2, 0.649, 0.65, 5.0] {
                assert_eq!(frame(44, ROWS, 0.6, 0.6, t, ramp, 2), still, "{ramp:?} at {t}");
            }
        }
    }

    #[test]
    fn every_cell_goes_to_where_it_is_going_never_away_from_it_and_one_step_at_a_time() {
        for ramp in ALL {
            for (from, to) in [(0.1_f32, 0.9), (0.9, 0.1), (0.4, 0.6), (0.0, 1.0), (1.0, 0.0), (0.5, 0.52)] {
                let goal = cells(44, ROWS, to, ramp, 31);
                let mut last: Vec<Vec<usize>> = cells(44, ROWS, from, ramp, 31).iter().map(|row| row.iter().map(|&ch| level_of(ramp, ch)).collect()).collect();
                for step in 1..=130 {
                    let t = step as f32 * DURATION / 130.0;
                    let grid = frame(44, ROWS, from, to, t, ramp, 31);
                    for (row, line) in grid.iter().enumerate() {
                        for (col, &ch) in line.iter().enumerate() {
                            let (level, aim, before) = (level_of(ramp, ch), level_of(ramp, goal[row][col]), last[row][col]);
                            assert!(level.abs_diff(aim) <= before.abs_diff(aim), "{ramp:?} {from} to {to}: cell ({row}, {col}) moved away from its goal at {t}");
                            // 5 ms is shorter than a step, so a frame of the display never sees a jump of the ramp.
                            assert!(level.abs_diff(before) <= 1, "{ramp:?} {from} to {to}: cell ({row}, {col}) jumps from {before} to {level} at {t}");
                            last[row][col] = level;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_change_is_a_wave_the_cells_near_the_new_handle_are_ahead_of_the_ones_far_from_it() {
        // Raised from 0.2 to 0.9: the cells between have to climb, and the nearer one is to the new handle, the sooner it begins.
        for ramp in ALL {
            let goal = cells(48, ROWS, 0.9, ramp, 17);
            let old = cells(48, ROWS, 0.2, ramp, 17);
            let early = frame(48, ROWS, 0.2, 0.9, 0.12, ramp, 17);
            let near: Vec<usize> = (30..43).filter(|&col| goal[0][col] != old[0][col]).collect();
            let far: Vec<usize> = (12..22).filter(|&col| goal[0][col] != old[0][col]).collect();
            assert!(!near.is_empty() && !far.is_empty());
            let share = |cols: &[usize]| cols.iter().filter(|&&col| early[0][col] != old[0][col]).count() as f32 / cols.len() as f32;
            assert!(share(&near) > share(&far), "{ramp:?}: at 0.12 s {} of the cells near the new handle have begun and {} of the far ones", share(&near), share(&far));
        }
    }

    #[test]
    fn a_lowered_level_thins_out_the_cells_the_handle_left_one_character_at_a_time() {
        for ramp in ALL {
            let old = cells(48, ROWS, 0.9, ramp, 19);
            let new = cells(48, ROWS, 0.3, ramp, 19);
            let mid = frame(48, ROWS, 0.9, 0.3, DURATION * 0.5, ramp, 19);
            // Right of the new handle the cells were heavy and are blank at the end; half way some of them are lighter than they were and not yet blank.
            let mut in_between = 0;
            for col in 20..43 {
                let (was, now, goal) = (level_of(ramp, old[0][col]), level_of(ramp, mid[0][col]), level_of(ramp, new[0][col]));
                assert_eq!(goal, 0, "right of the new handle at column {col}");
                assert!(now <= was);
                if now < was && now > 0 {
                    in_between += 1;
                }
            }
            assert!(in_between >= 3, "{ramp:?}: only {in_between} cells were between a character and a blank half way");
        }
    }

    #[test]
    fn the_last_cell_is_in_place_before_the_change_is_over_for_every_ramp_and_every_move() {
        // The longest delay and the most steps fit in the time (a constant assertion at the top of the file), so no cell is still stepping when the
        // settled field is drawn.
        for ramp in ALL {
            for (from, to) in [(0.0_f32, 1.0), (1.0, 0.0), (0.3, 0.7), (0.7, 0.3)] {
                let goal = cells(48, ROWS, to, ramp, 41);
                let almost = frame(48, ROWS, from, to, DURATION - 0.0005, ramp, 41);
                assert_eq!(almost, goal, "{ramp:?} {from} to {to}: a cell is not in place half a millisecond before the end");
            }
        }
    }

    #[test]
    fn the_wave_does_not_depend_on_the_order_it_is_asked_in() {
        for ramp in ALL {
            let a = frame(44, ROWS, 0.2, 0.8, 0.3, ramp, 6);
            let _ = frame(44, ROWS, 0.8, 0.2, 0.1, ramp, 6);
            assert_eq!(a, frame(44, ROWS, 0.2, 0.8, 0.3, ramp, 6));
        }
    }
}
