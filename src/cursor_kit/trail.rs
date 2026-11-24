//! The short trail behind a cursor that jumped (`cursor_trail`, off unless it is asked for): the cells it crossed light up in its own colour and are
//! gone in a few frames. It is arithmetic of two places and a time, so that the numbers are pinned by tests that need no window; `element.rs` paints
//! what `Cursor::trail_at` hands it, in the layer the cursor is in, and the cursor's one task asks for a frame only while some cell is still lit.

use super::FRAME;
use std::time::Duration;

/// A cursor that moves along its own row by this many cells or fewer has not jumped: typing, Backspace and the arrows move it so all day, and they
/// leave no trail. Another row is always a jump.
pub const WALK: usize = 3;

/// How long a trail is seen: its cells fade over this and are gone, and no frame is asked for after it.
pub const LIFE: Duration = Duration::from_millis(160);

/// The most cells a trail has. A jump across a whole screen leaves the last of them, those nearest to where the cursor is now.
pub const MOST: usize = 24;

/// How much of the cursor's own colour the strongest cell of a trail has when the trail begins: a trail is a hint of where the cursor came from,
/// and never as loud as the cursor.
pub const STRENGTH: f32 = 0.35;

/// One cell of a trail: its row and its column on the screen, and how strong it is against the others (1 beside the cursor, less the farther back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
    pub weight: f32,
}

/// Whether the cursor jumped between two cells (`row`, `column`): it is on another row, or more than `WALK` cells along its own.
pub fn is_jump(from: (usize, usize), to: (usize, usize)) -> bool {
    from.0 != to.0 || from.1.abs_diff(to.1) > WALK
}

/// The cells that a cursor crossed on its way from `from` to `to`: the straight line through the grid from the old place to the one before the
/// new, which is the cursor's own and is not part of its trail. Each has a weight that grows toward the new place. At most `MOST`, the ones
/// nearest the new place; none for two places that are the same.
pub fn cells(from: (usize, usize), to: (usize, usize)) -> Vec<Cell> {
    let (rows, columns) = (to.0 as i64 - from.0 as i64, to.1 as i64 - from.1 as i64);
    let steps = rows.abs().max(columns.abs());
    if steps == 0 {
        return Vec::new();
    }
    // How far along an axis the line is after `index` of its `steps` steps, rounded to the nearest cell (a half goes away from the old place).
    let along = |delta: i64, index: i64| delta.signum() * ((2 * index * delta.abs() + steps) / (2 * steps));
    let skipped = (steps - MOST as i64).max(0);
    let kept = steps - skipped;
    (skipped..steps)
        .enumerate()
        .map(|(number, index)| Cell {
            row: (from.0 as i64 + along(rows, index)) as usize,
            column: (from.1 as i64 + along(columns, index)) as usize,
            weight: (number as f32 + 1.0) / kept as f32,
        })
        .collect()
}

/// How much of its strength a trail has `age` after it began: all of it at the start and none at `LIFE`, going quickly at first and gently at the
/// end (a square), so that what was seen most is first to go and the last frame is not a flash.
pub fn fade(age: Duration) -> f32 {
    if age >= LIFE {
        return 0.0;
    }
    let left = 1.0 - age.as_secs_f32() / LIFE.as_secs_f32();
    left * left
}

/// The opacity of a cell of weight `weight` (`Cell::weight`) `age` after its trail began, to be laid over the cursor's colour.
pub fn alpha(weight: f32, age: Duration) -> f32 {
    STRENGTH * weight * fade(age)
}

/// How long it is from `age` to the next frame of a trail that is fading and lives `life` (`LIFE` for the cells, a named look's own for the others, `TrailStyle::life`): the steps of `FRAME`
/// counted from its start, and its end at `life`, so that the last frame is the one that has no trail to draw. None once it is over: a trail that has run out asks for nothing.
///
/// The steps are fixed by the start of the trail, never by the time of the frame that asks: a frame that the window draws for another reason asks for
/// the same next time as the one before it, so it moves no timer and adds no frame (as the blink's `next_frame_by` does).
pub fn next_frame_within(life: Duration, age: Duration) -> Option<Duration> {
    if age >= life {
        return None;
    }
    let steps = age.as_nanos() / FRAME.as_nanos() + 1;
    let step = Duration::from_nanos((steps * FRAME.as_nanos()) as u64);
    Some(step.min(life) - age)
}

/// `next_frame_within` for the cells' own `LIFE`: what the tests of the cells ask.
#[cfg(test)]
pub fn next_frame(age: Duration) -> Option<Duration> {
    next_frame_within(LIFE, age)
}
