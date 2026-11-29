//! The glyph field's life as arithmetic of a seed and a time, so that it is the same wherever and whenever it is asked. Nothing here is kept between two
//! asks: a cell and an instant give the letter it shows and how lit it is, so a frame of a window and a picture of a script are the
//! same function, and a test can walk a minute of the field in a blink.
//!
//! Two layers share one grid of cells (`CELL_W` by `CELL_H` points, one letter or digit in each). The NEUTRAL layer is the cells that the noise lets stand,
//! in runs of letters that gather in a few regions of the pane and leave the rest bare, and it has DEPTH (design37): the room is quietest at its middle, where
//! the Thread's own words stand, and comes up to its full density, size and ink toward the rim, as a lit room does (`DEPTH_REACH`, `PRESENT_MIDDLE`,
//! `GAIN_MIDDLE`, `SIZES`), and a cell comes in and goes out by a soft edge of the noise (`SOFT`), never at one value of it. A cell takes another letter when
//! a slow WAVE of change passes it (`WAVES`: two families, each travelling across the pane in its own direction), the old letter fading out as the new one
//! comes in (`FADE_SECONDS`), so that no letter pops; and the whole room breathes once in about nine seconds (`BREATH_PERIOD`), from the middle outwards.
//! It is told the quietest ink the Thread's own words can bear at the top of that breath (`paint`). The LIGHT is a few rings that begin at a point of the
//! pane, travel outwards and fade: a cell that one passes over stands more readily than the noise alone would let it (`LIGHT_PULL`), swells by a step of
//! size at the most (`SWELL_STEPS`) and takes the lit ink, easing in and out. Which rings there are is a function of the seed and of fixed slots of time
//! (`SLOT`), so the rings alive at any instant are found by looking at five slots, not by running the field forward from its birth.
//!
//! A ring is a SOFT band and never a line (the owner, 2026-11-12 23:06, of the first build's rings: he did not like circles that are sharp and bright, and in
//! the reference of his video the light is a wide band of dim warm letters whose brightness rises and falls over many of them, with grain and gaps in it): its
//! front and its tail are a hand's width and more, and a GRAIN (`Live::grain_at`: a smooth noise that takes the band away in places, another that thins it,
//! and a share of each cell's own) breaks what is lit into arcs and patches, so that no frame holds a whole circle.
//! The light never reaches the top of the pane (`FIRST_ROW_BAND`): the first message of a Thread stands there, and a lit patch under a row that is being
//! read is a stranger to it.
//!
//! A CLICK on the room sends a ring of its own (`Wake`, the owner's video: what answers a hand there is the click, not the pointer's going about): a ring
//! begins at the place of the click, travels out about seven times as fast as the calm ones, is soft at its front and drawn out far behind it, and is gone in
//! three seconds or when it has left the pane, so the field answers a hand and not a clock. It is the same kind of thing as the calm rings (`Ring`,
//! with another speed, life and band) and lights the cells the same way; what the clicks have sent is told to the field by its caller
//! (`Field::with_wake`), since it is what a person did and not a function of a seed. The calm rings go on under it as they were.

/// The width of one cell, in points: a little over the advance of the field's letters at `SIZES`, and a multiple of half a point so that a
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

/// The noise (0 to 1) that a cell needs to stand with no light on it, at the rim of the room (`PRESENT_EDGE`) and at its middle (`PRESENT_MIDDLE`), and how
/// far from that value, either way, the cell is only part there (`SOFT`): about a third of the cells stand in all (0.32 over six seeds, the cells at the soft
/// edge counted), in the regions where the noise is highest, and fewer where the Thread's own words are. A letter costs the window a sprite (design30 measured
/// a third of a microsecond: 0.45 ms for the field awake at 1,024 x 700 when one cell in eight of 7.5 by 15 points stood, 0.87 ms when one in three did, 1.21 ms
/// with the cells of 6.5 by 12 and three in ten), so the layer is as dense as the study's budget of a frame and a half lets it be. The rim's bar was 0.53 in
/// design37's first build: about 3,070 sprites a frame at 1,024 x 700 (letters of three sizes and the old letters going out cost about 0.55 microseconds
/// each), 1.7 ms of the thread over Off, which is 0.2 over the budget; today's field draws 2,270 and costs 1.1. At 0.57 it draws about 2,540. A layer that
/// was most of the pane would not do, and the depth below takes its letters from where nobody is reading.
const PRESENT_EDGE: f32 = 0.57;
const PRESENT_MIDDLE: f32 = 0.75;
const SOFT: f32 = 0.05;

/// How far from the middle of the pane the room's quiet reaches, as shares of its width and height: the room is at its full density and ink at a distance
/// of one of these (the ellipse through the places that far along each way), and the quietest of it, `DEPTH_HUSH` of the way, is the middle. The ground
/// of the depth is a smooth curve of the distance, so there is no edge to it, and it is a function of the pane's size, so a pane that is made wider keeps
/// its quiet middle in the middle.
const DEPTH_REACH: (f32, f32) = (0.62, 0.58);
const DEPTH_HUSH: f32 = 0.12;

/// How the density of the room WANDERS: the noise that lets a cell stand is moved up and down by `WANDER` along a wave that travels to the left, one wave in `WANDER_LENGTH` points, which goes by in
/// `WANDER_PERIOD` seconds, so the regions in which letters gather drift across the room, thin out and come back as they go (the way the field of a terminal video drifts, a few cells a second, at the field's
/// own twelve ticks a second). It has no mean, so the room is as dense as it was.
const WANDER: f32 = 0.07;
const WANDER_LENGTH: f32 = 520.0;
const WANDER_PERIOD: f32 = 70.0;

/// The share of its ink that a letter of the neutral layer wears at the very middle of the room (the rim's is whole), and how many sizes of letter the
/// room has between its middle and its rim (the first third of the way is the smallest, the last third the largest).
const GAIN_MIDDLE: f32 = 0.55;
const DEPTH_SIZES: u8 = 3;

/// The sizes the letters are drawn at, in points, from the smallest: the room's depth takes the first `DEPTH_SIZES` of them and a ring's swell the rest of
/// the way up by `SWELL_STEPS` more (a letter that is lit comes up by a half point, which the window draws as a swell and not as a jump). The first build
/// swelled by three steps, a point and a half, and the lit letters stood out large and bold, which is much of what read as sharp; the reference's lit letters
/// are the size of the rest, so a ring takes a letter up by one step and only where it is lit more than half. The widest letter's advance is a little over the
/// cell's width, which a lit patch may be: it is the glow of the patch and not a collision.
pub const SIZES: [f32; 6] = [10.0, 10.5, 11.0, 11.5, 12.0, 12.5];
pub const SWELL_STEPS: u8 = 1;

