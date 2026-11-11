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
//! A CLICK on the room sends a ring of its own (`Wake`, the owner's video: what answers a hand there is the click, not the pointer's going about): a ring
//! begins at the place of the click, travels out about seven times as fast as the calm ones, is thick and sharp at its front and drawn out behind it, and is
//! gone in two seconds or when it has left the pane, so the field answers a hand and not a clock. It is the same kind of thing as the calm rings (`Ring`,
//! with another speed, life and band) and lights the cells the same way; what the clicks have sent is told to the field by its caller
//! (`Field::with_wake`), since it is what a person did and not a function of a seed. The calm rings go on under it as they were.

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

/// The share of a ring's life in which it comes up from nothing, and the power of the share that is left that a calm ring's light goes down by.
const ATTACK: f32 = 0.08;
const DECAY: f32 = 1.4;

/// The most rings that can be alive at once: a ring lives `LIFE.1` seconds, a slot comes every `SLOT`, and each may begin `JITTER` early or late.
pub const MAX_LIVE: usize = 8;

/// The ring that a click sends out, read from the owner's video frame by frame (eight rings, each seen two or three times, half a second apart, each about
/// the place where the pointer stood a moment before): its edge travels about 500 points a second (498 over the eight pairs, from 432 to 540), and the light
/// of its band is 3.6, 2.5 and 1.4 of the video's units at 0.35, 0.85 and 1.35 seconds after the click, which goes down more slowly than a calm ring's
/// (`(1 - age) ^ 0.65` of a life of 2.2 seconds, and over its last fifth the rest of the way to nothing). The band is 80 points thick at half its light at
/// the first sighting and wider after: sharp at the front (`CLICK_FRONT`, to nothing in 64 points) and drawn out behind it (`CLICK_TAIL`, 90 points to nothing
/// when it begins and 16 more for each hundred it has travelled).
pub const CLICK_LIFE: f32 = 2.2;
pub const CLICK_SPEED: f32 = 500.0;
const CLICK_FRONT: f32 = 64.0;
const CLICK_TAIL: f32 = 90.0;
const CLICK_TAIL_GROWTH: f32 = 0.16;
const CLICK_DECAY: f32 = 0.65;
const CLICK_CLOSE: f32 = 0.2;
/// How bright a click's ring comes up, 0 to 1 (a calm ring's is `STRENGTH`). The ring is drawn in the field's own inks and the drawn orange goes with the
/// square of the light, so 0.5 brings the first sighting of the ring to the level of the owner's video (3.06 against the 12.1 that 1.0 drew under the
/// creature's colour, measured in pixels of the video's frames); this is the one number to move if the ring is too loud or too quiet.
pub const CLICK_STRENGTH: f32 = 0.5;

/// The most rings of clicks that are alive at once: a fifth click takes the oldest away, which goes in `CULL_FADE` seconds and not at once.
pub const MAX_CLICKS: usize = 4;
pub const CULL_FADE: f32 = 0.35;

/// The room for the rings of clicks: the ones that are alive and the one that is going.
pub const CLICK_ROOM: usize = MAX_CLICKS + 1;

/// The most rings of both kinds.
pub const MAX_RINGS: usize = MAX_LIVE + CLICK_ROOM;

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
    /// How far ahead of its radius its soft edge reaches when it begins (the front), and how much farther for each point that it has travelled.
    pub width: f32,
    pub growth: f32,
    /// How far behind its radius the light reaches when it begins (the tail), and how much farther for each point that it has travelled. A calm ring has
    /// the same behind it as ahead of it.
    pub tail: f32,
    pub tail_growth: f32,
    /// The power that the share of life that is left is raised to, for the light that is left: the higher, the quicker the ring goes down.
    pub decay: f32,
    /// The last share of its life over which the ring goes the rest of the way down to nothing (none for a calm ring, which does by its `decay`).
    pub close: f32,
    /// When a newer ring began to take it away (`CULL_FADE`), or infinity where none has.
    pub culled: f32,
}

