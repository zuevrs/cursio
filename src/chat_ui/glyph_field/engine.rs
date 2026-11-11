//! The glyph field's life as arithmetic of a seed and a time, so that it is the same wherever and whenever it is asked. Nothing here is kept between two
//! asks (as in `mascot::engine`): a cell and an instant give the letter it shows and how lit it is, so a frame of a window and a picture of a script are the
//! same function, and a test can walk a minute of the field in a blink.
//!
//! Two layers share one grid of cells (`CELL_W` by `CELL_H` points, one letter or digit in each). The NEUTRAL layer is the cells that the noise lets stand,
//! in runs of letters that gather in a few regions of the pane and leave the rest bare: each holds its letter for a few seconds (`RE_ROLL`) and then takes
//! another, and it is told the quietest ink the Thread's own words can bear (`paint`). The LIGHT is a few rings that begin at a point of the pane, travel
//! outwards and fade: a cell that one passes over stands more readily than the noise alone would let it (`LIGHT_PULL`), shows a new letter several times a
//! second and takes the lit ink. Which rings there are is a function of the seed and of fixed slots of time
//! (`SLOT`), so the rings alive at any instant are found by looking at five slots, not by running the field forward from its birth.
//!
//! The light never reaches the top of the pane (`FIRST_ROW_BAND`): the first message of a Thread stands there, and a lit patch under a row that is being
//! read is a stranger to it.
//!
//! The POINTER sends rings of its own (`Wake`, the owner's video): where it is and moves over the pane, a ring begins at the pointer's place, travels out
//! about seven times as fast as the calm ones and is gone in a second and a half, so the field answers a hand and not a clock. They are the same kind of
//! thing as the calm rings (`Ring`, with another speed, life and width) and light the cells the same way; what the pointer has sent is told to the field
//! by its caller (`Field::with_wake`), since it is what a person did and not a function of a seed, and while the pointer holds the field the calm rings
//! step back (`AMBIENT_YIELD`) and come again, without a jump, when it goes.

/// The width of one cell, in points: a little over the advance of the field's letters at `paint::FONT_SIZE`, and a multiple of half a point so that a
/// column of a pane on a screen of twice the points falls on whole pixels and a letter has one way to be drawn, not four. The cell is the video's, which
/// measures about 6.4 by 12 on its frames: a field of finer letters reads as a grain and not as lines of text.
pub const CELL_W: f32 = 6.5;

/// The height of one cell, in points.
pub const CELL_H: f32 = 12.0;

/// How many times a second the field's picture may change: the whole field is drawn at ticks, so a frame that the window draws for another reason, between
/// two ticks, shows the picture of the tick it is in.
pub const TICKS_A_SECOND: u32 = 12;

/// The letters and digits of the field, one of which each cell shows.
pub const CHARS: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// How far along a row the noise that decides which cells stand is smooth, in cells: runs of letters and gaps between them are about this long, which is
/// what makes the field read as lines of text and not as snow.
const RUN_CELLS: f32 = 9.0;

/// The regions in which the neutral layer gathers: the noise that decides which cells stand is the sum of a smooth value along the row (runs of letters, above)
/// and a smooth value over a region of this many columns by rows (where the runs are), the region's share being `REGION_SHARE`.
const REGION_COLS: f32 = 20.0;
const REGION_ROWS: f32 = 8.0;
const REGION_SHARE: f32 = 0.65;

/// The noise (0 to 1) that a cell needs to stand with no light on it: about three cells in ten of the neutral layer stand, in the regions where the noise is
/// highest. A letter costs the window a sprite (measured at a third of a microsecond: 0.45 ms for the field awake at 1,024 x 700 when one cell in eight of
/// 7.5 by 15 points stood, 0.87 ms when one in three did, 1.21 ms with the cells of 6.5 by 12 and three in ten, about three thousand and a half letters), so
/// the layer is as dense as the study's budget of a frame and a half lets it be; a layer that was most of the pane would not be.
const PRESENT_AT: f32 = 0.60;

/// How much of a cell's light counts as noise when it is asked whether the cell stands: a lit cell stands more readily than a cell that is not, and at the most
/// light about four in five of the cells of a region stand, a ring being a patch of letters and not a solid block.
const LIGHT_PULL: f32 = 0.7;

/// How long a cell of the neutral layer keeps its letter, in seconds, from the shortest to the longest: each cell has a period of its own and a phase, so
/// the field is never re-rolled all at once.
const RE_ROLL: (f32, f32) = (3.0, 9.0);

/// How many times a second a lit cell takes another letter, and how lit it must be to do it.
const FLICKER_HZ: f32 = 4.0;
const FLICKER_FROM: f32 = 0.18;

/// The most light a cell is given, as the share of the lit ink (0 to 1). The rings' own sum is under it; the number is the pinned ceiling that the ink's
/// strongest alpha is chosen for.
pub const LIGHT_MAX: f32 = 0.92;

/// How far from the top of the pane no cell is lit, in points: the first message of a Thread stands in the first 72 (a short one is 24 to 48 high under
/// the pane's own padding), and the light comes up from nothing over the next `GUARD_RAMP`.
pub const FIRST_ROW_BAND: f32 = 72.0;
const GUARD_RAMP: f32 = 64.0;

/// How many seconds there are between the slots in which a ring may begin, how far from the slot's start it may begin, and the share of the slots that
/// have no ring.
const SLOT: f32 = 3.0;
const JITTER: f32 = 0.7;
const SKIP_ODDS: f32 = 0.25;

/// How long a ring lives, how fast its edge travels (points a second) and how strong it is, each from the least to the most.
const LIFE: (f32, f32) = (5.5, 8.5);
const SPEED: (f32, f32) = (56.0, 96.0);
const STRENGTH: (f32, f32) = (0.62, 1.0);

/// A ring's soft edge is this many points to each side of its radius when it begins, and wider as it grows, by this share of the radius.
const WIDTH0: f32 = 36.0;
const WIDTH_GROWTH: f32 = 0.08;

/// The share of a ring's life in which it comes up from nothing.
const ATTACK: f32 = 0.08;

/// The most rings that can be alive at once: a ring lives `LIFE.1` seconds, a slot comes every `SLOT`, and each may begin `JITTER` early or late.
pub const MAX_LIVE: usize = 8;