/// How much of a cell's light counts as noise when it is asked whether the cell stands: a lit cell stands more readily than a cell that is not, and where the
/// light is a third of its most most of the cells of a region stand, a ring being a patch of letters and not a solid block. (The first build's 0.7 was for
/// a light that reached 0.5 and 0.9 over a thin band; the soft band is lit less and wider, and it is still a few hundred letters that come up with it.)
const LIGHT_PULL: f32 = 0.9;

/// The waves of change that the neutral layer takes its letters by: each is a family of cells that change their letter once in a `period` of seconds, the
/// moment of a cell being where the wave's front, which travels at `speed` points a second along `angle` (radians from the pane's width), is when it
/// reaches the cell. So a letter's change is a slow stroke across the room, and no two cells of a neighbourhood change at one moment unless the wave is
/// edge on to them. Two families, going two ways, so that the room is never a picture of one direction.
struct Wave {
    period: f32,
    speed: f32,
    cos: f32,
    sin: f32,
}

const WAVES: [Wave; 2] = [
    Wave { period: 13.0, speed: 64.0, cos: 0.913_545_5, sin: 0.406_736_64 },
    Wave { period: 17.0, speed: 52.0, cos: -0.469_471_56, sin: 0.882_947_6 },
];

/// How far a wave's front is bent by the region a cell is in, and how far a cell is early or late of its neighbours, both in shares of the wave's period
/// (the front is a slow stroke with a ragged edge, not a ruled line).
const WAVE_WARP: f32 = 0.24;
const WAVE_JITTER: f32 = 0.03;

/// How long the old letter and the new one stand together when a wave passes a cell, in seconds, of which the old one's share goes down and the new one's
/// comes up along one smooth curve: the cell is never a gap and never a pop. A field that is going to rest settles every cell by the time `RESOLVED` of the
/// calm is gone, so the picture that stays is one letter in each cell and not two over each other.
const FADE_SECONDS: f32 = 1.4;
const RESOLVED: f32 = 0.5;

/// How the whole room breathes: its ink comes up and goes down about `BREATH` of itself along a sine of `BREATH_PERIOD` seconds, the phase of it going
/// outwards from the middle by `BREATH_RIPPLE` of a period for each of the room's reaches (so the breath is a slow tide from the middle and not a blink of
/// all of it at once). The share the breath adds at its top is what the quietest ink is told about (`paint::Inks`), so that it can never make the Thread's
/// words harder to read.
pub const BREATH: f32 = 0.30;
const BREATH_PERIOD: f32 = 9.0;
const BREATH_RIPPLE: f32 = 0.30;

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

/// How long a ring lives, how fast its edge travels (points a second) and how strong it is, each from the least to the most. The strength was 0.62 to 1.0 in
/// the first build and the calm rings were bright round patches that came and went all the time, the circles that the owner did not like; they are the
/// field's quiet life now, about half of what a click's ring is (`CLICK_STRENGTH`), so that what answers a hand is what is seen.
const LIFE: (f32, f32) = (5.5, 8.5);
const SPEED: (f32, f32) = (56.0, 96.0);
const STRENGTH: (f32, f32) = (0.30, 0.52);

/// A ring's soft edge is this many points to each side of its radius when it begins, and wider as it grows, by this share of the radius (it was 36 and 0.08:
/// a band a ring's width thin; a calm ring is a haze of a hundred and sixty points to a side at three hundred of radius).
const WIDTH0: f32 = 80.0;
const WIDTH_GROWTH: f32 = 0.20;

/// The share of a ring's life in which it comes up from nothing, and the power of the share that is left that a calm ring's light goes down by.
const ATTACK: f32 = 0.08;
const DECAY: f32 = 1.4;

/// The most rings that can be alive at once: a ring lives `LIFE.1` seconds, a slot comes every `SLOT`, and each may begin `JITTER` early or late.
pub const MAX_LIVE: usize = 8;

/// The ring that a click sends out, read from the owner's video frame by frame (eight rings, each seen two or three times, half a second apart, each about
/// the place where the pointer stood a moment before): its edge travels about 500 points a second (498 over the eight pairs, from 432 to 540), and the light
/// of its band is 3.6, 2.5 and 1.4 of the video's units at 0.35, 0.85 and 1.35 seconds after the click, which goes down more slowly than a calm ring's
/// (`(1 - age) ^ 0.65` of a life of 2.2 seconds, and over its last fifth the rest of the way to nothing). The band is 80 points thick at half its light at
/// the first sighting and wider after.
///
/// The owner (2026-11-12 23:06) did not like what the first build drew of it, a thin tight ring, sharp and bright, and said the reference is another thing.
/// It was read again with numbers (`soft_measure.py`: what a press adds to the picture, less the same picture with none; the video at 0.24 to 0.3 seconds
/// after a click and at 0.74 to 0.8): its band is as quick as ours (its radius 23 to 27 per cent of the pane's shorter side and then 60 to 66, so about 550
/// points a second) and about as wide at the front (20 to 80 per cent of its height over 26 to 36 points), but half as bright (the brightest per cent of
/// its pixels 12.6 to 14.8 levels over rest, then 10.1 to 11.3, where the first build drew 28.9 and 22.4), warm and dim, of letters the size of the rest, and
/// it has a skirt behind it: at a fifth of its height it is 61 per cent of its radius wide, then 49 to 55 per cent. So the ring keeps its speed, is lit less
/// and takes the agent's hue before it takes brightness (`paint::TINT_FULL`), has no swell (`SWELL_STEPS`), a tail that grows with the radius (`CLICK_TAIL`:
/// 80 points to nothing when it begins and 42 more for each hundred it has travelled) and a front that grows a little (`CLICK_FRONT`), lives three seconds, and
/// is broken by the grain (`CLICK_GRAIN`). The video holds no ring older than 1.3 seconds (the next click always comes first); this one has its front across
/// a pane of a thousand points by about 1.8 seconds, and its long dim tail takes about as long again to go.
pub const CLICK_LIFE: f32 = 3.0;
pub const CLICK_SPEED: f32 = 500.0;
const CLICK_FRONT: f32 = 70.0;
const CLICK_FRONT_GROWTH: f32 = 0.08;
const CLICK_TAIL: f32 = 80.0;
const CLICK_TAIL_GROWTH: f32 = 0.42;
const CLICK_DECAY: f32 = 1.2;
const CLICK_CLOSE: f32 = 0.2;
/// How bright a click's ring comes up, 0 to 1 (a calm ring's is `STRENGTH`). The light is lit ink by a smooth curve (`paint::ink`: the drawn orange goes with the
/// square of the light at the low end), so a soft band that is to be as bright as the video's, 12.6 to 14.8 levels in the brightest per cent of its pixels
/// under the creature's colour (measured the same way on the video's frames and on ours), wants a light that reaches 0.5 and more in the places the grain
/// leaves whole; this is the one number to move if the ring is too loud or too quiet.
pub const CLICK_STRENGTH: f32 = 0.75;

