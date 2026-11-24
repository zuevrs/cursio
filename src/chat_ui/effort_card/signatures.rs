//! The small things that each kind of show throws from the handle in the first second of a landing and goes on throwing, calmly, for as long as the
//! show runs (`build73_effort_signatures`, t2). The icons of `sparkles` are the same for every kind; these are the kind's own, in our own art (the
//! agent's own mark, rings, cells, strokes and the pi): the post's show for an agent has a figure of its own (a creature, a rock, an orb, a flask) and
//! none of them is copied here, only the grammar of what it does (hop out and crawl back, rings that spread, cells pulled in, bubbles that rise,
//! sparks at the end of a sweep, squares thrown from a column, strokes that fly out, a hairline cross and a falling line, lone stars).
//!
//! Like everything of the show it is arithmetic of a seed and the clock: `things` gives the pieces alight `t` seconds after the handle came, for a
//! track `width` points wide with `cols` columns, in points from the middle of the handle (x to the right, y down: the track runs to the left). A
//! landing's pieces belong to a landing that was seen (`landed`); a card opened at the top stop has only the steady ones, already under way.

use super::engine::{ROWS, unit};
use super::paint::PITCH;
use super::sparkles::{between, smooth};
use crate::vendors::effort_look::Show;
use std::f32::consts::{PI, TAU};

/// What a piece is drawn as. `Mark` is the agent's own mark, small; `Bubble` a thin circle with a glint; `Ellipse` a tilted ring
/// (`size` its long half, the short is a third of it); `Star` a four-point star; `Plus`, `Stroke` (one thin line, `size` long, turned by `turn`) and `Pi`
/// are strokes; `Hair` a hairline from the handle outward in both ways along `turn` (`size` its half length), fading as it goes; `Square` and `Dot` are filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Mark,
    Square,
    Dot,
    Bubble,
    Ellipse,
    Star,
    Plus,
    Stroke,
    Pi,
    Hair,
}

/// Which colour a piece is drawn in: the handle's own tint (as the icons are), the look's hot one (white on a dark scheme) or white.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Tint,
    Hot,
    White,
}

/// One piece: what, where from the middle of the handle (points), how big, how strong (0 to 1), which way it is turned and in which colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub piece: Piece,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub alpha: f32,
    pub turn: f32,
    pub tone: Tone,
}

/// The most pieces of any kind alight at once.
pub const MOST: usize = 32;

/// 0 before `age` 0, up in `come` seconds, full until `hold` of `life`, then down in a straight line to nothing at `life`.
pub fn env(age: f32, life: f32, come: f32, hold: f32) -> f32 {
    if !(0.0..life).contains(&age) {
        return 0.0;
    }
    smooth(age / come) * (1.0 - ((age / life - hold) / (1.0 - hold)).clamp(0.0, 1.0))
}

/// Where the middle of the cell at column `col` is from the middle of the handle, in points (the painter's own arithmetic: the grid is centred in a
/// track `width` wide and the handle stands at its right end).
pub fn cell_x(width: f32, cols: usize, col: f32) -> f32 {
    (width - cols as f32 * PITCH) / 2.0 + (col + 0.5) * PITCH - (width - super::paint::PAD)
}

/// Where the middle of row `row` is from the middle of the handle, in points.
pub fn row_y(row: usize) -> f32 {
    (row as f32 - (ROWS as f32 - 1.0) / 2.0) * PITCH
}

/// A repeating event: slot `slot` of a stream begins again each `period` seconds, a share of a period after the show (its own phase), and lives at
/// most a period. With a landing it begins at `from` and not before; without one it is already under way, so the cycles before the show began are
/// there too (the index of the cycle and the seconds into it).
fn cycle(seed: u64, salt: u64, slot: u64, period: f32, t: f32, landed: bool, from: f32) -> Option<(u64, f32)> {
    let phase = period * unit(seed, salt, slot, 0);
    let since = t - phase - if landed { from } else { 0.0 };
    let n = (since / period).floor();
    if landed && n < 0.0 {
        return None;
    }
    Some(((n as i64) as u64, since - n * period))
}

fn thing(piece: Piece, x: f32, y: f32, size: f32, alpha: f32, turn: f32, tone: Tone) -> Thing {
    Thing { piece, x, y, size, alpha, turn, tone }
}