impl Ring {
    /// A ring that is nothing: the filling of the unused places of a `Wake`.
    const NONE: Ring = Ring {
        x: 0.0,
        y: 0.0,
        born: 0.0,
        life: 1.0,
        speed: 0.0,
        strength: 0.0,
        width: WIDTH0,
        growth: 0.0,
        tail: WIDTH0,
        tail_growth: 0.0,
        decay: DECAY,
        close: 0.0,
        culled: f32::INFINITY,
    };

    /// The ring that a click at `x`, `y` sends out at `born`: whole, quick, sharp at its front and drawn out behind it (`CLICK_LIFE` and the rest).
    pub fn click(x: f32, y: f32, born: f32) -> Ring {
        Ring {
            x,
            y,
            born,
            life: CLICK_LIFE,
            speed: CLICK_SPEED,
            strength: CLICK_STRENGTH,
            width: CLICK_FRONT,
            growth: 0.0,
            tail: CLICK_TAIL,
            tail_growth: CLICK_TAIL_GROWTH,
            decay: CLICK_DECAY,
            close: CLICK_CLOSE,
            culled: f32::INFINITY,
        }
    }

    /// How far the ring's edge has travelled at `time` (none before it begins).
    pub fn radius(&self, time: f32) -> f32 {
        self.speed * (time - self.born).max(0.0)
    }

    /// How far ahead of its radius the ring's soft edge reaches at `time`.
    pub fn front(&self, time: f32) -> f32 {
        self.width + self.growth * self.radius(time)
    }

    /// How far behind its radius the ring's light reaches at `time`.
    pub fn behind(&self, time: f32) -> f32 {
        self.tail + self.tail_growth * self.radius(time)
    }

    /// 0 to 1, how much of its strength the ring has at `time`: nothing before and after its life, up from nothing in its first `ATTACK`, and down again
    /// by its `decay` (and over its last `close` of life the rest of the way) to nothing at its end, or in `CULL_FADE` seconds from the moment a newer
    /// ring began to take it away.
    pub fn envelope(&self, time: f32) -> f32 {
        let age = (time - self.born) / self.life;
        if !(0.0..1.0).contains(&age) {
            return 0.0;
        }
        let kept = if time > self.culled { 1.0 - (time - self.culled) / CULL_FADE } else { 1.0 };
        // (`gone` says the same at the same sum: a rounded difference never leaves a ring a hair of light after it has been let go.)
        if kept <= 0.0 || time >= self.culled + CULL_FADE {
            return 0.0;
        }
        let closing = if self.close > 0.0 { smooth((1.0 - age) / self.close) } else { 1.0 };
        smooth(age / ATTACK) * (1.0 - age).powf(self.decay) * closing * kept
    }

    /// Whether the ring has no light left to give at `time` in a pane of `size` points: its life is over, a newer ring has taken it away, or its band has
    /// gone past the pane's farthest corner (a ring that has left the pane lights nothing, and a frame asked for it would draw what the last one did).
    /// A pane of no size is not known, and nothing is said of where the ring is.
    pub fn gone(&self, time: f32, size: (f32, f32)) -> bool {
        if time >= self.born + self.life || time >= self.culled + CULL_FADE {
            return true;
        }
        if size.0 <= 0.0 || size.1 <= 0.0 {
            return false;
        }
        let corner = (self.x.max(size.0 - self.x)).hypot(self.y.max(size.1 - self.y));
        self.radius(time) - self.behind(time) > corner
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
        tail: WIDTH0,
        tail_growth: WIDTH_GROWTH,
        decay: DECAY,
        close: 0.0,
        culled: f32::INFINITY,
    })
}

/// A ring as one frame uses it: what is the same for every cell is worked out once.
#[derive(Clone, Copy, Debug, Default)]
struct Live {
    x: f32,
    y: f32,
    radius: f32,
    /// How far ahead of the radius and how far behind it the ring's light reaches.
    front: f32,
    tail: f32,
    gain: f32,
    /// The squares of the nearest and the farthest distance at which a cell has any light from the ring.
    near_squared: f32,
    far_squared: f32,
}

impl Live {
    /// `ring` at `time`, with `gain` of its light (its strength and the envelope's share, which the caller has worked out).
    fn of(ring: &Ring, time: f32, gain: f32) -> Live {
        let (radius, front, tail) = (ring.radius(time), ring.front(time), ring.behind(time));
        let near = (radius - tail).max(0.0);
        let far = radius + front;
        Live { x: ring.x, y: ring.y, radius, front, tail, gain, near_squared: near * near, far_squared: far * far }
    }