/// How a ring's band is broken. `GRAIN_ARCS` and `GRAIN_PATCHES` are the sides, in points, of the lattices of two smooth noises laid over the pane: the band
/// has `ARC_FLOOR` of its light where the first is under `ARC_GAP` and all of it from `ARC_GAP + ARC_RAMP` up (a ring is a few arcs and gaps and never a whole
/// circle), the second takes it down to `PATCH_LEAST` of itself here and there, and each cell is lit by `OWN_LEAST` to all of the rest by a share of its own,
/// so what is lit is grain and not a smooth wash. `CLICK_GRAIN` and `CALM_GRAIN` are how much of all that each kind of ring has (0 draws a clean band). The
/// noises are made from the ring's own place and time, so a ring is the same wherever and whenever it is asked.
const GRAIN_ARCS: f32 = 170.0;
const GRAIN_PATCHES: f32 = 56.0;
const ARC_GAP: f32 = 0.34;
const ARC_RAMP: f32 = 0.26;
const ARC_FLOOR: f32 = 0.45;
const PATCH_LEAST: f32 = 0.65;
const OWN_LEAST: f32 = 0.75;
const CLICK_GRAIN: f32 = 1.0;
const CALM_GRAIN: f32 = 0.7;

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
    /// Which of the `WAVES` the cell's letters change by (0 or 1), and where in the wave's period its front reaches the cell, as a share of the period: the
    /// place of the cell along the wave's way, less a little of the region's noise so that the front is not a straight line.
    family: u8,
    wave: f32,
    /// 0 to 1: the noise that lets the cell stand with no light on it.
    noise: f32,
}