/// Critters: copies of the agent's own mark, 7 points high, hop out of the handle over the grid in arcs, land on a row and crawl back to the handle,
/// fading as they go. Four at a landing, then one at a time every two or three seconds.
fn critters(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    const HOP: f32 = 0.45;
    const LIFE: f32 = 1.8;
    const CRAWL: f32 = 8.0;
    let mut one = |age: f32, land_x: f32, row: usize, life: f32| {
        let (x, y) = if age < HOP {
            let u = age / HOP;
            (land_x * u, row_y(row) * u - 9.0 * 4.0 * u * (1.0 - u))
        } else {
            (land_x + CRAWL * (age - HOP), row_y(row))
        };
        out.push(thing(Piece::Mark, x, y, 7.0, 0.85 * env(age, life, 0.05, 0.55), 0.0, Tone::Tint));
    };
    if landed {
        for i in 0..4_u64 {
            let age = t - (0.10 + 0.14 * i as f32);
            if (0.0..LIFE).contains(&age) {
                one(age, -(20.0 + 16.0 * i as f32 + 8.0 * unit(seed, 201, i, 0)), (unit(seed, 202, i, 0) * ROWS as f32) as usize % ROWS, LIFE);
            }
        }
    }
    for (slot, period) in [(0_u64, 2.3_f32), (1, 3.1)] {
        if let Some((n, age)) = cycle(seed, 203, slot, period, t, landed, 1.2) {
            let life = (period - 0.1).min(LIFE);
            if age < life {
                one(age, -(30.0 + 28.0 * unit(seed, 204, slot, n)), (unit(seed, 205, slot, n) * ROWS as f32) as usize % ROWS, life);
            }
        }
    }
}

/// Wave: slow rings of twelve small cells spread from the handle, one every second and a half, turning a little as they go, and a few small stars
/// that open and close near them. No creature.
fn wave(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    const EVERY: f32 = 1.5;
    const LIFE: f32 = 2.4;
    let first = if landed { 0 } else { ((t - LIFE) / EVERY).floor() as i64 };
    for k in first..=((t - 0.12) / EVERY).floor() as i64 {
        let age = t - 0.12 - EVERY * k as f32;
        if !(0.0..LIFE).contains(&age) {
            continue;
        }
        let radius = 13.0 + 9.5 * age;
        let twist = 0.5 * k as f32 + 0.35 * age + TAU * unit(seed, 211, 0, 0);
        for j in 0..12_u64 {
            let a = TAU * j as f32 / 12.0 + twist;
            out.push(thing(Piece::Square, radius * a.cos(), radius * a.sin(), 1.8, 0.6 * env(age, LIFE, 0.2, 0.25), 0.0, Tone::Tint));
        }
    }
    for (slot, period) in [(0_u64, 2.6_f32), (1, 3.4)] {
        if let Some((n, age)) = cycle(seed, 212, slot, period, t, landed, 0.4) {
            let life = (period - 0.2).min(2.2);
            if age < life {
                let a = TAU * unit(seed, 213, slot, n);
                let r = between((20.0, 34.0), unit(seed, 214, slot, n));
                out.push(thing(Piece::Star, r * a.cos(), r * a.sin() * 0.8, 4.2, 0.8 * env(age, life, 0.3, 0.2), 0.0, Tone::Hot));
            }
        }
    }
}

/// Orbit: small cells are pulled in on curves, turning faster as they near the handle, and a thin tilted ring with a small body on it stands round
/// the handle.
fn orbit(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    const PERIOD: f32 = 1.15;
    let tilt = -0.32_f32;
    for slot in 0..7_u64 {
        let phase = 0.05 + 0.16 * slot as f32;
        let since = t - phase;
        let n = (since / PERIOD).floor();
        if landed && n < 0.0 {
            continue;
        }
        let age = since - n * PERIOD;
        let u = age / PERIOD;
        let radius = 13.0 + 26.0 * (1.0 - u).powf(1.4);
        let a = TAU * unit(seed, 221, slot, n as i64 as u64) + 4.5 * u * u + 1.2 * u;
        out.push(thing(Piece::Square, radius * a.cos(), radius * a.sin(), 1.9, 0.8 * env(age, PERIOD, 0.1, 0.55), 0.0, Tone::Tint));
    }
    let come = if landed { smooth((t - 0.1) / 0.25) } else { 1.0 };
    out.push(thing(Piece::Ellipse, 0.0, 0.0, 20.0, 0.30 * come, tilt, Tone::Tint));
    let a = 1.9 * t + TAU * unit(seed, 222, 0, 0);
    let (x, y) = (20.0 * a.cos(), 20.0 * 0.32 * a.sin());
    out.push(thing(Piece::Dot, x * tilt.cos() - y * tilt.sin(), x * tilt.sin() + y * tilt.cos(), 2.4, 0.9 * come, 0.0, Tone::Hot));
}