/// The ring that the pointer sends out, from the owner's video: its edge travels about 500 points a second, it lives a second and a half (it is gone to the
/// eye in a second and a quarter, the light going down by half in each half second), and its soft edge is about 80 points to each side at 190 points out
/// and 130 at 450, wider and stronger the faster the pointer was going (`SPARK_STRENGTH` is the weakest and the strongest).
pub const SPARK_LIFE: f32 = 1.5;
pub const SPARK_SPEED: f32 = 500.0;
pub const SPARK_STRENGTH: (f32, f32) = (0.7, 1.0);
const SPARK_WIDTH: f32 = 44.0;
const SPARK_GROWTH: f32 = 0.2;

/// The ring that a press on the room sends out: the width of the calm rings, but quick, and gone in a second and a fifth.
pub const PRESS_LIFE: f32 = 1.2;
pub const PRESS_SPEED: f32 = 560.0;

/// The most rings of the pointer's that can be alive at once: a ring lives `SPARK_LIFE`, one is sent at most every half second while the pointer moves
/// and every second or so while it rests, and a press adds one.
pub const MAX_SPARKS: usize = 8;

/// The most rings of both kinds.
pub const MAX_RINGS: usize = MAX_LIVE + MAX_SPARKS;

/// How much of the calm rings the pointer takes away while it holds the field, at the most (0 to 1): it is the pointer's rings that the person sees, and
/// the calm ones are not gone, only quieter.
const AMBIENT_YIELD: f32 = 0.85;

/// One moment of the field: the tick of its own clock and how much of the light the moment has (the calm of its rhythm, quantised so that two moments are
/// equal when they draw the same). The field is a function of this and of the seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub tick: u32,
    /// 0 to 1: how much of the light is drawn. 0 is the neutral layer alone, and is what a field that rests shows.
    pub lit: f32,
}

impl Moment {
    /// The field with no light and no clock: what a field that may not move shows.
    pub const STILL: Moment = Moment { tick: 0, lit: 0.0 };
}

/// The time at which `tick` begins, in seconds.
pub fn seconds_of(tick: u32) -> f32 {
    tick as f32 / TICKS_A_SECOND as f32
}

/// How many columns and rows of cells a pane of `width` by `height` points holds (the last of each may be cut by the pane's edge).
pub fn grid(width: f32, height: f32) -> (u32, u32) {
    ((width.max(0.0) / CELL_W).ceil() as u32, (height.max(0.0) / CELL_H).ceil() as u32)
}

/// SplitMix64's finaliser: a good spread of every bit of the input.
fn mix(z: u64) -> u64 {
    let z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number from 0 up to but not including 1, the same for the same `(seed, stream, n)`.
fn unit(seed: u64, stream: u64, n: u64) -> f32 {
    let spread = mix(seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ n.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    (mix(spread) >> 40) as f32 / 16_777_216.0
}

/// 0 up to 1 along a curve with no slope at either end.
pub(super) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn between(range: (f32, f32), share: f32) -> f32 {
    range.0 + (range.1 - range.0) * share
}

/// What a cell is, whatever the time: asked for once for each cell of a pane and kept by the painter, since none of it changes while the seed is the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Static {
    /// The cell's own number, which every letter it takes is drawn from.
    key: u64,
    /// 0 to 1: how much of the neutral ink's range the cell wears.
    pub weight: f32,
    /// How long the cell keeps a letter, in seconds, and where in that it begins.
    period: f32,
    phase: f32,
    /// 0 to 1: the noise that lets the cell stand with no light on it.
    noise: f32,
}

/// The cell at `col`, `row` of the pane with this seed.
pub fn static_of(seed: u64, col: u32, row: u32) -> Static {
    let key = mix(mix(seed ^ 0xA5A5_1F1F_0D0D_7B7B) ^ ((u64::from(row) << 32) | u64::from(col)));
    let at = |stream: u64| (mix(key ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 40) as f32 / 16_777_216.0;
    let noise = REGION_SHARE * region_noise(seed, col, row) + (1.0 - REGION_SHARE) * run_noise(seed, col, row);
    Static { key, weight: at(1), period: between(RE_ROLL, at(2)), phase: at(3), noise }
}

/// The noise along a row: a value at every ninth cell or so, smoothly taken from one to the next, so that cells that stand come in runs.
fn run_noise(seed: u64, col: u32, row: u32) -> f32 {
    let along = col as f32 / RUN_CELLS;
    let first = along.floor();
    let share = smooth(along - first);
    let at = |lattice: f32| unit(seed, 0x7001, (u64::from(row) << 32) | u64::from(lattice as u32));
    let (a, b) = (at(first), at(first + 1.0));
    a + (b - a) * share
}

/// The noise over the pane: a value at every corner of a lattice of `REGION_COLS` by `REGION_ROWS` cells, smoothly taken from one to the next both ways, so
/// that the cells that stand gather in a few regions.
fn region_noise(seed: u64, col: u32, row: u32) -> f32 {
    let (across, down) = (col as f32 / REGION_COLS, row as f32 / REGION_ROWS);
    let (left, top) = (across.floor(), down.floor());
    let (along, below) = (smooth(across - left), smooth(down - top));
    let at = |x: f32, y: f32| unit(seed, 0x7002, (u64::from(y as u32) << 32) | u64::from(x as u32));
    let upper = at(left, top) + (at(left + 1.0, top) - at(left, top)) * along;
    let lower = at(left, top + 1.0) + (at(left + 1.0, top + 1.0) - at(left, top + 1.0)) * along;
    upper + (lower - upper) * below
}

/// A ring of light: where it begins, when, and how it travels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Where the ring begins, in points from the pane's corner.
    pub x: f32,
    pub y: f32,
    /// When it begins, in seconds on the field's clock, and how long it lives.
    pub born: f32,
    pub life: f32,
    /// How fast its edge travels, in points a second.
    pub speed: f32,
    /// 0 to 1: how bright it comes up.
    pub strength: f32,
    /// How far to each side of its radius its soft edge reaches when it begins, and how much farther for each point that it has travelled.
    pub width: f32,
    pub growth: f32,
}

impl Ring {
    /// A ring that is nothing: the filling of the unused places of a `Wake`.
    const NONE: Ring = Ring { x: 0.0, y: 0.0, born: 0.0, life: 1.0, speed: 0.0, strength: 0.0, width: WIDTH0, growth: 0.0 };

    /// The ring that the pointer sends out from `x`, `y` at `born`, as strong as `strength` (`SPARK_STRENGTH`'s range) and as much wider as it is stronger.
    pub fn spark(x: f32, y: f32, born: f32, strength: f32) -> Ring {
        let strength = strength.clamp(SPARK_STRENGTH.0, SPARK_STRENGTH.1);
        Ring { x, y, born, life: SPARK_LIFE, speed: SPARK_SPEED, strength, width: SPARK_WIDTH * (strength + 0.15), growth: SPARK_GROWTH }
    }

    /// The ring that a press at `x`, `y` sends out at `born`: whole, and as wide as the calm rings.
    pub fn press(x: f32, y: f32, born: f32) -> Ring {
        Ring { x, y, born, life: PRESS_LIFE, speed: PRESS_SPEED, strength: 1.0, width: WIDTH0, growth: WIDTH_GROWTH }
    }

    /// How far the ring's edge has travelled at `time` (none before it begins).
    pub fn radius(&self, time: f32) -> f32 {
        self.speed * (time - self.born).max(0.0)
    }

    /// How far to each side of its radius the ring's soft edge reaches at `time`.
    pub fn half_width(&self, time: f32) -> f32 {
        self.width + self.growth * self.radius(time)
    }

    /// 0 to 1, how much of its strength the ring has at `time`: nothing before and after its life, up from nothing in its first `ATTACK`, and down again
    /// to nothing at its end.
    pub fn envelope(&self, time: f32) -> f32 {
        let age = (time - self.born) / self.life;
        if !(0.0..1.0).contains(&age) {
            return 0.0;
        }
        smooth(age / ATTACK) * (1.0 - age).powf(1.4)
    }
}

/// The ring of slot `slot` of this seed's field, or none where the slot has none. `size` is the pane's, in points: a ring begins at a place that is a share
/// of it, so a pane that is made wider or narrower keeps its rings where they were.
pub fn ring_of(seed: u64, slot: i64, size: (f32, f32)) -> Option<Ring> {
    // A slot is told by its number from -64 on, which is before any moment of a field: the first rings are already on their way when it is born.
    let n = (slot + 64) as u64;
    if unit(seed, 0x6001, n) < SKIP_ODDS {
        return None;
    }
    let share = |stream: u64| unit(seed, stream, n);
    Some(Ring {
        x: (0.08 + 0.84 * share(0x6002)) * size.0,
        y: (0.10 + 0.80 * share(0x6003)) * size.1,
        born: slot as f32 * SLOT + (share(0x6004) - 0.5) * 2.0 * JITTER,
        life: between(LIFE, share(0x6005)),
        speed: between(SPEED, share(0x6006)),
        strength: between(STRENGTH, share(0x6007)),
        width: WIDTH0,
        growth: WIDTH_GROWTH,
    })
}

/// A ring as one frame uses it: what is the same for every cell is worked out once.
#[derive(Clone, Copy, Debug, Default)]
struct Live {
    x: f32,
    y: f32,
    radius: f32,
    half: f32,
    gain: f32,
    /// The squares of the nearest and the farthest distance at which a cell has any light from the ring.
    near_squared: f32,
    far_squared: f32,
}

impl Live {
    /// `ring` at `time`, with `gain` of its light (its strength and the envelope's share, which the caller has worked out).
    fn of(ring: &Ring, time: f32, gain: f32) -> Live {
        let (radius, half) = (ring.radius(time), ring.half_width(time));
        let near = (radius - half).max(0.0);
        let far = radius + half;
        Live { x: ring.x, y: ring.y, radius, half, gain, near_squared: near * near, far_squared: far * far }
    }

    /// What is left dark of the point `x`, `y` by this ring: 1 where it has no light, less where its soft edge passes.
    fn dark_at(&self, x: f32, y: f32) -> f32 {
        let (dx, dy) = (x - self.x, y - self.y);
        let distance_squared = dx * dx + dy * dy;
        if distance_squared >= self.far_squared || distance_squared <= self.near_squared {
            return 1.0;
        }
        let band = 1.0 - ((distance_squared.sqrt() - self.radius).abs() / self.half).min(1.0);
        1.0 - self.gain * smooth(band)
    }
}

/// What the pointer has sent out and how much it holds the field, at one instant: the rings that are alive on the field's clock `now`, which may be
/// finer than the picture's tick (a ring that travels five hundred points a second is drawn thirty times a second, the letters still changing at the
/// tick's pace), and `engaged`, 0 to 1, how much of the calm rings the pointer has taken away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    now: f32,
    engaged: f32,
    rings: [Ring; MAX_SPARKS],
    count: usize,
}