    /// What is left dark of the point `x`, `y` by this ring: 1 where it has no light, less where its soft edge passes (the edge ahead of the radius and the
    /// tail behind it each fall to nothing over their own length).
    fn dark_at(&self, x: f32, y: f32) -> f32 {
        let (dx, dy) = (x - self.x, y - self.y);
        let distance_squared = dx * dx + dy * dy;
        if distance_squared >= self.far_squared || distance_squared <= self.near_squared {
            return 1.0;
        }
        let off = distance_squared.sqrt() - self.radius;
        let band = 1.0 - (if off >= 0.0 { off / self.front } else { -off / self.tail }).min(1.0);
        1.0 - self.gain * smooth(band)
    }
}

/// What the clicks have sent out, at one instant: the rings that are alive on the field's clock `now`, which may be finer than the picture's tick (a ring
/// that travels five hundred points a second is drawn thirty times a second, the letters still changing at the tick's pace).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    now: f32,
    rings: [Ring; CLICK_ROOM],
    count: usize,
}

impl Wake {
    /// The field when no click has been made: the calm rings alone.
    pub const NONE: Wake = Wake { now: 0.0, rings: [Ring::NONE; CLICK_ROOM], count: 0 };

    /// The wake at `now` of the rings `rings` (the first `CLICK_ROOM` are kept).
    pub fn new(now: f32, rings: &[Ring]) -> Wake {
        let mut wake = Wake { now, ..Wake::NONE };
        for ring in rings.iter().take(CLICK_ROOM) {
            wake.rings[wake.count] = *ring;
            wake.count += 1;
        }
        wake
    }

    /// The rings that the clicks have sent out and that have not ended.
    pub fn rings(&self) -> &[Ring] {
        &self.rings[..self.count]
    }

    /// The time on the field's clock that its rings are told at, in seconds.
    #[cfg(test)]
    pub fn now(&self) -> f32 {
        self.now
    }
}

/// The columns of one row that the rings reach: a span for the whole chord that a ring's far edge cuts, or two where the row passes through the hollow
/// that a ring leaves dark behind its tail. Sorted by first column and joined where they touch, so that a row is walked once.
#[derive(Clone, Copy, Debug)]
struct Reach {
    spans: [(i64, i64); 2 * MAX_RINGS],
    count: usize,
}

impl Reach {
    /// Puts a span in its place and joins it to the ones it touches.
    fn add(&mut self, span: (i64, i64)) {
        let mut at = self.count;
        while at > 0 && self.spans[at - 1].0 > span.0 {
            self.spans[at] = self.spans[at - 1];
            at -= 1;
        }
        self.spans[at] = span;
        self.count += 1;
        // Join each span to the one before it if they touch or overlap: walking from the new one's place is enough, since the rest was already joined.
        let mut kept = 0;
        for read in 0..self.count {
            let next = self.spans[read];
            if kept > 0 && next.0 <= self.spans[kept - 1].1 + 1 {
                self.spans[kept - 1].1 = self.spans[kept - 1].1.max(next.1);
            } else {
                self.spans[kept] = next;
                kept += 1;
            }
        }
        self.count = kept;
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
    /// The calm rings first (the first `ambient` of them) and then the clicks'.
    live: [Live; MAX_RINGS],
    ambient: usize,
    count: usize,
}

impl Field {
    /// The field of `seed` at `moment`, in a pane of `size` points. It has the calm rings alone: what the clicks have sent out is `with_wake`.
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