/// Pulse: a column of seven small bubbles leaves the top of the handle at a landing, one after another, each rising a little slower as it goes and
/// growing (the video's flask lets its bubbles out upwards, in a stack above it, and not all round), and then bubbles rise from the top of the handle one
/// at a time.
fn pulse(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    const COLUMN_LIFE: f32 = 1.0;
    if landed {
        for i in 0..7_u64 {
            let age = t - (0.02 + 0.04 * i as f32);
            if !(0.0..COLUMN_LIFE).contains(&age) {
                continue;
            }
            let x = 12.0 * (unit(seed, 231, i, 0) - 0.5) + 2.0 * (4.0 * age + TAU * unit(seed, 235, i, 0)).sin();
            out.push(thing(Piece::Bubble, x, -11.0 - 90.0 * age * (1.0 - 0.35 * age), 3.0 + 2.0 * age, 0.8 * env(age, COLUMN_LIFE, 0.08, 0.45), 0.0, Tone::Hot));
        }
    }
    for slot in 0..4_u64 {
        if let Some((n, age)) = cycle(seed, 232, slot, 1.8 + 0.2 * slot as f32, t, landed, 0.9) {
            const LIFE: f32 = 1.5;
            if age < LIFE {
                let sway = 2.2 * (3.0 * age + TAU * unit(seed, 233, slot, n)).sin();
                let x = 12.0 * (unit(seed, 234, slot, n) - 0.5) + sway;
                out.push(thing(Piece::Bubble, x, -11.0 - 17.0 * age, 3.0 + 2.4 * age / LIFE, 0.7 * env(age, LIFE, 0.1, 0.4), 0.0, Tone::Hot));
            }
        }
    }
}

/// Scan: the bar of the show turns at each end of its sweep (`engine::scan`: every 5.2 s, at the left end at 0.65 s and at the right end 2.6 s
/// later), and at each turn a spray of small sparks leaves it; a spray leaves the handle at a landing too.
fn scan(seed: u64, t: f32, landed: bool, width: f32, cols: usize, out: &mut Vec<Thing>) {
    const PERIOD: f32 = 5.2;
    const LIFE: f32 = 0.55;
    let spray = |out: &mut Vec<Thing>, salt: u64, born: f32, (x0, y0): (f32, f32), toward: f32, spread: f32| {
        let age = t - born;
        if !(0.0..LIFE).contains(&age) {
            return;
        }
        for i in 0..6_u64 {
            let a = toward + spread * (2.0 * unit(seed, salt, i, born.to_bits() as u64) - 1.0);
            let speed = between((26.0, 50.0), unit(seed, salt + 1, i, born.to_bits() as u64));
            out.push(thing(Piece::Square, x0 + speed * age * a.cos(), y0 + speed * age * a.sin(), 1.5, 0.9 * env(age, LIFE, 0.04, 0.15), 0.0, Tone::Tint));
        }
    };
    let (left, right) = (cell_x(width, cols, 1.0), cell_x(width, cols, cols as f32 - 5.0));
    let first = ((t - LIFE - 0.65) / PERIOD).floor() as i64;
    for n in first..=((t - 0.65) / PERIOD).floor() as i64 {
        spray(out, 241, 0.65 + PERIOD * n as f32, (left, 0.0), PI, 1.0);
        spray(out, 243, 0.65 + PERIOD / 2.0 + PERIOD * n as f32, (right, 0.0), -QUARTER, 0.8);
        spray(out, 245, 0.65 + PERIOD / 2.0 + PERIOD * n as f32, (right, 0.0), QUARTER, 0.8);
    }
    if landed {
        spray(out, 247, 0.04, (-13.0, 0.0), PI, 1.2);
    }
}

/// A quarter turn: straight down, as y is down, for the sprays of a scan.
const QUARTER: f32 = PI / 2.0;

/// Bars: small squares are thrown up from the tops of the eight columns that stand just to the left of the handle (the ones under it are hidden by it), slowed by their own weight, and fall back as they fade; six
/// at a landing and then one at a time here and there.
/// How many columns from the last one the squares are thrown from (the first of them is that many columns in), and how many columns there are to choose from.
const BARS_FROM: usize = 5;
const BARS_SPAN: usize = 8;