impl Wake {
    /// The field when no pointer has done anything: the calm rings alone.
    pub const NONE: Wake = Wake { now: 0.0, engaged: 0.0, rings: [Ring::NONE; MAX_SPARKS], count: 0 };

    /// The wake at `now` of the rings `rings` (the first `MAX_SPARKS` are kept) with the pointer holding the field as much as `engaged`.
    pub fn new(now: f32, engaged: f32, rings: &[Ring]) -> Wake {
        let mut wake = Wake { now, engaged: engaged.clamp(0.0, 1.0), ..Wake::NONE };
        for ring in rings.iter().take(MAX_SPARKS) {
            wake.rings[wake.count] = *ring;
            wake.count += 1;
        }
        wake
    }

    /// The rings that the pointer has sent out and that have not ended.
    pub fn rings(&self) -> &[Ring] {
        &self.rings[..self.count]
    }

    /// 0 to 1: how much of the calm rings the pointer has taken away.
    #[cfg(test)]
    pub fn engaged(&self) -> f32 {
        self.engaged
    }

    /// The time on the field's clock that its rings are told at, in seconds.
    #[cfg(test)]
    pub fn now(&self) -> f32 {
        self.now
    }
}

/// The columns of one row that the rings reach, a span for each ring.
#[derive(Clone, Copy, Debug)]
struct Reach {
    spans: [(i64, i64); MAX_RINGS],
    count: usize,
}

impl Reach {
    fn holds(&self, col: i64) -> bool {
        self.spans[..self.count].iter().any(|&(first, last)| col >= first && col <= last)
    }
}

/// The letter and the light of one cell at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Which of `CHARS` the cell shows, or none where it is blank.
    pub glyph: Option<u8>,
    /// 0 to 1: how much of the neutral ink's range it wears.
    pub weight: f32,
    /// 0 to `LIGHT_MAX`: how lit it is.
    pub light: f32,
}

/// The field at one moment, ready to be asked about its cells.
pub struct Field {
    time: f32,
    calm: f32,
    /// The calm rings first (the first `ambient` of them) and then the pointer's.
    live: [Live; MAX_RINGS],
    ambient: usize,
    count: usize,
}