/// The cell at `col`, `row` of the pane with this seed.
pub fn static_of(seed: u64, col: u32, row: u32) -> Static {
    let key = mix(mix(seed ^ 0xA5A5_1F1F_0D0D_7B7B) ^ ((u64::from(row) << 32) | u64::from(col)));
    let at = |stream: u64| (mix(key ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 40) as f32 / 16_777_216.0;
    let region = region_noise(seed, col, row);
    let noise = REGION_SHARE * region + (1.0 - REGION_SHARE) * run_noise(seed, col, row);
    let family = u8::from(at(2) >= 0.5);
    let along = {
        let wave = &WAVES[usize::from(family)];
        ((col as f32 + 0.5) * CELL_W * wave.cos + (row as f32 + 0.5) * CELL_H * wave.sin) / (wave.speed * wave.period)
    };
    Static { key, weight: at(1), family, wave: along + (region - 0.5) * WAVE_WARP + (at(3) - 0.5) * WAVE_JITTER, noise }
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
    /// 0 to 1: how much of the ring's band the grain breaks into arcs and patches (`CLICK_GRAIN`, `CALM_GRAIN`); none draws a clean band.
    pub grain: f32,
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
        grain: 0.0,
    };

    /// The ring that a click at `x`, `y` sends out at `born`: whole, quick, soft at its front and drawn out far behind it (`CLICK_LIFE` and the rest).
    pub fn click(x: f32, y: f32, born: f32) -> Ring {
        Ring {
            x,
            y,
            born,
            life: CLICK_LIFE,
            speed: CLICK_SPEED,
            strength: CLICK_STRENGTH,
            width: CLICK_FRONT,
            growth: CLICK_FRONT_GROWTH,
            tail: CLICK_TAIL,
            tail_growth: CLICK_TAIL_GROWTH,
            decay: CLICK_DECAY,
            close: CLICK_CLOSE,
            culled: f32::INFINITY,
            grain: CLICK_GRAIN,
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
        grain: CALM_GRAIN,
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
    /// What the ring's grain is made from (its own, from where and when it began) and how much of it the ring has.
    key: u64,
    grain: f32,
}

impl Live {
    /// `ring` at `time`, with `gain` of its light (its strength and the envelope's share, which the caller has worked out).
    fn of(ring: &Ring, time: f32, gain: f32) -> Live {
        let (radius, front, tail) = (ring.radius(time), ring.front(time), ring.behind(time));
        let near = (radius - tail).max(0.0);
        let far = radius + front;
        let key = mix(u64::from(ring.born.to_bits()) ^ (u64::from(ring.x.to_bits()) << 21) ^ (u64::from(ring.y.to_bits()) << 42));
        Live { x: ring.x, y: ring.y, radius, front, tail, gain, near_squared: near * near, far_squared: far * far, key, grain: ring.grain }
    }

    /// 0 to 1: how much of the band's light the grain leaves at `x`, `y`. A smooth noise laid over the pane takes the band down to `ARC_FLOOR` of itself where
    /// it is low (so a ring is some arcs with gaps between them and never a whole circle), a finer one thins it here and there, and each cell has a share of
    /// its own, so the lit letters differ from their neighbours and the band reads as grain.
    fn grain_at(&self, x: f32, y: f32) -> f32 {
        if self.grain <= 0.0 {
            return 1.0;
        }
        let arcs = ARC_FLOOR + (1.0 - ARC_FLOOR) * smooth((lattice_noise(self.key, x, y, GRAIN_ARCS) - ARC_GAP) / ARC_RAMP);
        let patches = PATCH_LEAST + (1.0 - PATCH_LEAST) * lattice_noise(self.key ^ 0x5851_F42D_4C95_7F2D, x, y, GRAIN_PATCHES);
        let own = (mix(self.key ^ (((y / CELL_H) as u64) << 32 | (x / CELL_W) as u64)) >> 40) as f32 / 16_777_216.0;
        1.0 - self.grain * (1.0 - arcs * patches * (OWN_LEAST + (1.0 - OWN_LEAST) * own))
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
        1.0 - self.gain * smooth(band) * self.grain_at(x, y)
    }
}

/// A smooth value from 0 to 1 over the pane, the same for the same `key`: a value at every corner of a lattice of squares `step` points on a side, smoothly taken
/// from one to the next both ways (the cheap cousin of `region_noise`, which is made for the cells and not for the points of a ring's band).
fn lattice_noise(key: u64, x: f32, y: f32, step: f32) -> f32 {
    let (across, down) = (x / step, y / step);
    let (left, top) = (across.floor(), down.floor());
    let (along, below) = (smooth(across - left), smooth(down - top));
    let at = |i: f32, j: f32| (mix(key ^ (((j as i32 as u32 as u64) << 32) | (i as i32 as u32 as u64))) >> 40) as f32 / 16_777_216.0;
    let upper = at(left, top) + (at(left + 1.0, top) - at(left, top)) * along;
    let lower = at(left, top + 1.0) + (at(left + 1.0, top + 1.0) - at(left, top + 1.0)) * along;
    upper + (lower - upper) * below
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

/// The letter, the light and the depth of one cell at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Which of `CHARS` the cell shows, or none where it is blank.
    pub glyph: Option<u8>,
    /// 0 to 1: how much of the neutral ink's range it wears.
    pub weight: f32,
    /// 0 to `LIGHT_MAX`: how lit it is.
    pub light: f32,
    /// 0 to 1: how much of the cell stands, the soft edge of the noise at which a cell comes in and goes out (1 for a cell that is well inside it).
    pub presence: f32,
    /// How much of the neutral ink the room's depth and breath leave the cell: `GAIN_MIDDLE` at the middle of the room to 1 at its rim, times the breath
    /// (up to `1 + BREATH` at its top).
    pub gain: f32,
    /// Which of `SIZES` the cell is drawn at: the depth's size and the ring's swell.
    pub size: u8,
    /// 0 to 1: how much of the cell's letter has come in, and, while it is under 1, the letter that it is taking the place of (drawn with the rest).
    pub fresh: f32,
    pub before: Option<u8>,
}

/// The field at one moment, ready to be asked about its cells.
pub struct Field {
    time: f32,
    calm: f32,
    /// The pane's size in points, which the depth is a function of.
    size: (f32, f32),
    /// The calm rings first (the first `ambient` of them) and then the clicks'.
    live: [Live; MAX_RINGS],
    ambient: usize,
    count: usize,
}

impl Field {
    /// The field of `seed` at `moment`, in a pane of `size` points. It has the calm rings alone: what the clicks have sent out is `with_wake`.
    pub fn new(seed: u64, moment: Moment, size: (f32, f32)) -> Field {
        let time = seconds_of(moment.tick);
        let mut field = Field { time, calm: moment.lit.clamp(0.0, 1.0), size, live: [Live::default(); MAX_RINGS], ambient: 0, count: 0 };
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

    /// What the cell at `col`, `row` is at this moment: it stands where its noise and a share of its light reach the bar that the room's depth sets for its
    /// place (`standing`). The painter asks for a whole row at a time (`row`); this is the rule written for one cell, which the tests hold the row to.
    #[cfg(test)]
    pub fn cell(&self, col: u32, row: u32, own: &Static) -> Cell {
        let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
        let light = self.light(x, y);
        match self.standing(own, light, x, y) {
            Some((presence, depth, distance)) => self.build(own, light, presence, depth, distance),
            None => Cell { glyph: None, weight: own.weight, light: 0.0, presence: 0.0, gain: 0.0, size: 0, fresh: 1.0, before: None },
        }
    }

    /// How deep in the room the point `x`, `y` is, 0 at its middle to 1 at its rim (a smooth curve with the middle's hush at its foot), and how far it is from
    /// the middle in the room's own reaches (the breath's way out).
    fn depth(&self, x: f32, y: f32) -> (f32, f32) {
        let (width, height) = (self.size.0.max(1.0), self.size.1.max(1.0));
        let (across, down) = ((x - width * 0.5) / (width * DEPTH_REACH.0), (y - height * 0.5) / (height * DEPTH_REACH.1));
        let distance = (across * across + down * down).sqrt();
        (smooth((distance - DEPTH_HUSH) / (1.0 - DEPTH_HUSH)), distance)
    }

    /// How far the room's density has wandered at the point `x`, in noise (`WANDER`): a wave that goes by to the left as the field's clock goes on.
    fn wander(&self, x: f32) -> f32 {
        WANDER * ((x / WANDER_LENGTH + self.time / WANDER_PERIOD) * std::f32::consts::TAU).sin()
    }

    /// Whether a cell with this noise and light stands at the point `x`, `y`, and then how much of it does, its depth and its distance from the middle. The
    /// bar is `PRESENT_MIDDLE` at the room's middle and `PRESENT_EDGE` at its rim, and the cell comes in over `SOFT` of the noise either side of it.
    fn standing(&self, own: &Static, light: f32, x: f32, y: f32) -> Option<(f32, f32, f32)> {
        let noise = own.noise + light * LIGHT_PULL + self.wander(x);
        // The depth only ever raises the bar, so a cell under the rim's is out before the depth is asked.
        if noise < PRESENT_EDGE - SOFT {
            return None;
        }
        let (depth, distance) = self.depth(x, y);
        let bar = PRESENT_MIDDLE + (PRESENT_EDGE - PRESENT_MIDDLE) * depth;
        let presence = smooth((noise - bar + SOFT) / (2.0 * SOFT));
        (presence > 0.0).then_some((presence, depth, distance))
    }

    /// The cell that stands, with its letters, its size and its ink.
    fn build(&self, own: &Static, light: f32, presence: f32, depth: f32, distance: f32) -> Cell {
        let (glyph, fresh, before) = self.letters(own);
        let breath = 1.0 + BREATH * self.calm * ((self.time / BREATH_PERIOD - BREATH_RIPPLE * distance) * std::f32::consts::TAU).sin();
        let gain = (GAIN_MIDDLE + (1.0 - GAIN_MIDDLE) * depth) * breath;
        let by_depth = ((depth * f32::from(DEPTH_SIZES)) as u8).min(DEPTH_SIZES - 1);
        let swell = (smooth(light / LIGHT_MAX) * f32::from(SWELL_STEPS) + 0.5) as u8;
        Cell { glyph: Some(glyph), weight: own.weight, light, presence, gain, size: by_depth + swell, fresh, before }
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
            let x = (col as f32 + 0.5) * CELL_W;
            let light = if held { self.light(x, y) } else { 0.0 };
            let Some((presence, depth, distance)) = self.standing(own, light, x, y) else { continue };
            each(col, self.build(own, light, presence, depth, distance));
        }
    }

    /// The letters a cell shows: the one it has now, how much of it has come in (1 but for the moments a wave of change is passing the cell) and the one it
    /// is taking the place of. A cell changes its letter once in its wave's period, at the moment the wave's front reaches it, and the change is a cross
    /// fade of `FADE_SECONDS`; a field that has little of the calm left has done them all (`RESOLVED`), so that what is drawn at rest is one letter to a cell.
    fn letters(&self, own: &Static) -> (u8, f32, Option<u8>) {
        let wave = &WAVES[usize::from(own.family)];
        let phase = self.time / wave.period - own.wave;
        let epoch = phase.floor();
        let letter = |n: f32| (mix(own.key ^ (n as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)) % CHARS.len() as u64) as u8;
        let fresh = smooth((phase - epoch) * wave.period / FADE_SECONDS);
        let fresh = 1.0 + (fresh - 1.0) * smooth(self.calm / RESOLVED);
        if fresh >= 1.0 {
            return (letter(epoch), 1.0, None);
        }
        (letter(epoch), fresh, Some(letter(epoch - 1.0)))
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
        // A quarter of the cells or so stand with no light on them (the rim of the room more, its middle few: `the_room_is_thinner_smaller_and_fainter_...`;
        // design37 moved the old three in ten to a share that depends on the depth), and they are not spread evenly: some regions of the pane (`REGION_COLS`
        // by `REGION_ROWS` cells) hold runs of letters and others are bare.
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
        // Where a ring is bright, most of the cells stand: well above the neutral layer's share. (MENDED to the new fact, design37: the calm rings are about
        // half of what they were and reach 0.52 at the most before the grain and the envelope take their share of it, so what is "bright" here is 0.25.)
        let (mut lit, mut stood) = (0usize, 0usize);
        for tick in (0..1_200).step_by(9) {
            for cell in picture(11, Moment { tick, lit: 1.0 }, SIZE) {
                if cell.light >= 0.25 {
                    lit += 1;
                    stood += usize::from(cell.glyph.is_some());
                }
            }
        }
        let told = format!("mean {mean} of the cells {shares:?}, {bare} regions bare, {busy} busy, {stood} of {lit} brightly lit cells stand");
        // MENDED to the new law (design37): the share was 0.30 and is 0.32 on these six seeds (0.22 to 0.40 one by one), because a cell at the soft edge of the
        // depth's bar counts as standing here though it is drawn at a part of its ink; the rim stands about as often as the old field did and the middle, which is
        // where the depth hushes the ink, less. (The first law, with its bars at 0.60 and 0.84, drew 0.10 and the room looked bare; the second, with the rim's bar
        // at 0.53, drew 0.38 and cost 1.7 ms a frame over Off, over the budget of 1.5: the bar is 0.57, which keeps the pins' ranges below as they were.)
        assert!((0.25..0.45).contains(&mean), "the neutral layer fills a share of the cells it should not: {told}");
        assert!(bare >= 10 && busy >= 6, "the layer is spread evenly: {told}");
        assert!(lit > 500, "too little light was seen: {told}");
        assert!(stood as f32 / lit as f32 > 0.6, "too few brightly lit cells stand: {told}");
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
        // design37: a letter changes when a wave of its family passes the cell, once in 13 or 17 seconds (before: once in 3 to 9), so in a second about a
        // fifteenth of the standing cells show another letter and not a fifth.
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
        // A cell takes a new letter once in its wave's period (13 or 17 s) and the new one may be the old one: a second of the field changes about a
        // fifteenth of it.
        let share = changed as f32 / stood as f32;
        assert!(share < 0.12, "{share} of the standing cells changed in one second");
        assert!(share > 0.03, "the neutral layer does not move: {share}");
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
        // Round the edge (250 points out) at thirty-six angles: a ring is broken by its grain (design37: MENDED to the new fact, where the first build asked
        // four places for 0.4 of the strength and all four had it), so the band is some arcs and not the whole of the circle. What is asked is that most of the
        // angles are lit (a gap is a few of them), that somewhere the band is bright, and that it is not the same everywhere. (A light is the ring's strength
        // times its share of the band, so the lights below are shares of `CLICK_STRENGTH`.)
        let around: Vec<f32> = (0..36)
            .map(|step| {
                let angle = step as f32 * std::f32::consts::TAU / 36.0;
                field.light(500.0 + 250.0 * angle.cos(), 350.0 + 250.0 * angle.sin())
            })
            .collect();
        let (lit_angles, brightest, dimmest) = (around.iter().filter(|&&light| light > 0.15 * CLICK_STRENGTH).count(), around.iter().cloned().fold(0.0f32, f32::max), around.iter().cloned().fold(f32::MAX, f32::min));
        assert!(lit_angles >= 18, "the band is lit over most of the circle, and no more than a gap of it is dark: {around:?}");
        assert!(brightest > 0.5 * CLICK_STRENGTH && dimmest < 0.6 * brightest, "it is bright somewhere and broken: {around:?}");
        assert_eq!(field.light(500.0, 350.0), 0.0, "the place of the click is dark once the ring has left it");
        // (MENDED to the new fact, design37: the hollow is 65 points wide and not 120, so what is near is 34 points from the click and not 67.)
        assert_eq!(field.light(530.0, 365.0), 0.0, "and so is what is near it");
        assert_eq!(field.light(500.0 + 250.0 + ring.front(10.5) + 1.0, 350.0), 0.0, "a point that the front has not reached is dark");
        assert_eq!(field.light(500.0, 70.0), 0.0, "the first message's band has none, though the band passes it");
        // The cells of the whole pane: a ring of letters around the place of the click and a bare middle.
        let cells = picture_with(1, QUIET, SIZE, &wake);
        let (cols, _) = grid(SIZE.0, SIZE.1);
        let middle = |col: u32, row: u32| cells[(row * cols + col) as usize];
        let (centre_col, centre_row) = ((500.0 / CELL_W) as u32, (350.0 / CELL_H) as u32);
        // (MENDED to the new fact, design37: the tail reaches 185 points behind the edge at 250 points out, where it was 130, so the hollow is smaller, 65 points
        // from the click; the box is 5 columns and 2 rows each way, 40 points from the click at its corners, where it was 10 and 5, 91.)
        for col in centre_col - 5..=centre_col + 5 {
            for row in centre_row - 2..=centre_row + 2 {
                assert_eq!(middle(col, row).light, 0.0, "col {col} row {row}");
            }
        }
        assert!(lit_cells(&cells, 0.2 * CLICK_STRENGTH) > 400, "{} cells are lit in its band", lit_cells(&cells, 0.2 * CLICK_STRENGTH));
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
        // the envelope (the orange of a letter goes with the light twice over and the share of cells that stand), so the envelope itself goes 1 : 0.78 : 0.57
        // (design37: it was 1 : 0.82 : 0.61 of a life of 2.2 seconds, and goes a hair quicker along three seconds, with the video's second sighting, 0.74 to 0.8
        // seconds, 0.76 of its first in the brightest per cent of the pixels: 10.4 against 13.7).
        let (first, second, third) = (ring.envelope(0.35), ring.envelope(0.85), ring.envelope(1.35));
        assert!((0.75..0.9).contains(&(second / first)) && (0.5..0.7).contains(&(third / first)), "{} and {}", second / first, third / first);
        // It goes to nothing over its last fifth, not at a stroke: with a tenth of the life left it has half of what the plain power of that would give.
        assert!((ring.envelope(CLICK_LIFE * 0.9) / (0.1f32).powf(CLICK_DECAY) - 0.5).abs() < 1e-3, "{}", ring.envelope(CLICK_LIFE * 0.9));
        // The band's front is 70 points to nothing when it begins and 8 more for each hundred that it has travelled, and its tail 80 and 42 more (design37: the
        // front was 96 and did not grow and the tail 90 and 16, a ring that read as a line; the video's band is as quick but has a skirt, 61 per cent of its
        // radius wide at a fifth of its height): 84 and 154 at 175 points out, 104 and 259 at 425.
        assert!((ring.front(0.0) - CLICK_FRONT).abs() < 1e-4 && (ring.front(0.35) - 84.0).abs() < 0.01 && (ring.front(0.85) - 104.0).abs() < 0.01, "{} {}", ring.front(0.35), ring.front(0.85));
        assert!((ring.behind(0.35) - 153.5).abs() < 0.01 && (ring.behind(0.85) - 258.5).abs() < 0.01, "{} and {}", ring.behind(0.35), ring.behind(0.85));
        // MENDED to the new fact (design37): the tail was shorter than the front at the very first instant (90 against 96, a press that opens from a point);
        // it is the longer from the first (80 against 70), as a skirt is, and it goes on being drawn out.
        assert!(ring.behind(0.0) > ring.front(0.0) && ring.behind(0.85) > ring.front(0.85) * 2.0, "the tail is longer than the front, and more so as the ring goes");
        assert!(ring.behind(0.85) > ring.behind(0.0) * 3.0, "the tail is drawn out as the ring goes");
    }

    #[test]
    fn the_light_of_a_click_goes_down_with_time_and_is_none_when_its_life_is_over() {
        let ring = Ring::click(300.0, 400.0, 10.0);
        // The most light that the ring gives anywhere in the pane (MENDED to the new fact, design37: the grain takes the band away in places, so the light at one
        // place does not go down by a rule, and the places move with the edge; the brightest place does).
        let at_edge = |age: f32| {
            let field = Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + age, &[ring]));
            let (cols, rows) = grid(SIZE.0, SIZE.1);
            (0..rows).flat_map(|row| (0..cols).map(move |col| (col, row))).map(|(col, row)| field.light((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H)).fold(0.0f32, f32::max)
        };
        let seen: Vec<f32> = [0.2, 0.6, 1.0, 1.4, 1.8, 2.1].iter().map(|&age| at_edge(age)).collect();
        assert!(seen.windows(2).all(|pair| pair[1] < pair[0]), "it only goes down: {seen:?}");
        assert!(seen[0] > 0.5 * CLICK_STRENGTH && seen[5] < 0.25 * CLICK_STRENGTH, "{seen:?}");
        assert_eq!(at_edge(CLICK_LIFE + 0.01), 0.0);
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(10.0 + CLICK_LIFE + 0.01, &[ring])).clicks(), 0, "a ring that has ended is not alive");
        assert_eq!(Field::new(2, QUIET, SIZE).with_wake(&Wake::new(9.9, &[ring])).clicks(), 0, "nor one that has not begun");
    }

    #[test]
    fn a_click_ring_is_quick_at_its_front_and_drawn_out_behind_it() {
        let ring = Ring::click(100.0, 400.0, 10.0);
        let now = 10.85;
        let field = Field::new(3, QUIET, SIZE).with_wake(&Wake::new(now, &[ring]));
        let edge = 100.0 + ring.radius(now);
        // The sum over a fan of nine rays (MENDED to the new fact, design37: the grain makes the light at one place a matter of its noise, so the two sides of the
        // edge are asked over a fan and not at one place; the front is the wider and the tail the longer, so the near side is lit about a third more than the far).
        let rays: Vec<f32> = (-4..=4).map(|step| step as f32 * 0.1).collect();
        let sum_at = |distance: f32| rays.iter().map(|angle| field.light(100.0 + distance * angle.cos(), 400.0 + distance * angle.sin())).sum::<f32>();
        let (ahead, behind, at_edge) = (sum_at(ring.radius(now) + 40.0), sum_at(ring.radius(now) - 40.0), sum_at(ring.radius(now)));
        assert!(behind > ahead * 1.2, "40 points behind the edge is lit {behind} and 40 ahead of it {ahead}");
        assert!(at_edge >= behind.max(ahead) * 0.85, "the edge itself is the brightest, or very near it, where the grain has it: {at_edge} against {behind} and {ahead}");
        assert_eq!(field.light(edge + ring.front(now) + 1.0, 400.0), 0.0, "nothing beyond the front");
        assert_eq!(field.light(edge - ring.behind(now) - 1.0, 400.0), 0.0, "nothing beyond the tail");
        assert!((0..9).any(|step| field.light(edge - ring.behind(now) + 30.0 + step as f32 * 6.0, 400.0) > 0.0), "and the tail is there to its end");
    }

    #[test]
    fn a_ring_is_gone_when_its_life_is_over_a_newer_one_took_it_or_its_band_has_left_the_pane() {
        let middle = Ring::click(512.0, 350.0, 5.0);
        assert!(!middle.gone(5.0, SIZE) && !middle.gone(5.0 + 1.5, SIZE), "a band that is still crossing the pane");
        // (MENDED to the new fact, design37: the tail is 80 points and 42 more for each hundred that the ring has travelled, so it has passed the farthest corner,
        // 620 points away, at 2.42 seconds and not at 1.69; the ring's life is 3.)
        assert!(!middle.gone(5.0 + 2.3, SIZE) && middle.gone(5.0 + 2.5, SIZE), "the tail has passed the farthest corner (620 points) at about 2.42 s: it has left the pane");
        assert!(!middle.gone(5.0 + 2.5, (0.0, 0.0)) && !middle.gone(5.0 + 2.5, (1024.0, 0.0)), "a pane that is not known says nothing of it");
        assert!(middle.gone(5.0 + CLICK_LIFE, (0.0, 0.0)), "but a life is a life");
        // From a corner the band has 1,240 points to go to the corner opposite and would take about four and a half seconds: its life ends first.
        let corner = Ring::click(0.0, 0.0, 5.0);
        assert!(!corner.gone(5.0 + 2.9, SIZE) && corner.gone(5.0 + CLICK_LIFE, SIZE), "a ring from a corner lives out its life");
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
        // 0.05 seconds in, the ring has reached 25 points and its front 96 more: what is beyond 125 points of the click is the calm field's. (MENDED to the new
        // fact: the front was 64 points and the last of these places 100 points from the click; design37's front is 96, so the place is now 140 points away.)
        for (x, y) in [(900.0, 640.0), (700.0, 380.0), (100.0, 100.0), (520.0, 520.0)] {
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

    /// The share of the cells of a region of the pane that stand, the mean gain and the mean size, at one moment, for the seeds `1..=6`.
    fn region_of(region: impl Fn(f32, f32) -> bool, moment: Moment) -> (f32, f32, f32) {
        let (cols, rows) = grid(SIZE.0, SIZE.1);
        let (mut cells, mut stood, mut gain, mut size) = (0usize, 0usize, 0.0f32, 0.0f32);
        for seed in 1..=6u64 {
            let field = Field::new(seed, moment, SIZE);
            for row in 0..rows {
                for col in 0..cols {
                    let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                    if !region(x, y) {
                        continue;
                    }
                    cells += 1;
                    let cell = field.cell(col, row, &static_of(seed, col, row));
                    if cell.glyph.is_some() {
                        stood += 1;
                        gain += cell.gain;
                        size += f32::from(cell.size);
                    }
                }
            }
        }
        (stood as f32 / cells as f32, gain / stood as f32, size / stood as f32)
    }

    #[test]
    fn the_room_is_thinner_smaller_and_fainter_at_its_middle_than_at_its_rim() {
        // design37: the Thread's words stand in the middle of the room, so the middle has fewer letters, a little smaller and fainter than the rim has.
        let rest = Moment { tick: 600, lit: 0.0 };
        let middle = |x: f32, y: f32| (x - SIZE.0 / 2.0).abs() < SIZE.0 / 6.0 && (y - SIZE.1 / 2.0).abs() < SIZE.1 / 6.0;
        let rim = |x: f32, y: f32| (x - SIZE.0 / 2.0).abs() > SIZE.0 / 3.0 || (y - SIZE.1 / 2.0).abs() > SIZE.1 / 3.0;
        let ((in_share, in_gain, in_size), (out_share, out_gain, out_size)) = (region_of(middle, rest), region_of(rim, rest));
        assert!(in_share < out_share * 0.5, "the middle has {in_share} of its cells and the rim {out_share}: not a vignette");
        assert!(in_share > 0.02, "the middle is a hole: {in_share} of its cells stand, a vignette is not a hole");
        assert!(in_gain < 0.72 && out_gain > 0.9, "the ink of the middle is {in_gain} of the neutral range and the rim's is {out_gain}");
        assert!(in_size < 1.0 && out_size > 1.5, "the middle's letters are of size {in_size} and the rim's {out_size} (of {DEPTH_SIZES})");
        // At the foot of the curve nothing is asked of the cell: the very middle is as quiet as the room gets, and the rim's corners are whole.
        let field = Field::new(1, rest, SIZE);
        assert_eq!(field.depth(SIZE.0 / 2.0, SIZE.1 / 2.0).0, 0.0);
        assert_eq!(field.depth(0.0, 0.0).0, 1.0);
        assert_eq!(field.depth(SIZE.0, SIZE.1).0, 1.0);
        // The room is its pane's: made wider, it keeps its quiet middle in the middle.
        for size in [(560.0, 700.0), (1600.0, 900.0), (300.0, 400.0)] {
            assert_eq!(Field::new(1, rest, size).depth(size.0 / 2.0, size.1 / 2.0).0, 0.0, "{size:?}");
        }
    }

    #[test]
    fn the_density_wanders_to_the_left_as_the_clock_goes_on_with_no_mean_and_never_by_more_than_its_amount() {
        let at = |tick: u32| Field::new(1, Moment { tick, lit: 0.0 }, SIZE);
        // The wave goes by to the left: what stood at `x` ten seconds ago stands where the wave has gone to since.
        let (early, late) = (at(0), at(120));
        let gone = WANDER_LENGTH * 10.0 / WANDER_PERIOD;
        for x in [0.0, 100.0, 333.0, 700.0] {
            assert!((late.wander(x - gone) - early.wander(x)).abs() < 1e-3, "the wave at {x} has not moved to {}: {} against {}", x - gone, late.wander(x - gone), early.wander(x));
        }
        // It has no mean over a wave and over a period, so the room is as dense as it was, and it never moves the noise by more than its amount.
        let across: f32 = (0..520).map(|x| early.wander(x as f32)).sum::<f32>() / 520.0;
        let along: f32 = (0..840).map(|tick| at(tick).wander(200.0)).sum::<f32>() / 840.0;
        assert!(across.abs() < 1e-3 && along.abs() < 1e-3, "mean across a wave {across}, along a period {along}");
        let most = (0..2000).map(|tick| at(tick).wander((tick % 700) as f32).abs()).fold(0.0, f32::max);
        assert!(most <= WANDER + 1e-6 && most > 0.9 * WANDER, "the amount of the wandering is {WANDER}: {most}");
        // Where a cell stands is then not the same at two moments of the clock with no ring of light between them, though every cell is what it was (the statics do not change).
        let statics: Vec<Static> = (0..60).map(|col| static_of(1, col, 20)).collect();
        let stands = |field: &Field| (0..60u32).filter(|col| field.cell(*col, 20, &statics[*col as usize]).glyph.is_some()).collect::<Vec<_>>();
        assert_ne!(stands(&at(0)), stands(&at(480)), "a row of cells is not the same forty seconds on");
    }

    #[test]
    fn a_letter_changes_once_in_its_waves_period_and_the_change_is_a_cross_fade_with_no_pop() {
        let calm = 1.0;
        for seed in [3u64, 8] {
            for (col, row) in [(5, 5), (40, 20), (90, 33), (130, 50), (17, 41)] {
                let own = static_of(seed, col, row);
                let period = WAVES[usize::from(own.family)].period;
                let ticks = (period * TICKS_A_SECOND as f32 * 3.0) as u32;
                let mut changes = 0;
                let mut last: Option<(u8, f32, Option<u8>)> = None;
                for tick in 0..ticks {
                    let field = Field::new(seed, Moment { tick, lit: calm }, SIZE);
                    let now = field.letters(&own);
                    assert!(now.0 < CHARS.len() as u8 && now.1 > 0.0 && now.1 <= 1.0, "{now:?}");
                    assert_eq!(now.1 < 1.0, now.2.is_some(), "the old letter is there exactly while the new one is coming in: {now:?}");
                    if let Some(before) = last {
                        if before.0 != now.0 {
                            changes += 1;
                            assert_eq!(now.2, Some(before.0), "the new letter takes the place of the one that was there, seed {seed} cell {col} {row} tick {tick}");
                            assert!(now.1 < 0.15, "a new letter begins from nothing: {now:?}");
                        } else {
                            assert!(now.1 + 1e-5 >= before.1, "a letter that is coming in only comes in more: {before:?} then {now:?}");
                        }
                        assert!((now.1 - before.1).abs() < 0.12 || before.0 != now.0, "no jump of a letter's share between two ticks: {before:?} then {now:?}");
                    }
                    last = Some(now);
                }
                assert!((2..=4).contains(&changes), "a letter changed {changes} times in three periods (cell {col} {row}, period {period})");
            }
        }
    }

    #[test]
    fn a_field_with_little_calm_has_one_letter_in_each_cell_and_no_breath() {
        for tick in [0, 55, 600, 6_000] {
            let (cols, rows) = grid(SIZE.0, SIZE.1);
            let field = Field::new(2, Moment { tick, lit: 0.0 }, SIZE);
            for row in (0..rows).step_by(3) {
                for col in (0..cols).step_by(2) {
                    let cell = field.cell(col, row, &static_of(2, col, row));
                    if cell.glyph.is_none() {
                        continue;
                    }
                    let (depth, _) = field.depth((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
                    assert_eq!((cell.fresh, cell.before), (1.0, None), "a field at rest draws one letter to a cell (tick {tick} cell {col} {row})");
                    assert_eq!(cell.gain, GAIN_MIDDLE + (1.0 - GAIN_MIDDLE) * depth, "and has no breath on its ink");
                }
            }
        }
    }

    #[test]
    fn the_breath_comes_round_in_nine_seconds_goes_out_from_the_middle_and_never_passes_its_top() {
        let seed = 5;
        let (col, row) = (120, 10);
        let own = static_of(seed, col, row);
        let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
        let gain_at = |tick: u32, lit: f32| {
            let field = Field::new(seed, Moment { tick, lit }, SIZE);
            let (depth, distance) = field.depth(x, y);
            (field.build(&own, 0.0, 1.0, depth, distance).gain / (GAIN_MIDDLE + (1.0 - GAIN_MIDDLE) * depth), distance)
        };
        let ninth = (BREATH_PERIOD * TICKS_A_SECOND as f32) as u32;
        let (mut least, mut most) = (f32::MAX, 0.0f32);
        for tick in 0..ninth {
            let (share, _) = gain_at(tick + 5_000, 1.0);
            assert!((share - gain_at(tick + 5_000 + ninth, 1.0).0).abs() < 2e-3, "the breath comes round in nine seconds: tick {tick}");
            least = least.min(share);
            most = most.max(share);
        }
        assert!(most > 1.0 + BREATH * 0.97 && most <= 1.0 + BREATH + 1e-4, "the top of the breath is {most}");
        assert!((1.0 - BREATH - 1e-4..1.0 - BREATH * 0.97).contains(&least), "the bottom of the breath is {least}");
        // With half the calm the breath is half as deep, and with none it is not there.
        let half = (0..ninth).map(|tick| gain_at(tick + 5_000, 0.5).0).fold(0.0f32, f32::max);
        assert!((half - (1.0 + BREATH * 0.5)).abs() < 0.01, "{half}");
        assert!((0..ninth).all(|tick| (gain_at(tick + 5_000, 0.0).0 - 1.0).abs() < 1e-6));
        // It goes out from the middle: the top of the breath of a cell farther out comes later, by `BREATH_RIPPLE` of a period for each reach of the room.
        let peak_of = |col: u32, row: u32| {
            let (x, y) = ((col as f32 + 0.5) * CELL_W, (row as f32 + 0.5) * CELL_H);
            let own = static_of(seed, col, row);
            let mut best = (0u32, 0.0f32, 0.0f32);
            for tick in 0..ninth {
                let field = Field::new(seed, Moment { tick, lit: 1.0 }, SIZE);
                let (depth, distance) = field.depth(x, y);
                let share = field.build(&own, 0.0, 1.0, depth, distance).gain / (GAIN_MIDDLE + (1.0 - GAIN_MIDDLE) * depth);
                if share > best.1 {
                    best = (tick, share, distance);
                }
            }
            (best.0 as f32 / TICKS_A_SECOND as f32, best.2)
        };
        let ((near_time, near), (far_time, far)) = (peak_of(79, 29), peak_of(5, 5));
        let lag = ((far_time - near_time) - BREATH_RIPPLE * BREATH_PERIOD * (far - near)).rem_euclid(BREATH_PERIOD);
        assert!(far > near + 0.5 && (lag < 0.3 || lag > BREATH_PERIOD - 0.3), "the top of the breath at {near_time} s ({near} reaches out) and at {far_time} s ({far}): off by {lag} s");
    }

    #[test]
    fn a_ring_swells_the_letters_by_a_step_of_size_where_it_is_lit_most_and_they_never_pass_the_table() {
        // MENDED to the new fact (design37): the swell is one step and not three, and the calm rings are about half of what they were (they reach 0.52 and the
        // grain and the envelope take their share), so what lights a cell by more than half of the ceiling is a click's ring: the rings of this pin are clicks.
        let (mut swollen, mut lit_a_little, mut stayed) = (0usize, 0usize, 0usize);
        for seed in 0..4u64 {
            for tick in (0..1_800).step_by(11) {
                let now = seconds_of(tick);
                let rings = [Ring::click(300.0, 300.0, now - 0.3), Ring::click(700.0, 450.0, now - 0.7)];
                for cell in picture_with(seed, Moment { tick, lit: 1.0 }, SIZE, &Wake::new(now, &rings)) {
                    if cell.glyph.is_none() {
                        continue;
                    }
                    assert!(usize::from(cell.size) < SIZES.len(), "size {} of {}", cell.size, SIZES.len());
                    if cell.light == 0.0 {
                        assert!(cell.size < DEPTH_SIZES, "a cell with no light is of the room's depth: size {}", cell.size);
                    }
                    if cell.light > LIGHT_MAX * 0.55 {
                        let by_depth = cell.size.saturating_sub(SWELL_STEPS);
                        assert!(cell.size >= SWELL_STEPS && by_depth < DEPTH_SIZES, "a cell lit more than half has swollen: size {} at light {}", cell.size, cell.light);
                        swollen += 1;
                    }
                    if cell.light > 0.0 && cell.light < LIGHT_MAX * 0.4 {
                        lit_a_little += 1;
                        stayed += usize::from(cell.size < DEPTH_SIZES);
                    }
                }
            }
        }
        assert!(swollen > 20, "no cell was seen lit more than half: {swollen}");
        assert!(stayed * 10 > lit_a_little * 9, "a cell lit a little has not swollen: {stayed} of {lit_a_little}");
    }

    #[test]
    fn the_grid_covers_the_pane() {
        assert_eq!(grid(1024.0, 700.0), (158, 59));
        assert_eq!(grid(300.0, 12.0), (47, 1));
        assert_eq!(grid(0.0, 0.0), (0, 0));
        assert_eq!(grid(-5.0, 20.0), (0, 2));
    }
}