fn bars(seed: u64, t: f32, landed: bool, width: f32, cols: usize, out: &mut Vec<Thing>) {
    const LIFE: f32 = 0.7;
    let top = -(ROWS as f32) * PITCH / 2.0 + 1.0;
    let throw = |out: &mut Vec<Thing>, col: usize, age: f32, drift: f32| {
        if !(0.0..LIFE).contains(&age) {
            return;
        }
        let y = top - 38.0 * age + 40.0 * age * age;
        out.push(thing(Piece::Square, cell_x(width, cols, col as f32) + drift * age, y, 1.6, 0.9 * env(age, LIFE, 0.05, 0.3), 0.0, Tone::Hot));
    };
    if landed {
        for i in 0..6_u64 {
            let col = cols.saturating_sub(BARS_FROM + (unit(seed, 251, i, 0) * BARS_SPAN as f32) as usize);
            throw(out, col, t - (0.05 + 0.07 * i as f32), 6.0 * (unit(seed, 252, i, 0) - 0.5));
        }
    }
    for slot in 0..5_u64 {
        if let Some((n, age)) = cycle(seed, 253, slot, 0.9 + 0.1 * slot as f32, t, landed, 0.6) {
            let col = cols.saturating_sub(BARS_FROM + (unit(seed, 254, slot, n) * BARS_SPAN as f32) as usize);
            throw(out, col, age, 6.0 * (unit(seed, 255, slot, n) - 0.5));
        }
    }
}

/// Glyphs: short strokes, as a program writes, fly out of the handle along the rows; the pi itself flies out too, one at a landing and then one
/// every two and a half seconds.
fn glyphs(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    const LIFE: f32 = 1.0;
    for slot in 0..5_u64 {
        let period = 1.0 + 0.075 * slot as f32;
        let from = 0.05;
        if let Some((n, age)) = cycle(seed, 261, slot, period, t, landed, from).filter(|(_, age)| *age < LIFE.min(period)) {
            let row = (unit(seed, 262, slot, n) * ROWS as f32) as usize % ROWS;
            let turn = [0.0, PI / 4.0, PI / 2.0, 3.0 * PI / 4.0][(unit(seed, 263, slot, n) * 4.0) as usize % 4];
            out.push(thing(Piece::Stroke, -12.0 - 48.0 * age, row_y(row), 3.2, 0.8 * env(age, LIFE, 0.08, 0.4), turn, Tone::Tint));
        }
    }
    const PI_LIFE: f32 = 1.8;
    let mut one = |age: f32, salt: u64| {
        if (0.0..PI_LIFE).contains(&age) {
            let wobble = 3.0 * (3.0 * age + salt as f32).sin();
            out.push(thing(Piece::Pi, -14.0 - 30.0 * age, row_y(1) - 3.0 + wobble, 6.5, 0.9 * env(age, PI_LIFE, 0.15, 0.5), 0.0, Tone::Hot));
        }
    };
    if landed {
        one(t - 0.15, 1);
    }
    if let Some((n, age)) = cycle(seed, 264, 0, 2.5, t, landed, 1.4) {
        one(age, n);
    }
}

/// Starfall: a hairline cross stands through the handle, fading as it goes out, a few small pluses open and close over the grid, and now and then a
/// thin line falls through the air above the grid, down and to the left along its own axis, as the video's does (it falls about 100 points a second
/// for 0.4 s, 15 points long, and is near the top of the track's air where the label's row is).
fn starfall(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    let pulse = if landed { 1.0 + 1.2 * (1.0 - smooth((t - 0.05) / 0.6)) } else { 1.0 };
    out.push(thing(Piece::Hair, 0.0, 0.0, 26.0, (0.30 * pulse).min(0.9), 0.0, Tone::White));
    out.push(thing(Piece::Hair, 0.0, 0.0, 20.0, (0.30 * pulse).min(0.9), PI / 2.0, Tone::White));
    for slot in 0..2_u64 {
        if let Some((n, age)) = cycle(seed, 271, slot, 2.6 + 0.4 * slot as f32, t, landed, 0.3) {
            let life = 2.2;
            if age < life {
                let row = (unit(seed, 272, slot, n) * ROWS as f32) as usize % ROWS;
                out.push(thing(Piece::Plus, between((-96.0, -24.0), unit(seed, 273, slot, n)), row_y(row) - 5.0, 5.5, 0.85 * env(age, life, 0.3, 0.3), 0.0, Tone::White));
            }
        }
    }
    // The first line of a landing falls at about a second, where the video's window has its own (1.0 to 1.5 s); then one each three seconds or so.
    let mut line = |n: u64, age: f32| {
        if age > 0.0 && age < FALL_LIFE {
            let (x0, y0) = (between((-4.0, 20.0), unit(seed, 275, 0, n)), between((-31.0, -27.0), unit(seed, 276, 0, n)));
            out.push(thing(Piece::Stroke, x0 - FALL_SPEED * age * FALL_ANGLE.cos(), y0 + FALL_SPEED * age * FALL_ANGLE.sin(), FALL_LENGTH, 0.8 * env(age, FALL_LIFE, 0.1, 0.4), -FALL_ANGLE, Tone::White));
        }
    };
    if landed {
        line(u64::MAX, t - FIRST_FALL);
    }
    if let Some((n, age)) = cycle(seed, 274, 0, 3.0, t, landed, FIRST_FALL + 1.2) {
        line(n, age);
    }
}