impl Field {
    /// The field of `seed` at `moment`, in a pane of `size` points. It has the calm rings alone: what the pointer has sent out is `with_wake`.
    pub fn new(seed: u64, moment: Moment, size: (f32, f32)) -> Field {
        let time = seconds_of(moment.tick);
        let mut field = Field { time, calm: moment.lit.clamp(0.0, 1.0), live: [Live::default(); MAX_RINGS], ambient: 0, count: 0 };
        // A field with no calm has no calm rings (their light is the calm's share of it): the neutral layer alone costs the engine nothing.
        if field.calm > 0.0 {
            // The rings alive now began in a slot that is at most `LIFE.1` seconds back and `JITTER` ahead.
            let first = ((time - LIFE.1 - JITTER) / SLOT).floor() as i64;
            let last = ((time + JITTER) / SLOT).floor() as i64;
            for slot in first..=last {
                let Some(ring) = ring_of(seed, slot, size) else { continue };
                let gain = ring.strength * ring.envelope(time);
                if gain <= 0.0 || field.count == MAX_LIVE {
                    continue;
                }
                field.live[field.count] = Live::of(&ring, time, gain);
                field.count += 1;
            }
            field.ambient = field.count;
        }
        field
    }

    /// The same field with what the pointer has sent out: its rings join the calm ones, lit as they are at the wake's own time, and the calm rings are as
    /// much quieter as the pointer holds the field. A wake of nothing leaves the field as it was, to the last bit.
    pub fn with_wake(mut self, wake: &Wake) -> Field {
        if wake.engaged > 0.0 {
            let keep = 1.0 - AMBIENT_YIELD * wake.engaged;
            for ring in &mut self.live[..self.ambient] {
                ring.gain *= keep;
            }
        }
        for ring in wake.rings() {
            let gain = ring.strength * ring.envelope(wake.now);
            if gain <= 0.0 || self.count == MAX_RINGS {
                continue;
            }
            self.live[self.count] = Live::of(ring, wake.now, gain);
            self.count += 1;
        }
        self
    }

    /// How many rings are alive at this moment, the pointer's among them.
    #[cfg(test)]
    pub fn rings(&self) -> usize {
        self.count
    }

    /// How many of those are the pointer's.
    #[cfg(test)]
    pub fn sparks(&self) -> usize {
        self.count - self.ambient
    }

    /// What the calm rings leave dark of the point `x`, `y` (1 where none reaches it) and what the pointer's leave dark of it.
    fn dark_at(&self, x: f32, y: f32) -> (f32, f32) {
        let (mut by_calm, mut by_sparks) = (1.0, 1.0);
        for ring in &self.live[..self.ambient] {
            by_calm *= ring.dark_at(x, y);
        }
        for ring in &self.live[self.ambient..self.count] {
            by_sparks *= ring.dark_at(x, y);
        }
        (by_calm, by_sparks)
    }

    /// How lit the point `x`, `y` (in points from the pane's corner) is: 0 to `LIGHT_MAX`, and 0 in the top `FIRST_ROW_BAND` of the pane. The calm rings'
    /// light is the calm's share of it and the pointer's rings' is whole, and the two are one light, as two lamps are: where both reach the point it is
    /// lit as much as either lights it, and more.
    pub fn light(&self, x: f32, y: f32) -> f32 {
        let guard = smooth((y - FIRST_ROW_BAND) / GUARD_RAMP);
        if guard <= 0.0 || self.count == 0 {
            return 0.0;
        }
        let (dark_by_calm, dark_by_sparks) = self.dark_at(x, y);
        if self.count == self.ambient {
            // The calm rings alone: the way it was written before the pointer had rings, so that a field with no wake is the same bit for bit.
            return ((1.0 - dark_by_calm) * guard * self.calm).min(LIGHT_MAX);
        }
        ((1.0 - (1.0 - (1.0 - dark_by_calm) * self.calm) * dark_by_sparks) * guard).min(LIGHT_MAX)
    }

    /// What the cell at `col`, `row` is at this moment: it stands where its noise and a share of its light reach `PRESENT_AT`. The painter asks for a whole
    /// row at a time (`row`); this is the rule written for one cell, which the tests hold the row to.
    #[cfg(test)]
    pub fn cell(&self, col: u32, row: u32, own: &Static) -> Cell {
        let light = self.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
        if own.noise + light * LIGHT_PULL < PRESENT_AT {
            return Cell { glyph: None, weight: own.weight, light: 0.0 };
        }
        Cell { glyph: Some(self.letter(own, light)), weight: own.weight, light }
    }

    /// Where along the row whose middle is at `y` a ring has any light: for each ring alive, the columns from its first to its last that its far edge reaches
    /// (a column or two wider than it needs, since all that a cell outside the spans is spared is the arithmetic of a light that is none).
    fn reach(&self, y: f32) -> Reach {
        let mut reach = Reach { spans: [(0, 0); MAX_RINGS], count: 0 };
        if self.count == 0 || smooth((y - FIRST_ROW_BAND) / GUARD_RAMP) <= 0.0 {
            return reach;
        }
        for ring in &self.live[..self.count] {
            let across = ring.far_squared - (y - ring.y) * (y - ring.y);
            if across <= 0.0 {
                continue;
            }
            let half = across.sqrt();
            let first = ((ring.x - half) / CELL_W - 0.5).floor() as i64 - 1;
            let last = ((ring.x + half) / CELL_W - 0.5).ceil() as i64 + 1;
            reach.spans[reach.count] = (first, last);
            reach.count += 1;
        }
        reach
    }

    /// Tells `each` the column and the cell of every cell of `row` that stands at this moment, in order of column, `own` being the statics of the row. They are
    /// the cells that `cell` gives where it gives a letter, and the same values: a cell no ring reaches is left to its noise without asking for its light.
    pub fn row(&self, row: u32, own: &[Static], mut each: impl FnMut(u32, Cell)) {
        let y = (row as f32 + 0.5) * CELL_H;
        let reach = self.reach(y);
        for (col, own) in own.iter().enumerate() {
            let col = col as u32;
            let light = if reach.holds(i64::from(col)) { self.light((col as f32 + 0.5) * CELL_W, y) } else { 0.0 };
            if own.noise + light * LIGHT_PULL < PRESENT_AT {
                continue;
            }
            each(col, Cell { glyph: Some(self.letter(own, light)), weight: own.weight, light });
        }
    }