    /// The same field with what the clicks have sent out: their rings join the calm ones, lit as they are at the wake's own time. A wake of nothing leaves
    /// the field as it was, to the last bit.
    pub fn with_wake(mut self, wake: &Wake) -> Field {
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

    /// How many rings are alive at this moment, the clicks' among them.
    #[cfg(test)]
    pub fn rings(&self) -> usize {
        self.count
    }

    /// How many of those are the clicks'.
    #[cfg(test)]
    pub fn clicks(&self) -> usize {
        self.count - self.ambient
    }

    /// What the calm rings leave dark of the point `x`, `y` (1 where none reaches it) and what the clicks' leave dark of it.
    fn dark_at(&self, x: f32, y: f32) -> (f32, f32) {
        let (mut by_calm, mut by_clicks) = (1.0, 1.0);
        for ring in &self.live[..self.ambient] {
            by_calm *= ring.dark_at(x, y);
        }
        for ring in &self.live[self.ambient..self.count] {
            by_clicks *= ring.dark_at(x, y);
        }
        (by_calm, by_clicks)
    }

    /// How lit the point `x`, `y` (in points from the pane's corner) is: 0 to `LIGHT_MAX`, and 0 in the top `FIRST_ROW_BAND` of the pane. The calm rings'
    /// light is the calm's share of it and the clicks' rings' is whole, and the two are one light, as two lamps are: where both reach the point it is lit as
    /// much as either lights it, and more.
    pub fn light(&self, x: f32, y: f32) -> f32 {
        let guard = smooth((y - FIRST_ROW_BAND) / GUARD_RAMP);
        if guard <= 0.0 || self.count == 0 {
            return 0.0;
        }
        let (dark_by_calm, dark_by_clicks) = self.dark_at(x, y);
        if self.count == self.ambient {
            // The calm rings alone: the way it was written before the clicks had rings, so that a field with no wake is the same bit for bit.
            return ((1.0 - dark_by_calm) * guard * self.calm).min(LIGHT_MAX);
        }
        ((1.0 - (1.0 - (1.0 - dark_by_calm) * self.calm) * dark_by_clicks) * guard).min(LIGHT_MAX)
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

    /// Where along the row whose middle is at `y` a ring has any light: for each ring alive, the columns that its far edge reaches, less the hollow behind its
    /// tail where the row passes through it (a column or two wider than it needs, since all that a cell outside the spans is spared is the arithmetic of a
    /// light that is none).
    fn reach(&self, y: f32) -> Reach {
        let mut reach = Reach { spans: [(0, 0); 2 * MAX_RINGS], count: 0 };
        if self.count == 0 || smooth((y - FIRST_ROW_BAND) / GUARD_RAMP) <= 0.0 {
            return reach;
        }
        let columns = |from: f32, to: f32| (((from / CELL_W) - 0.5).floor() as i64 - 1, ((to / CELL_W) - 0.5).ceil() as i64 + 1);
        for ring in &self.live[..self.count] {
            let below = (y - ring.y) * (y - ring.y);
            let across = ring.far_squared - below;
            if across <= 0.0 {
                continue;
            }
            let outer = across.sqrt();
            let hollow = ring.near_squared - below;
            if hollow > 0.0 {
                let inner = hollow.sqrt();
                reach.add(columns(ring.x - outer, ring.x - inner));
                reach.add(columns(ring.x + inner, ring.x + outer));
            } else {
                reach.add(columns(ring.x - outer, ring.x + outer));
            }
        }
        reach
    }

    /// Tells `each` the column and the cell of every cell of `row` that stands at this moment, in order of column, `own` being the statics of the row. They are
    /// the cells that `cell` gives where it gives a letter, and the same values: a cell no ring reaches is left to its noise without asking for its light.
    pub fn row(&self, row: u32, own: &[Static], mut each: impl FnMut(u32, Cell)) {
        let y = (row as f32 + 0.5) * CELL_H;
        let reach = self.reach(y);
        let mut span = 0;
        for (col, own) in own.iter().enumerate() {
            let col = col as u32;
            // The spans are sorted and apart, so the columns, which go up, are walked against them once.
            while span < reach.count && i64::from(col) > reach.spans[span].1 {
                span += 1;
            }
            let held = span < reach.count && i64::from(col) >= reach.spans[span].0;
            let light = if held { self.light((col as f32 + 0.5) * CELL_W, y) } else { 0.0 };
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

    /// The same as `picture`, with what the clicks have sent out.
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

    /// The moment of the rest layer at tick 120 (ten seconds): no calm rings, so that what is lit is the clicks'.
    const QUIET: Moment = Moment { tick: 120, lit: 0.0 };

    #[test]
    fn a_wake_of_nothing_leaves_the_field_as_it_was_to_the_last_bit() {
        for seed in [0u64, 3, 0xBEEF] {
            for tick in [0, 17, 120, 2_000] {
                for lit in [0.0, 0.5, 1.0] {
                    let moment = Moment { tick, lit };
                    let plain = picture(seed, moment, SIZE);
                    assert_eq!(plain, picture_with(seed, moment, SIZE, &Wake::NONE), "seed {seed} tick {tick} lit {lit}");
                    // A wake that has a time and no ring (every click has ended) is as good as none.
                    assert_eq!(plain, picture_with(seed, moment, SIZE, &Wake::new(12.5, &[])), "seed {seed} tick {tick} lit {lit}");
                }
            }
        }
    }

    #[test]
    fn a_click_lights_a_band_and_neither_its_middle_nor_what_it_has_not_reached() {
        let ring = Ring::click(500.0, 350.0, 10.0);
        let wake = Wake::new(10.5, &[ring]);
        let field = Field::new(1, QUIET, SIZE).with_wake(&wake);
        assert_eq!(field.clicks(), 1);
        assert!((ring.radius(10.5) - 250.0).abs() < 1e-3, "its edge has gone 250 points in half a second: {}", ring.radius(10.5));
        // At the edge (250 points out, three ways) and 30 points behind it, where the tail still holds most of the light. (A light is the ring's strength
        // times its share of the band, so the lights below are asked for as shares of `CLICK_STRENGTH`: the figures are those asked when it was 1.)
        for (x, y) in [(750.0, 350.0), (500.0, 600.0), (500.0 - 177.0, 350.0 + 177.0), (720.0, 350.0)] {
            assert!(field.light(x, y) > 0.4 * CLICK_STRENGTH, "the band, at {x} {y}: {}", field.light(x, y));
        }
        assert_eq!(field.light(500.0, 350.0), 0.0, "the place of the click is dark once the ring has left it");
        assert_eq!(field.light(560.0, 380.0), 0.0, "and so is what is near it");
        assert_eq!(field.light(500.0 + 250.0 + CLICK_FRONT + 1.0, 350.0), 0.0, "a point that the front has not reached is dark");
        assert_eq!(field.light(500.0, 70.0), 0.0, "the first message's band has none, though the band passes it");
        // The cells of the whole pane: a ring of letters around the place of the click and a bare middle.
        let cells = picture_with(1, QUIET, SIZE, &wake);
        let (cols, _) = grid(SIZE.0, SIZE.1);
        let middle = |col: u32, row: u32| cells[(row * cols + col) as usize];
        let (centre_col, centre_row) = ((500.0 / CELL_W) as u32, (350.0 / CELL_H) as u32);
        // (130 points is how far behind its edge the band reaches at 250 points out; the box is 70 points from the click at its corners.)
        for col in centre_col - 10..=centre_col + 10 {
            for row in centre_row - 5..=centre_row + 5 {
                assert_eq!(middle(col, row).light, 0.0, "col {col} row {row}");
            }
        }
        assert!(lit_cells(&cells, 0.3 * CLICK_STRENGTH) > 400, "{} cells are lit in its band", lit_cells(&cells, 0.3 * CLICK_STRENGTH));
    }

    #[test]
    fn a_click_travels_five_hundred_points_a_second_and_is_gone_in_two_seconds_and_a_fifth() {
        let ring = Ring::click(0.0, 0.0, 0.0);
        assert!((ring.radius(0.4) - 200.0).abs() < 1e-3 && (ring.radius(0.9) - 450.0).abs() < 1e-3);
        assert_eq!(ring.envelope(-0.1), 0.0);
        assert_eq!(ring.envelope(0.0), 0.0, "it comes up from nothing, in a sixth of a second or so");
        assert!(ring.envelope(0.2) > 0.7);
        assert!(ring.envelope(CLICK_LIFE) < 1e-6 && ring.envelope(CLICK_LIFE + 1.0) == 0.0);
        // The light of the video's rings at 0.35, 0.85 and 1.35 seconds was 3.6, 2.5 and 1.4: 0.69 and 0.39 of the first. What is drawn goes down faster than
        // the envelope (the orange of a letter goes with the light twice over and the share of cells that stand), so the envelope itself goes 1 : 0.82 : 0.61.
        let (first, second, third) = (ring.envelope(0.35), ring.envelope(0.85), ring.envelope(1.35));
        assert!((0.75..0.9).contains(&(second / first)) && (0.5..0.7).contains(&(third / first)), "{} and {}", second / first, third / first);
        // It goes to nothing over its last fifth, not at a stroke: with a tenth of the life left it has half of what the plain power of that would give.
        assert!((ring.envelope(CLICK_LIFE * 0.9) / (0.1f32).powf(CLICK_DECAY) - 0.5).abs() < 1e-3, "{}", ring.envelope(CLICK_LIFE * 0.9));
        // The band is sharp at its front, 64 points to nothing, and 118 behind it at 175 points out and 158 at 425.
        assert_eq!((ring.front(0.1), ring.front(1.0)), (CLICK_FRONT, CLICK_FRONT));
        assert!((ring.behind(0.35) - 118.0).abs() < 0.01 && (ring.behind(0.85) - 158.0).abs() < 0.01, "{} and {}", ring.behind(0.35), ring.behind(0.85));
        assert!(ring.behind(0.0) > ring.front(0.0) && ring.behind(0.85) > ring.behind(0.0) * 1.5, "the tail is longer than the front and is drawn out as the ring goes");
    }

    #[test]
    fn the_light_of_a_click_goes_down_with_time_and_is_none_when_its_life_is_over() {
        let ring = Ring::click(300.0, 400.0, 10.0);
        let at_edge = |age: f32| Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + age, &[ring])).light(300.0 + ring.radius(10.0 + age), 400.0);
        let seen: Vec<f32> = [0.2, 0.6, 1.0, 1.4, 1.8, 2.1].iter().map(|&age| at_edge(age)).collect();
        assert!(seen.windows(2).all(|pair| pair[1] < pair[0]), "it only goes down: {seen:?}");
        assert!(seen[0] > 0.7 * CLICK_STRENGTH && seen[5] < 0.1 * CLICK_STRENGTH, "{seen:?}");
        assert_eq!(at_edge(CLICK_LIFE + 0.01), 0.0);
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + CLICK_LIFE + 0.01, &[ring])).clicks(), 0, "a ring that has ended is not alive");
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(9.9, &[ring])).clicks(), 0, "nor one that has not begun");
    }

    #[test]
    fn a_click_ring_is_sharp_at_its_front_and_drawn_out_behind_it() {
        let ring = Ring::click(100.0, 400.0, 10.0);
        let now = 10.85;
        let field = Field::new(3, QUIET, SIZE).with_wake(&Wake::new(now, &[ring]));
        let edge = 100.0 + ring.radius(now);
        let (ahead, behind) = (field.light(edge + 40.0, 400.0), field.light(edge - 40.0, 400.0));
        assert!(behind > ahead * 1.5, "40 points behind the edge is lit {behind} and 40 ahead of it {ahead}");
        assert!(field.light(edge, 400.0) >= behind.max(ahead), "the edge itself is the brightest");
        assert_eq!(field.light(edge + CLICK_FRONT + 1.0, 400.0), 0.0, "nothing beyond the front");
        assert_eq!(field.light(edge - ring.behind(now) - 1.0, 400.0), 0.0, "nothing beyond the tail");
        assert!(field.light(edge - ring.behind(now) + 8.0, 400.0) > 0.0, "and the tail is there to its end");
    }

    #[test]
    fn a_ring_is_gone_when_its_life_is_over_a_newer_one_took_it_or_its_band_has_left_the_pane() {
        let middle = Ring::click(512.0, 350.0, 5.0);
        assert!(!middle.gone(5.0, SIZE) && !middle.gone(5.0 + 1.5, SIZE), "a band that is still crossing the pane");
        assert!(middle.gone(5.0 + 1.72, SIZE), "the tail has passed the farthest corner (620 points) at about 1.69 s: it has left the pane");
        assert!(!middle.gone(5.0 + 1.72, (0.0, 0.0)) && !middle.gone(5.0 + 1.72, (1024.0, 0.0)), "a pane that is not known says nothing of it");
        assert!(middle.gone(5.0 + CLICK_LIFE, (0.0, 0.0)), "but a life is a life");
        // From a corner the band has 1,240 points to go to the corner opposite and would take about three seconds: its life ends first.
        let corner = Ring::click(0.0, 0.0, 5.0);
        assert!(!corner.gone(5.0 + 2.1, SIZE) && corner.gone(5.0 + CLICK_LIFE, SIZE), "a ring from a corner lives out its life");
        // A ring that a newer one has taken goes in `CULL_FADE` seconds, down in a straight line.
        let mut taken = Ring::click(300.0, 300.0, 5.0);
        let whole = taken.envelope(5.6);
        taken.culled = 5.5;
        assert!(!taken.gone(5.5 + CULL_FADE - 0.01, SIZE) && taken.gone(5.5 + CULL_FADE, SIZE));
        assert!((taken.envelope(5.5 + CULL_FADE / 2.0) / Ring::click(300.0, 300.0, 5.0).envelope(5.5 + CULL_FADE / 2.0) - 0.5).abs() < 1e-4);
        assert!(taken.envelope(5.6) < whole && taken.envelope(5.6) > 0.0);
        assert_eq!(taken.envelope(5.5 + CULL_FADE), 0.0);
    }

    #[test]
    fn the_clicks_rings_never_light_the_first_messages_band_and_never_pass_the_ceiling() {
        let rings = [Ring::click(500.0, 30.0, 9.5), Ring::click(520.0, 200.0, 9.7), Ring::click(100.0, 600.0, 9.9), Ring::click(700.0, 100.0, 9.95)];
        for tick in [118, 120, 126] {
            for lit in [0.0, 1.0] {
                let field = Field::new(4, Moment { tick, lit }, SIZE).with_wake(&Wake::new(seconds_of(tick) + 0.3, &rings));
                let (cols, rows) = grid(SIZE.0, SIZE.1);
                let band_rows = (FIRST_ROW_BAND / CELL_H).floor() as u32;
                let mut most = 0.0f32;
                for row in 0..rows {
                    for col in 0..cols {
                        let light = field.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                        assert!((0.0..=LIGHT_MAX).contains(&light), "light {light} at col {col} row {row}");
                        assert!(row >= band_rows || light == 0.0, "col {col} row {row} is in the band and has light {light}");
                        most = most.max(light);
                    }
                }
                assert!(most > 0.15, "the rings were seen at all: {most}");
            }
        }
    }

    #[test]
    fn the_clicks_light_and_the_calm_light_are_one_light() {
        // Two lamps: a point that both reach is lit at least as much as either lights it, and somewhere more than both.
        let ring = Ring::click(520.0, 380.0, 35.0);
        let moment = Moment { tick: 36 * TICKS_A_SECOND, lit: 1.0 };
        let wake = Wake::new(35.6, &[ring]);
        // (Where a calm ring is near the click's is a matter of the seed; seed 7 has one in this minute.)
        let (calm, click, both) = (Field::new(7, moment, SIZE), Field::new(7, QUIET, SIZE).with_wake(&wake), Field::new(7, moment, SIZE).with_wake(&wake));
        let (cols, rows) = grid(SIZE.0, SIZE.1);
        let mut more = 0usize;
        for row in 0..rows {
            for col in 0..cols {
                let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                let (a, b, c) = (calm.light(x, y), click.light(x, y), both.light(x, y));
                assert!(c + 1e-5 >= a.max(b).min(LIGHT_MAX), "{c} is less than {a} or {b} at col {col} row {row}");
                more += usize::from(c > a.max(b) + 0.01);
            }
        }
        assert!(more > 0, "nowhere did the two lights add");
        // The calm rings are no quieter for a click: where the click has no light the field is the calm field's, to the last bit.
        let far = Field::new(7, moment, SIZE).with_wake(&Wake::new(35.05, &[Ring::click(520.0, 380.0, 35.0)]));
        let hollow = Field::new(7, moment, SIZE);
        // 0.05 seconds in, the ring has reached 25 points and its front 64 more: what is beyond 90 points of the click is the calm field's.
        for (x, y) in [(900.0, 640.0), (700.0, 380.0), (100.0, 100.0), (520.0, 480.0)] {
            assert_eq!(far.light(x, y), hollow.light(x, y), "at {x} {y}");
        }
    }

    #[test]
    fn a_row_tells_the_cells_that_stand_as_cell_does_with_the_clicks_rings_too() {
        let mut taken = Ring::click(950.0, 650.0, 10.1);
        taken.culled = 10.9;
        let rings = [Ring::click(500.0, 300.0, 9.9), Ring::click(120.0, 420.0, 10.35), Ring::click(800.0, 200.0, 10.5), taken, Ring::click(40.0, 690.0, 10.55)];
        for (seed, size) in [(1u64, SIZE), (7, (560.0, 700.0)), (0xBEEF, (1600.0, 900.0))] {
            let (cols, rows) = grid(size.0, size.1);
            let statics: Vec<Static> = (0..rows).flat_map(|row| (0..cols).map(move |col| static_of(seed, col, row))).collect();
            // The times give rings with a hollow (a band that has gone a long way), rings that are just begun, and one that is going.
            for (now, lit) in [(10.4, 0.0), (10.7, 1.0), (11.2, 1.0), (11.5, 0.4), (11.9, 1.0)] {
                let moment = Moment { tick: (now * TICKS_A_SECOND as f32) as u32, lit };
                let field = Field::new(seed, moment, size).with_wake(&Wake::new(now, &rings));
                for row in 0..rows {
                    let mut told = Vec::new();
                    field.row(row, &statics[(row * cols) as usize..((row + 1) * cols) as usize], |col, cell| told.push((col, cell)));
                    let wanted: Vec<(u32, Cell)> = (0..cols)
                        .map(|col| (col, field.cell(col, row, &statics[(row * cols + col) as usize])))
                        .filter(|(_, cell)| cell.glyph.is_some())
                        .collect();
                    assert_eq!(told, wanted, "seed {seed} at {now} s with the calm at {lit}, row {row}");
                }
            }
        }
    }

    #[test]
    fn the_spans_of_a_row_are_kept_sorted_and_joined() {
        let mut reach = Reach { spans: [(0, 0); 2 * MAX_RINGS], count: 0 };
        for span in [(40, 60), (5, 9), (10, 12), (58, 70), (100, 110), (72, 80), (71, 71)] {
            reach.add(span);
        }
        assert_eq!(&reach.spans[..reach.count], &[(5, 12), (40, 80), (100, 110)][..], "(5,9) and (10,12) touch, (58,70) joins (40,60), and (71,71) bridges (40,70) to (72,80)");
        // The most that a pane's rings can give: two spans for each, whatever the order.
        let mut many = Reach { spans: [(0, 0); 2 * MAX_RINGS], count: 0 };
        for ring in 0..MAX_RINGS as i64 {
            many.add((1000 - 30 * ring, 1010 - 30 * ring));
            many.add((2000 + 30 * ring, 2010 + 30 * ring));
        }
        assert_eq!(many.count, 2 * MAX_RINGS);
        assert!(many.spans[..many.count].windows(2).all(|pair| pair[0].1 < pair[1].0));
    }

    #[test]
    fn a_wake_keeps_the_rings_that_fit_and_a_field_never_holds_more_than_it_has_room_for() {
        let many: Vec<Ring> = (0..20).map(|n| Ring::click(100.0 + 40.0 * n as f32, 300.0, 10.0)).collect();
        let wake = Wake::new(10.3, &many);
        assert_eq!(wake.rings().len(), CLICK_ROOM, "the first of them are kept");
        assert_eq!(wake.rings()[0].x, 100.0);
        // The calm rings at their most and the clicks' at their most: the room is the sum, and nothing is dropped from under it.
        let most = (0..60).map(|seed| Field::new(seed, Moment { tick: 600, lit: 1.0 }, SIZE).with_wake(&wake).rings()).max().unwrap();
        assert!((CLICK_ROOM..=MAX_RINGS).contains(&most), "{most} rings");
        assert_eq!(Field::new(3, QUIET, SIZE).with_wake(&wake).clicks(), CLICK_ROOM);
    }

    #[test]
    fn the_grid_covers_the_pane() {
        assert_eq!(grid(1024.0, 700.0), (158, 59));
        assert_eq!(grid(300.0, 12.0), (47, 1));
        assert_eq!(grid(0.0, 0.0), (0, 0));
        assert_eq!(grid(-5.0, 20.0), (0, 2));
    }
}