/// When the first line of Starfall falls after a landing, in seconds.
pub const FIRST_FALL: f32 = 0.95;

/// The falling line of Starfall: how far below the horizontal it leans, how fast it falls along its axis, how long it lives and how long it is.
const FALL_ANGLE: f32 = 0.45;
const FALL_SPEED: f32 = 85.0;
const FALL_LIFE: f32 = 0.42;
const FALL_LENGTH: f32 = 15.0;

/// Comet: a few lone white stars open and close over the grid, here and there.
fn comet(seed: u64, t: f32, landed: bool, out: &mut Vec<Thing>) {
    for slot in 0..4_u64 {
        if let Some((n, age)) = cycle(seed, 281, slot, 1.9 + 0.23 * slot as f32, t, landed, 0.5) {
            const LIFE: f32 = 1.3;
            if age < LIFE {
                let twinkle = 1.0 + 0.15 * (TAU * (1.7 * age + unit(seed, 282, slot, n))).sin();
                let (x, y) = (between((-130.0, -16.0), unit(seed, 283, slot, n)), between((-14.0, 14.0), unit(seed, 284, slot, n)));
                out.push(thing(Piece::Dot, x, y, 1.5, (0.9 * env(age, LIFE, 0.12, 0.3) * twinkle).min(1.0), 0.0, Tone::White));
            }
        }
    }
}

/// The pieces of `show` alight `t` seconds after the handle came to the top stop, for a pane's `seed`, a track `width` points wide with `cols`
/// columns; `landed`: the handle came by a move that was seen. None before the show began; never more than `MOST`.
pub fn things(show: Show, seed: u64, t: f32, landed: bool, width: f32, cols: usize) -> Vec<Thing> {
    let mut out = things_all(show, seed, t, landed, width, cols);
    out.truncate(MOST);
    out
}

/// What `things` has before it is cut to `MOST`. No kind makes more than that (a test reads this and says so), so the cut takes nothing: it is there so
/// that the bound is the code's and not only the test's.
pub(super) fn things_all(show: Show, seed: u64, t: f32, landed: bool, width: f32, cols: usize) -> Vec<Thing> {
    let mut out = Vec::new();
    if t < 0.0 {
        return out;
    }
    match show {
        Show::Critters => critters(seed, t, landed, &mut out),
        Show::Wave => wave(seed, t, landed, &mut out),
        Show::Orbit => orbit(seed, t, landed, &mut out),
        Show::Pulse => pulse(seed, t, landed, &mut out),
        Show::Scan => scan(seed, t, landed, width, cols, &mut out),
        Show::Bars => bars(seed, t, landed, width, cols, &mut out),
        Show::Glyphs => glyphs(seed, t, landed, &mut out),
        Show::Starfall => starfall(seed, t, landed, &mut out),
        Show::Comet => comet(seed, t, landed, &mut out),
        // The courier throws nothing round the handle: its letter is cells of the grid (`engine::courier`), and a piece of another kind would be a second letter.
        Show::Courier => {}
    }
    out.retain(|piece| piece.alpha > 0.002);
    out
}

/// The points of a pi of `size` as strokes from its middle: the bar across the top, and two legs, the right one with a hook at its foot.
pub fn pi_strokes(size: f32) -> [((f32, f32), (f32, f32)); 4] {
    let (h, w) = (size / 2.0, size * 0.36);
    [((-h, -h * 0.7), (h, -h * 0.7)), ((-w * 0.55, -h * 0.7), (-w * 0.75, h)), ((w * 0.55, -h * 0.7), (w * 0.5, h * 0.75)), ((w * 0.5, h * 0.75), (w * 0.95, h))]
}