    /// The letter a cell shows: it keeps one for its own period, or, lit, takes another `FLICKER_HZ` times a second.
    fn letter(&self, own: &Static, light: f32) -> u8 {
        let round = if light >= FLICKER_FROM {
            (1u64 << 40) | (self.time * FLICKER_HZ + own.phase * 3.0).floor() as u64
        } else {
            ((self.time + own.phase * own.period) / own.period).floor() as u64
        };
        (mix(own.key ^ round.wrapping_mul(0xD6E8_FEB8_6659_FD93)) % CHARS.len() as u64) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (1024.0, 700.0);

    /// A pane's whole grid of cells at one moment, as the painter would ask for it.
    fn picture(seed: u64, moment: Moment, size: (f32, f32)) -> Vec<Cell> {
        let (cols, rows) = grid(size.0, size.1);
        let field = Field::new(seed, moment, size);
        let mut cells = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                cells.push(field.cell(col, row, &static_of(seed, col, row)));
            }
        }
        cells
    }

    #[test]
    fn the_same_seed_and_time_give_the_same_glyph_and_light() {
        for seed in [0, 1, 7, 0xDEAD_BEEF] {
            for tick in [0, 1, 11, 12, 240, 5_000] {
                let moment = Moment { tick, lit: 1.0 };
                assert_eq!(picture(seed, moment, SIZE), picture(seed, moment, SIZE), "seed {seed} at tick {tick}");
            }
        }
        assert_ne!(picture(1, Moment { tick: 100, lit: 1.0 }, SIZE), picture(2, Moment { tick: 100, lit: 1.0 }, SIZE), "two panes do not share a field");
    }

    #[test]
    fn light_stays_under_its_ceiling_and_there_is_light_to_see() {
        let mut most = 0.0f32;
        for seed in 0..6 {
            for tick in (0..2_400).step_by(5) {
                for cell in picture(seed, Moment { tick, lit: 1.0 }, SIZE) {
                    assert!(cell.light >= 0.0 && cell.light <= LIGHT_MAX, "light {} at seed {seed} tick {tick}", cell.light);
                    most = most.max(cell.light);
                }
            }
        }
        assert!(most > 0.4, "no ring ever lit a cell above {most}");
    }

    #[test]
    fn no_ring_reaches_the_row_of_the_first_message() {
        // The rows whose top is above `FIRST_ROW_BAND` are the first message's, whatever the seed and the time.
        let band_rows = (FIRST_ROW_BAND / CELL_H).floor() as u32;
        for seed in 0..8 {
            for tick in (0..3_000).step_by(7) {
                let (cols, _) = grid(SIZE.0, SIZE.1);
                let field = Field::new(seed, Moment { tick, lit: 1.0 }, SIZE);
                for row in 0..band_rows {
                    for col in 0..cols {
                        let light = field.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                        assert_eq!(light, 0.0, "seed {seed} tick {tick} row {row} col {col}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_calm_of_nothing_is_the_neutral_layer_alone() {
        for tick in [0, 40, 400, 4_000] {
            for cell in picture(3, Moment { tick, lit: 0.0 }, SIZE) {
                assert_eq!(cell.light, 0.0);
            }
        }
    }

    #[test]
    fn rings_are_a_function_of_the_seed_and_their_slot() {
        // A ring that is alive in two moments is the same ring: asked from different ticks it begins at the same time in the same place.
        for seed in [4, 5, 6] {
            for slot in -5..40 {
                assert_eq!(ring_of(seed, slot, SIZE), ring_of(seed, slot, SIZE));
            }
        }
        let (a, b) = (ring_of(4, 3, SIZE), ring_of(4, 3, (2.0 * SIZE.0, SIZE.1)));
        let (a, b) = (a.expect("slot 3 of seed 4 has a ring"), b.expect("and so for the wider pane"));
        assert_eq!((a.born, a.life, a.speed, a.strength), (b.born, b.life, b.speed, b.strength), "the size changes where, not when");
        assert!((b.x - 2.0 * a.x).abs() < 0.01 && (b.y - a.y).abs() < 0.01, "a ring keeps its place as a share of the pane");
    }

    #[test]
    fn a_ring_travels_outwards_comes_up_from_nothing_and_ends() {
        let ring = ring_of(9, 2, SIZE).or_else(|| ring_of(9, 3, SIZE)).expect("one of two slots has a ring");
        assert_eq!(ring.envelope(ring.born - 0.1), 0.0);
        assert_eq!(ring.envelope(ring.born), 0.0, "it comes up from nothing");
        assert!(ring.envelope(ring.born + ring.life) < 1e-6, "and goes down to nothing (what is left is the rounding of a time that is a hair short of its end)");
        assert_eq!(ring.envelope(ring.born + ring.life + 3.0), 0.0);
        let mut last = ring.radius(ring.born);
        for step in 1..=20 {
            let radius = ring.radius(ring.born + ring.life * step as f32 / 20.0);
            assert!(radius > last, "the edge only goes out");
            last = radius;
        }
        let peak = (0..100).map(|step| ring.envelope(ring.born + ring.life * step as f32 / 100.0)).fold(0.0f32, f32::max);
        assert!(peak > 0.5 && peak <= 1.0, "peak {peak}");
    }

    #[test]
    fn there_are_never_more_rings_than_there_is_room_for() {
        let mut most = 0;
        for seed in 0..40 {
            for tick in (0..1_200).step_by(3) {
                let field = Field::new(seed, Moment { tick, lit: 1.0 }, SIZE);
                most = most.max(field.rings());
            }
        }
        assert!((2..=MAX_LIVE).contains(&most), "most rings at once {most}");
        // The slots are what the bound is counted from: a ring lives at most LIFE.1 s and a slot comes every SLOT.
        assert!(((LIFE.1 + 2.0 * JITTER) / SLOT).ceil() as usize <= MAX_LIVE);
    }

    #[test]
    fn the_neutral_layer_gathers_in_regions_and_a_lit_cell_stands_far_oftener() {
        // Three cells in ten or so stand with no light on it, and they are not spread evenly: some regions of the pane (`REGION_COLS` by `REGION_ROWS` cells)
        // hold runs of letters and others are bare.
        let (cols, rows) = grid(SIZE.0, SIZE.1);
        let (mut shares, mut bare, mut busy) = (Vec::new(), 0, 0);
        for seed in 1..=6u64 {
            let cells = picture(seed, Moment { tick: 600, lit: 0.0 }, SIZE);
            shares.push(cells.iter().filter(|cell| cell.glyph.is_some()).count() as f32 / cells.len() as f32);
            for (top, left) in (0..rows).step_by(REGION_ROWS as usize).flat_map(|top| (0..cols).step_by(REGION_COLS as usize).map(move |left| (top, left))) {
                let block: Vec<&Cell> = (top..(top + REGION_ROWS as u32).min(rows))
                    .flat_map(|row| (left..(left + REGION_COLS as u32).min(cols)).map(move |col| (row, col)))
                    .map(|(row, col)| &cells[(row * cols + col) as usize])
                    .collect();
                let share = block.iter().filter(|cell| cell.glyph.is_some()).count() as f32 / block.len() as f32;
                bare += usize::from(share == 0.0);
                busy += usize::from(share >= 0.25);
            }
        }
        let mean = shares.iter().sum::<f32>() / shares.len() as f32;
        assert!((0.25..0.45).contains(&mean), "the neutral layer fills {mean} of the cells: {shares:?}");
        assert!(bare >= 10 && busy >= 6, "{bare} regions are bare and {busy} are busy: the layer is spread evenly");
        // Where a ring is bright, most of the cells stand: well above the neutral layer's three in ten.
        let (mut lit, mut stood) = (0usize, 0usize);
        for tick in (0..1_200).step_by(9) {
            for cell in picture(11, Moment { tick, lit: 1.0 }, SIZE) {
                if cell.light >= 0.5 {
                    lit += 1;
                    stood += usize::from(cell.glyph.is_some());
                }
            }
        }
        assert!(lit > 500, "too little light was seen: {lit} cells");
        assert!(stood as f32 / lit as f32 > 0.6, "{stood} of {lit} brightly lit cells stand");
    }

    #[test]
    fn a_row_tells_the_cells_that_stand_as_cell_does() {
        // `row` is the painter's way, which spares the cells that no ring reaches; its answer is `cell`'s, for every seed, moment and size.
        for (seed, size) in [(1u64, SIZE), (7, (560.0, 700.0)), (13, (300.0, 400.0)), (0xBEEF, (1600.0, 900.0))] {
            let (cols, rows) = grid(size.0, size.1);
            let statics: Vec<Static> = (0..rows).flat_map(|row| (0..cols).map(move |col| static_of(seed, col, row))).collect();
            for tick in (0..2_400).step_by(37).chain([24_000]) {
                for lit in [0.0, 0.4, 1.0] {
                    let field = Field::new(seed, Moment { tick, lit }, size);
                    for row in 0..rows {
                        let mut told = Vec::new();
                        field.row(row, &statics[(row * cols) as usize..((row + 1) * cols) as usize], |col, cell| told.push((col, cell)));
                        let wanted: Vec<(u32, Cell)> = (0..cols)
                            .map(|col| (col, field.cell(col, row, &statics[(row * cols + col) as usize])))
                            .filter(|(_, cell)| cell.glyph.is_some())
                            .collect();
                        assert_eq!(told, wanted, "seed {seed} tick {tick} lit {lit} row {row}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_letter_is_in_the_table_and_the_neutral_layer_is_slow() {
        let (cols, rows) = grid(SIZE.0, SIZE.1);
        let mut changed = 0usize;
        let mut stood = 0usize;
        for seed in [2u64, 3] {
            let before = picture(seed, Moment { tick: 1_000, lit: 0.0 }, SIZE);
            let after = picture(seed, Moment { tick: 1_000 + TICKS_A_SECOND, lit: 0.0 }, SIZE);
            assert_eq!(before.len(), (cols * rows) as usize);
            for (a, b) in before.iter().zip(&after) {
                assert!(a.glyph.is_none_or(|glyph| (glyph as usize) < CHARS.len()));
                if a.glyph.is_some() && b.glyph.is_some() {
                    stood += 1;
                    changed += usize::from(a.glyph != b.glyph);
                }
            }
        }
        // A cell takes a new letter once in its period (3 to 9 s) and the new one may be the old one: a second of the field changes about a fifth of it.
        let share = changed as f32 / stood as f32;
        assert!(share < 0.33, "{share} of the standing cells changed in one second");
        assert!(share > 0.05, "the neutral layer does not move: {share}");
    }

    #[test]
    fn the_picture_changes_only_with_the_tick() {
        for tick in [5u32, 600] {
            let now = Moment { tick, lit: 0.5 };
            assert_eq!(picture(1, now, SIZE), picture(1, now, SIZE));
            assert_ne!(picture(1, now, SIZE), picture(1, Moment { tick: tick + 12, lit: 0.5 }, SIZE));
        }
        assert_eq!(seconds_of(0), 0.0);
        assert_eq!(seconds_of(TICKS_A_SECOND), 1.0);
        assert_eq!(seconds_of(24), 2.0);
    }

    /// The same as `picture`, with what the pointer has sent out.
    fn picture_with(seed: u64, moment: Moment, size: (f32, f32), wake: &Wake) -> Vec<Cell> {
        let (cols, rows) = grid(size.0, size.1);
        let field = Field::new(seed, moment, size).with_wake(wake);
        let mut cells = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                cells.push(field.cell(col, row, &static_of(seed, col, row)));
            }
        }
        cells
    }

    /// How many cells are lit at least `from`.
    fn lit_cells(cells: &[Cell], from: f32) -> usize {
        cells.iter().filter(|cell| cell.light >= from).count()
    }

    /// The moment of the rest layer at tick 120 (ten seconds): no calm rings, so that what is lit is the pointer's.
    const QUIET: Moment = Moment { tick: 120, lit: 0.0 };

    #[test]
    fn a_wake_of_nothing_leaves_the_field_as_it_was_to_the_last_bit() {
        for seed in [0u64, 3, 0xBEEF] {
            for tick in [0, 17, 120, 2_000] {
                for lit in [0.0, 0.5, 1.0] {
                    let moment = Moment { tick, lit };
                    let plain = picture(seed, moment, SIZE);
                    assert_eq!(plain, picture_with(seed, moment, SIZE, &Wake::NONE), "seed {seed} tick {tick} lit {lit}");
                    // A wake that has a time and holds nothing (the pointer is not over the pane) is as good as none; one that holds the field but has no ring
                    // takes the calm rings back by its share, which is no light where there is none.
                    assert_eq!(plain, picture_with(seed, moment, SIZE, &Wake::new(12.5, 0.0, &[])), "seed {seed} tick {tick} lit {lit}");
                }
            }
        }
    }

    #[test]
    fn a_ring_of_the_pointer_lights_its_edge_and_neither_its_middle_nor_what_it_has_not_reached() {
        let ring = Ring::spark(500.0, 350.0, 10.0, 1.0);
        let wake = Wake::new(10.4, 1.0, &[ring]);
        let field = Field::new(1, QUIET, SIZE).with_wake(&wake);
        assert_eq!(field.sparks(), 1);
        assert!((ring.radius(10.4) - 200.0).abs() < 1e-3, "its edge has gone 200 points in 0.4 s: {}", ring.radius(10.4));
        for (x, y) in [(700.0, 350.0), (500.0, 550.0), (500.0 - 141.0, 350.0 + 141.0)] {
            assert!(field.light(x, y) > 0.4, "the edge, at {x} {y}: {}", field.light(x, y));
        }
        assert_eq!(field.light(500.0, 350.0), 0.0, "the place where it began is dark once the ring has left it");
        assert_eq!(field.light(520.0, 360.0), 0.0, "and so is what is near it");
        assert_eq!(field.light(1000.0, 350.0), 0.0, "a point that the edge has not reached is dark");
        assert_eq!(field.light(500.0, 70.0), 0.0, "the first message's band has none, though the edge passes it");
        // The cells of the whole pane: a ring of letters around the pointer's place and a bare middle.
        let cells = picture_with(1, QUIET, SIZE, &wake);
        let (cols, _) = grid(SIZE.0, SIZE.1);
        let middle = |col: u32, row: u32| cells[(row * cols + col) as usize];
        let (centre_col, centre_row) = ((500.0 / CELL_W) as u32, (350.0 / CELL_H) as u32);
        for col in centre_col - 6..=centre_col + 6 {
            for row in centre_row - 3..=centre_row + 3 {
                assert_eq!(middle(col, row).light, 0.0, "col {col} row {row}");
            }
        }
        assert!(lit_cells(&cells, 0.3) > 150, "{} cells are lit around its edge", lit_cells(&cells, 0.3));
    }

    #[test]
    fn a_ring_of_the_pointer_travels_five_hundred_points_a_second_and_is_gone_in_a_second_and_a_half() {
        let ring = Ring::spark(0.0, 0.0, 0.0, 1.0);
        assert!((ring.radius(0.4) - 200.0).abs() < 1e-3 && (ring.radius(0.9) - 450.0).abs() < 1e-3, "the video's 190 points at 0.4 s and 450 at 0.9 s");
        assert_eq!(ring.envelope(-0.1), 0.0);
        assert_eq!(ring.envelope(0.0), 0.0, "it comes up from nothing, in a tenth of a second or so");
        assert!(ring.envelope(0.15) > 0.7);
        assert!(ring.envelope(SPARK_LIFE) < 1e-6 && ring.envelope(SPARK_LIFE + 1.0) == 0.0);
        // The light goes down by about half in every half second, as the video's does.
        let ratio = ring.envelope(0.9) / ring.envelope(0.4);
        assert!((0.3..0.6).contains(&ratio), "the light at 0.9 s is {ratio} of what it was at 0.4 s");
        // The edge is about 80 points to each side at 190 out and 130 at 450, and goes on widening.
        let edge = |at: f32| ring.half_width(at);
        assert!((70.0..=100.0).contains(&edge(0.4)) && (115.0..=150.0).contains(&edge(0.9)), "{} and {}", edge(0.4), edge(0.9));
        assert!(edge(0.2) < edge(0.4) && edge(0.4) < edge(0.9));
    }

    #[test]
    fn the_light_of_a_ring_goes_down_with_time_and_is_none_when_its_life_is_over() {
        let ring = Ring::spark(300.0, 400.0, 10.0, 1.0);
        let at_edge = |age: f32| Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + age, 1.0, &[ring])).light(300.0 + ring.radius(10.0 + age), 400.0);
        let seen: Vec<f32> = [0.2, 0.5, 0.8, 1.1, 1.4].iter().map(|&age| at_edge(age)).collect();
        assert!(seen.windows(2).all(|pair| pair[1] < pair[0]), "it only goes down: {seen:?}");
        assert!(seen[0] > 0.7 && seen[4] < 0.1, "{seen:?}");
        assert_eq!(at_edge(SPARK_LIFE + 0.01), 0.0);
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + SPARK_LIFE + 0.01, 1.0, &[ring])).sparks(), 0, "a ring that has ended is not alive");
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(9.9, 1.0, &[ring])).sparks(), 0, "nor one that has not begun");
    }

    #[test]
    fn a_faster_pointer_lights_more_cells_and_wider() {
        let at = |strength: f32| picture_with(5, QUIET, SIZE, &Wake::new(10.5, 1.0, &[Ring::spark(500.0, 380.0, 10.0, strength)]));
        let (weak, strong) = (at(SPARK_STRENGTH.0), at(SPARK_STRENGTH.1));
        let (weak_lit, strong_lit) = (lit_cells(&weak, 0.2), lit_cells(&strong, 0.2));
        assert!(strong_lit as f32 > weak_lit as f32 * 1.25, "{strong_lit} cells lit by the quick pointer and {weak_lit} by the slow");
        let peak = |cells: &[Cell]| cells.iter().map(|cell| cell.light).fold(0.0f32, f32::max);
        assert!(peak(&strong) > peak(&weak) + 0.1, "{} over {}", peak(&strong), peak(&weak));
        // The quick ring's soft edge is wider than the slow ring's by a seventh at half a second and by a third as it begins.
        let (quick, slow) = (Ring::spark(0.0, 0.0, 0.0, 1.0), Ring::spark(0.0, 0.0, 0.0, 0.7));
        assert!(quick.half_width(0.5) > slow.half_width(0.5) * 1.1 && quick.half_width(0.0) > slow.half_width(0.0) * 1.3);
    }

    #[test]
    fn the_pointers_rings_never_light_the_first_messages_band_and_never_pass_the_ceiling() {
        let rings = [Ring::spark(500.0, 30.0, 9.7, 1.0), Ring::spark(520.0, 200.0, 9.8, 1.0), Ring::spark(100.0, 600.0, 9.9, 1.0), Ring::press(700.0, 100.0, 9.95)];
        for tick in [118, 120, 126] {
            for lit in [0.0, 1.0] {
                let field = Field::new(4, Moment { tick, lit }, SIZE).with_wake(&Wake::new(seconds_of(tick) + 0.3, 0.0, &rings));
                let (cols, rows) = grid(SIZE.0, SIZE.1);
                let band_rows = (FIRST_ROW_BAND / CELL_H).floor() as u32;
                let mut most = 0.0f32;
                for row in 0..rows {
                    for col in 0..cols {
                        let light = field.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                        assert!(light >= 0.0 && light <= LIGHT_MAX, "light {light} at col {col} row {row}");
                        assert!(row >= band_rows || light == 0.0, "col {col} row {row} is in the band and has light {light}");
                        most = most.max(light);
                    }
                }
                assert!(most > 0.15, "the rings were seen at all: {most}");
            }
        }
    }

    #[test]
    fn the_calm_rings_step_back_while_the_pointer_holds_the_field_and_come_again_without_a_jump() {
        let total = |moment: Moment, engaged: f32| -> f32 {
            let (cols, rows) = grid(SIZE.0, SIZE.1);
            let field = Field::new(7, moment, SIZE).with_wake(&Wake::new(seconds_of(moment.tick), engaged, &[]));
            (0..rows).flat_map(|row| (0..cols).map(move |col| (row, col))).map(|(row, col)| field.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H)).sum()
        };
        // The moment of the first minute with the most calm light.
        let moment = (10..60u32).map(|second| Moment { tick: second * TICKS_A_SECOND, lit: 1.0 }).max_by(|a, b| total(*a, 0.0).total_cmp(&total(*b, 0.0))).unwrap();
        let calm = total(moment, 0.0);
        assert!(calm > 100.0, "the calm rings light the field: {calm}");
        let held = total(moment, 1.0);
        assert!(held < calm * 0.35 && held > 0.0, "held, the calm rings are quieter ({held} of {calm}) and not gone");
        // A way between, in steps of a thirty-second: each step changes the whole by a little.
        let mut last = calm;
        for step in 1..=32 {
            let now = total(moment, step as f32 / 32.0);
            assert!(now <= last + 1e-3, "it only goes down as the hold comes in");
            assert!(last - now < calm * 0.08, "a step of the hold moves the light by {} of {calm}: no jump", last - now);
            last = now;
        }
    }

    #[test]
    fn the_pointers_light_and_the_calm_light_are_one_light() {
        // Two lamps: a point that both reach is lit at least as much as either lights it, and somewhere more than both.
        let ring = Ring::spark(520.0, 380.0, 35.0, 1.0);
        let moment = Moment { tick: 36 * TICKS_A_SECOND, lit: 1.0 };
        let wake = Wake::new(35.6, 0.0, &[ring]);
        // (Where a calm ring is near the pointer's is a matter of the seed; seed 7 has one in this minute.)
        let (calm, spark, both) = (Field::new(7, moment, SIZE), Field::new(7, QUIET, SIZE).with_wake(&wake), Field::new(7, moment, SIZE).with_wake(&wake));
        let (cols, rows) = grid(SIZE.0, SIZE.1);
        let mut more = 0usize;
        for row in 0..rows {
            for col in 0..cols {
                let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                let (a, b, c) = (calm.light(x, y), spark.light(x, y), both.light(x, y));
                assert!(c + 1e-5 >= a.max(b).min(LIGHT_MAX), "{c} is less than {a} or {b} at col {col} row {row}");
                more += usize::from(c > a.max(b) + 0.01);
            }
        }
        assert!(more > 0, "nowhere did the two lights add");
    }

    #[test]
    fn a_row_tells_the_cells_that_stand_as_cell_does_with_the_pointers_rings_too() {
        let rings = [
            Ring::spark(500.0, 300.0, 10.0, 1.0),
            Ring::spark(120.0, 420.0, 10.35, 0.7),
            Ring::press(800.0, 200.0, 10.5),
            Ring::spark(950.0, 650.0, 10.6, 0.85),
        ];
        for (seed, size) in [(1u64, SIZE), (7, (560.0, 700.0)), (0xBEEF, (1600.0, 900.0))] {
            let (cols, rows) = grid(size.0, size.1);
            let statics: Vec<Static> = (0..rows).flat_map(|row| (0..cols).map(move |col| static_of(seed, col, row))).collect();
            for (now, engaged, lit) in [(10.4, 0.0, 0.0), (10.7, 0.5, 1.0), (11.2, 1.0, 1.0), (11.9, 1.0, 0.4)] {
                let moment = Moment { tick: (now * TICKS_A_SECOND as f32) as u32, lit };
                let field = Field::new(seed, moment, size).with_wake(&Wake::new(now, engaged, &rings));
                for row in 0..rows {
                    let mut told = Vec::new();
                    field.row(row, &statics[(row * cols) as usize..((row + 1) * cols) as usize], |col, cell| told.push((col, cell)));
                    let wanted: Vec<(u32, Cell)> = (0..cols)
                        .map(|col| (col, field.cell(col, row, &statics[(row * cols + col) as usize])))
                        .filter(|(_, cell)| cell.glyph.is_some())
                        .collect();
                    assert_eq!(told, wanted, "seed {seed} at {now} s with the hold at {engaged} and the calm at {lit}, row {row}");
                }
            }
        }
    }

    #[test]
    fn a_wake_keeps_the_rings_that_fit_and_a_field_never_holds_more_than_it_has_room_for() {
        let many: Vec<Ring> = (0..20).map(|n| Ring::spark(100.0 + 40.0 * n as f32, 300.0, 10.0, 1.0)).collect();
        let wake = Wake::new(10.3, 0.0, &many);
        assert_eq!(wake.rings().len(), MAX_SPARKS, "the first of them are kept");
        assert_eq!(wake.rings()[0].x, 100.0);
        // The calm rings at their most and the pointer's at their most: the room is the sum, and nothing is dropped from under it.
        let most = (0..60).map(|seed| Field::new(seed, Moment { tick: 600, lit: 1.0 }, SIZE).with_wake(&wake).rings()).max().unwrap();
        assert!(most <= MAX_RINGS && most >= MAX_SPARKS, "{most} rings");
        assert_eq!(Field::new(3, QUIET, SIZE).with_wake(&wake).sparks(), MAX_SPARKS);
    }

    #[test]
    fn a_press_sends_a_ring_as_wide_as_the_calm_ones_that_is_gone_in_a_second_and_a_fifth() {
        let press = Ring::press(400.0, 300.0, 5.0);
        assert_eq!(press.half_width(5.0), WIDTH0, "as wide as a calm ring is when it begins");
        assert!((press.half_width(5.5) - (WIDTH0 + WIDTH_GROWTH * press.radius(5.5))).abs() < 1e-4, "and as it widens");
        assert!(press.envelope(5.0 + PRESS_LIFE - 0.01) < 0.01 && press.envelope(5.0 + PRESS_LIFE) < 1e-6 && press.envelope(5.0 + PRESS_LIFE + 0.5) == 0.0);
        assert!(press.radius(5.0 + PRESS_LIFE) > 600.0, "it crosses most of a pane");
        let field = Field::new(2, QUIET, SIZE).with_wake(&Wake::new(5.3, 0.0, &[press]));
        assert!(field.light(400.0 + press.radius(5.3), 300.0) > 0.5, "it lights the letters as it passes");
    }

    #[test]
    fn the_grid_covers_the_pane() {
        assert_eq!(grid(1024.0, 700.0), (158, 59));
        assert_eq!(grid(300.0, 12.0), (47, 1));
        assert_eq!(grid(0.0, 0.0), (0, 0));
        assert_eq!(grid(-5.0, 20.0), (0, 2));
    }
}
