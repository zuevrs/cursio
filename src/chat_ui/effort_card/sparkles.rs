//! The little icons that leave the handle as it lands on the top stop and go on twinkling round it while the show runs, and the faint dotted
//! rays that stand out of it for a moment (`build73_effort_signatures`, t1; the schedule of each kind is `build86_effort_like_the_video`, e7). Every number
//! below is read off the post's video, frame by frame, with ONE detector for the video and for ours (`measure2.tsv` of that task's run folder has the table,
//! and the run folder of build86 has `tools/e7_table.py`): the icons are thin six-armed asterisks mostly (six in ten), pluses and crosses, 4.4 to 5.6
//! points tip to tip, drawn in the handle's own colour lightened and 40 to 95 in 100 strong; they come up in a tenth of a second round the handle, 15 to 22
//! points from its middle, and drift out a few points a second; the first of them are flashes in the first tenth of a second, then three or four
//! stand round the handle for as long as the show runs. Each of the four windows of the video has its own count at each moment (`Flavour`), and the faint
//! dotted rays are rows of tiny dots three points apart that stand out of the handle's edge for half a second at a landing.
//!
//! All of it is arithmetic of a seed and the show's clock, as the figures and the arrival are: the same seed at the same time is the same
//! picture, and a test pins each curve. A wave belongs to a landing that was SEEN (`landed`): a card that is opened at the top stop, or a menu
//! that is closed and opened again there, has the trickle alone, already under way, so a burst never replays.

use super::engine::unit;
use crate::vendors::effort_look::Show;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// What an icon is drawn as: an asterisk (three thin strokes, one of them upright), a plus, a cross or a lone dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Asterisk,
    Plus,
    Cross,
    Dot,
}

/// One icon: where it is from the middle of the handle in points, how big (tip to tip), how strong (0 to 1), which way it is turned, what it is
/// and how new it is (1 as it is born, 0 from half a second on: a new one is cream, the look's own tint is what it settles to).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twinkler {
    pub dx: f32,
    pub dy: f32,
    pub size: f32,
    pub alpha: f32,
    pub turn: f32,
    pub glyph: Glyph,
    pub warm: f32,
}

/// One dotted ray: which way it points, how far from the middle of the handle its first dot stands, how many dots it has and how strong it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DottedRay {
    pub angle: f32,
    pub from: f32,
    pub dots: usize,
    /// How far apart the dots are, in points.
    pub pitch: f32,
    pub alpha: f32,
}

/// What a kind of show makes of the grammar, from the video's own window of it: when each icon of the first wave is born and how long it lives, the trickle
/// that follows, how big an icon is, the shares of the glyphs as running sums (asterisk, then plus, then cross; what is left of 1 is dots), how many dotted
/// rays a landing throws, in which seconds they are born, how long each holds its strength and how long it lives, and the lone specks (tiny dots) that the
/// detector counts besides the icons: from when to when, one each how many seconds (`specks`). The lists are the counts of the one detector at +0.1, +0.2,
/// +0.3, +0.5, +1.0 and +1.5 s for the four windows the video has (`build86_effort_like_the_video`, e7: the first pass thinned one list of seven by a
/// share, which gave a kind the right NUMBER on the average and the wrong one at each moment).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flavour {
    /// The wave: `(born, life)` of each icon, in seconds after a landing that was seen. A card opened at the top stop has no wave.
    pub wave: &'static [(f32, f32)],
    /// The trickle that goes on after the wave, `(first born, seconds between births, (least life, most life))`. A gap of 0 is no trickle.
    pub trickle: (f32, f32, (f32, f32)),
    /// How big an icon is, tip to tip, in points: least and most.
    pub size: (f32, f32),
    pub shares: [f32; 3],
    pub rays: usize,
    pub rays_born: (f32, f32),
    pub ray_life: f32,
    /// How long a dotted ray holds its full strength before it fades to nothing at `ray_life`, in seconds.
    pub ray_hold: f32,
    /// Whether the rays are long (Starfall's and Eureka's: from a few points out of the handle's middle to 25 or so, as the video's are, seven to nine dots
    /// each) and not the short ones of Ultrathink's window (three dots, 14 to 18 points out).
    pub long_rays: bool,
    pub specks: (f32, f32, f32),
}

/// Ultrathink's wave: four icons in the first tenth of a second that are mostly gone by 0.3 s, two that stand from 0.3 s, and four that live as long as the
/// trickle's do (1.6 to 1.7 s) and are born from 0.6 s on, so that four are alight at 1.0 and at 1.5 s as in the video (the detector counts 3.5 to 4 at 0.1 s,
/// 3.2 to 5 at 0.2, 2 at 0.3, 2 to 3 at 0.5, 4 at 1.0 and 4 at 1.5) and an icon fades as slowly as the video's tracked ones (0.9 s).
const ULTRATHINK_WAVE: [(f32, f32); 9] = [
    (0.00, 0.30), (0.03, 0.42), (0.06, 0.22), (0.09, 0.52), (0.30, 0.70), (0.45, 1.70), (0.60, 1.70), (0.75, 1.70), (0.90, 1.70),
];
/// Comet's: two or three icons in the first 0.3 s (the detector counts 2 to 3 at 0.1 s, 2 at 0.2, 1 at 0.3) and none after.
const COMET_WAVE: [(f32, f32); 3] = [(0.00, 0.22), (0.04, 0.30), (0.08, 0.17)];
/// Starfall's: three pluses in the first 0.4 s (3 at 0.1 and 0.2 s, 1 to 2 at 0.3, 0 to 1 at 0.5) and one that stands at 1.5 s.
const STARFALL_WAVE: [(f32, f32); 4] = [(0.00, 0.34), (0.04, 0.40), (0.08, 0.30), (1.25, 0.55)];
/// Eureka's: one at 0.1 s (0.8 in the detector), one at 0.5 s and one at 1.5 s.
const EUREKA_WAVE: [(f32, f32); 3] = [(0.02, 0.20), (0.34, 0.40), (1.30, 0.50)];

/// Ultrathink's window (2.45 s of the video, which the five kinds that have no window of their own take too): three or four icons at a time, one or two dotted rays in
/// 0.3 to 0.6 s, and many specks round 0.2 to 0.8 s (the detector's dots: 0 to 0.5 at 0.1 s, 2 to 3 at 0.2, 5 to 7 at 0.3, 7 to 9 at 0.5, 1 at 1.0).
pub const ULTRATHINK: Flavour = Flavour {
    wave: &ULTRATHINK_WAVE, trickle: (1.7, 0.5, (1.5, 1.9)), size: (4.8, 6.2), shares: [0.60, 0.80, 0.95],
    rays: 4, rays_born: (0.25, 0.60), ray_life: 0.55, ray_hold: RAY_HOLD, long_rays: false, specks: (0.14, 0.40, 0.0125),
};
/// Comet's window (15.65 s): a few icons at the start and then lone white specks, and the rays that Comet has of its own (`comet_dots`) are not these.
pub const COMET: Flavour = Flavour {
    wave: &COMET_WAVE, trickle: (1.9, 2.2, (0.9, 1.2)), size: (4.4, 6.2), shares: [0.45, 0.75, 1.0],
    rays: 0, rays_born: (0.0, 0.0), ray_life: 0.0, ray_hold: 0.0, long_rays: false, specks: (0.15, 1.60, 0.30),
};
/// Starfall's window (24.45 s): a few small pluses, and seven rows of dots that stand from about 0.1 s to 0.75 s (the detector's dots: 4 to 5 at 0.1 s, 17 at
/// 0.2, 24 at 0.3, 17 to 20 at 0.5 and none at 1.0).
pub const STARFALL: Flavour = Flavour {
    wave: &STARFALL_WAVE, trickle: (1.8, 1.7, (0.8, 1.0)), size: (3.0, 4.2), shares: [0.0, 0.90, 1.0],
    rays: 7, rays_born: (0.13, 0.36), ray_life: 0.65, ray_hold: 0.30, long_rays: true, specks: (0.20, 0.65, 0.12),
};
/// Eureka's window (37.95 s): a few small icons, and seven rows of dots in the first 0.15 s that hold to 0.4 s and are gone by 0.9 s (the detector's dots: 23
/// at 0.1 s and 0.2, 18 to 20 at 0.3, 12 at 0.5, 2 at 1.0).
pub const EUREKA: Flavour = Flavour {
    wave: &EUREKA_WAVE, trickle: (1.9, 1.9, (0.7, 0.9)), size: (3.0, 4.4), shares: [0.40, 0.60, 0.75],
    rays: 7, rays_born: (0.0, 0.08), ray_life: 0.58, ray_hold: 0.18, long_rays: true, specks: (0.05, 0.40, 0.07),
};

/// The grammar of a kind of show: the video's window where it has one and Ultrathink's where it has none.
pub fn flavour(show: Show) -> Flavour {
    match show {
        Show::Comet => COMET,
        Show::Starfall => STARFALL,
        Show::Pulse => EUREKA,
        _ => ULTRATHINK,
    }
}

/// A hair early or late, by up to this much either way, each icon of a trickle is born (`Flavour::trickle` says when and how often).
pub const TRICKLE_LOOSE: f32 = 0.08;
/// How far from the middle of the handle an icon is born, least and most, and how fast it drifts outward after that, in points a second (the
/// video's, tracked: born 16 to 24 points out, a median of 18, drifting 5 to 7).
pub const FIRST_R: (f32, f32) = (15.5, 21.5);
pub const DRIFT: (f32, f32) = (3.5, 7.0);
/// How thick the strokes of an icon are, in points (0.65 in the video, through its blur). How big an icon is, tip to tip, is the kind's own (`Flavour::size`).
pub const STROKE: f32 = 0.7;
/// The diameter of a lone dot, in points.
pub const DOT: f32 = 1.2;
/// How long an icon takes to come up, and how much of its life it holds before it fades, linearly, to nothing.
pub const COME: f32 = 0.10;
pub const HOLD: f32 = 0.45;
/// How strong an icon is at its fullest, least and most (the video's icons run from a dim tan to a near-white cream), and how much it twinkles.
pub const PEAK: (f32, f32) = (0.40, 0.95);
pub const TWINKLE: f32 = 0.10;
/// How long a new icon stays cream before it settles to the look's own tint, and the last moment at which one is born cream: the icons the wave adds later
/// (`ULTRATHINK_WAVE`'s last four) are the trickle's own kind and are born in the look's tint.
pub const WARM: f32 = 0.50;
pub const CREAM_UNTIL: f32 = 0.50;
/// The most icons that are alight at once, wave and trickle together.
pub const MOST: usize = 13;

/// The golden angle, which spreads consecutive icons round the handle so that two that live at once are never neighbours.
const GOLDEN: f32 = 2.399_963;

/// 0 to 1 along a smooth step (the ease of the whole show).
pub(super) fn smooth(x: f32) -> f32 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The number `u` (0 to 1) of the way through `range`.
pub(super) fn between(range: (f32, f32), u: f32) -> f32 {
    range.0 + (range.1 - range.0) * u
}

/// One slot of the schedule: when it is born, how long it lives, where it is in the order that spreads icons round the handle and whether it
/// belongs to the wave.
struct Slot {
    born: f32,
    life: f32,
    order: i64,
    wave: bool,
    id: u64,
}

/// The slots that can be alight at `t`, for a `seed`: the wave while `landed`, and the trickle. With a landing the trickle begins at its first
/// slot; without one it is already under way, so that the slots that began before the show did are there too, part of the way through their lives.
fn slots(seed: u64, t: f32, landed: bool, flavour: Flavour) -> Vec<Slot> {
    let mut out = Vec::new();
    if landed {
        for (i, &(born, life)) in flavour.wave.iter().enumerate() {
            let jitter = 0.02 * (unit(seed, 90, i as u64, 0) - 0.5);
            out.push(Slot { born: born + jitter, life: life * (0.92 + 0.16 * unit(seed, 91, i as u64, 0)), order: i as i64, wave: true, id: i as u64 });
        }
    }
    let (from, every, life) = flavour.trickle;
    if every > 0.0 {
        let first = if landed { 0 } else { ((t - life.1 - from) / every).floor() as i64 - 1 };
        let last = ((t - from) / every).ceil() as i64 + 1;
        for k in first..=last {
            let id = (k as u64).wrapping_add(1000);
            let born = from + every * k as f32 + 2.0 * TRICKLE_LOOSE.min(0.3 * every) * (unit(seed, 92, id, 0) - 0.5);
            out.push(Slot { born, life: between(life, unit(seed, 93, id, 0)), order: flavour.wave.len() as i64 + k, wave: false, id });
        }
    }
    out
}

/// How strong an icon is `age` seconds into a life of `life`, 0 to 1 (before its own peak and its twinkle): up in `COME`, full until `HOLD` of its
/// life and then down, in a straight line, to nothing at the end (the video's icons hold and fade out slowly: one went from 121 to 13 in contrast
/// over 0.9 s).
pub fn envelope(age: f32, life: f32) -> f32 {
    if !(0.0..life).contains(&age) {
        return 0.0;
    }
    smooth(age / COME) * (1.0 - ((age / life - HOLD) / (1.0 - HOLD)).clamp(0.0, 1.0))
}

/// The icons alight `t` seconds after the handle came to the top stop, for a pane's `seed` (so that two panes do not twinkle alike). `landed`: the
/// handle came by a move that was seen, so the first wave is there. None before the show began; never more than `MOST`.
pub fn twinklers(seed: u64, t: f32, landed: bool, flavour: Flavour) -> Vec<Twinkler> {
    let mut out = twinklers_all(seed, t, landed, flavour);
    out.truncate(MOST);
    out
}

/// What `twinklers` has before it is cut to `MOST`. The schedule never makes more than that (a test reads this and says so), so the cut takes nothing:
/// it is there so that the bound is the code's and not only the test's.
pub(super) fn twinklers_all(seed: u64, t: f32, landed: bool, flavour: Flavour) -> Vec<Twinkler> {
    let mut out = Vec::new();
    if t < 0.0 {
        return out;
    }
    let phase = TAU * unit(seed, 94, 0, 0);
    for slot in slots(seed, t, landed, flavour) {
        let age = t - slot.born;
        if !(0.0..slot.life).contains(&age) {
            continue;
        }
        let draw = |salt: u64| unit(seed, 96 + salt, slot.id, 0);
        let twinkle = 1.0 + TWINKLE * (TAU * (1.3 * age + draw(1))).sin();
        let alpha = (between(PEAK, draw(2)) * envelope(age, slot.life) * twinkle).clamp(0.0, 1.0);
        let radius = between(FIRST_R, draw(3)) + between(DRIFT, draw(4)) * age;
        let angle = phase + GOLDEN * slot.order as f32 + 0.35 * (draw(5) - 0.5);
        let pick = draw(6);
        let glyph = if pick < flavour.shares[0] {
            Glyph::Asterisk
        } else if pick < flavour.shares[1] {
            Glyph::Plus
        } else if pick < flavour.shares[2] {
            Glyph::Cross
        } else {
            Glyph::Dot
        };
        // An asterisk stands on one upright arm, a plus on a horizontal and a vertical, a cross on the two diagonals; each is a little askew.
        let turn = match glyph {
            Glyph::Asterisk | Glyph::Dot => 0.5 * (draw(7) - 0.5),
            Glyph::Plus => 0.5 * (draw(7) - 0.5),
            Glyph::Cross => 0.4 * (draw(7) - 0.5),
        };
        let warm = if slot.wave && slot.born < CREAM_UNTIL { (1.0 - age / WARM).clamp(0.0, 1.0) } else { 0.0 };
        out.push(Twinkler { dx: radius * angle.cos(), dy: radius * angle.sin(), size: between(flavour.size, draw(8)), alpha, turn, glyph, warm });
    }
    out
}

/// The strokes of an icon, each as two ends from its middle in points (an asterisk three, a plus and a cross two, a dot none): `size` tip to tip,
/// turned by `turn`.
pub fn strokes(glyph: Glyph, size: f32, turn: f32) -> Vec<((f32, f32), (f32, f32))> {
    let arms: &[f32] = match glyph {
        Glyph::Asterisk => &[FRAC_PI_2, FRAC_PI_2 - PI / 3.0, FRAC_PI_2 + PI / 3.0],
        Glyph::Plus => &[0.0, FRAC_PI_2],
        Glyph::Cross => &[FRAC_PI_4, FRAC_PI_4 + FRAC_PI_2],
        Glyph::Dot => &[],
    };
    arms.iter()
        .map(|arm| {
            let (sin, cos) = (arm + turn).sin_cos();
            ((-cos * size / 2.0, -sin * size / 2.0), (cos * size / 2.0, sin * size / 2.0))
        })
        .collect()
}

/// How soon a dotted ray comes up and how long it holds, in seconds (how long it lives is the kind's own, `Flavour::ray_life`), and how strong it is at
/// its fullest. The video's rows are three dots, 6.2 to 6.4 points from the first to the last, and as bright as an icon (the first count of build73
/// had them at half that strength and four to six dots long, and the detector found two of the video's seven).
pub const RAY_COME: f32 = 0.06;
pub const RAY_HOLD: f32 = 0.15;
pub const RAY_PEAK: f32 = 1.0;
/// How far apart the dots of a ray are (3.1 points in the video, to within a tenth), how far from the middle of the handle the first one stands,
/// least and most, how many dots a ray has, least and most, and how wide a dot is.
pub const RAY_PITCH: f32 = 3.1;
pub const RAY_FROM: (f32, f32) = (14.0, 18.0);
pub const RAY_DOTS: (usize, usize) = (3, 3);
pub const RAY_DOT: f32 = 1.0;
/// The long rays (`Flavour::long_rays`): at the same pitch, from nearer the handle, with more dots. The video's rays in the windows of Starfall and Eureka
/// are rows of dashes that reach past the handle's flare to 25 points or so, which three dots at 14 points did not.
pub const LONG_FROM: (f32, f32) = (7.0, 10.0);
pub const LONG_DOTS: (usize, usize) = (7, 9);

/// Comet's eight faint rays, which in the video are rows of tiny dots (three, outer one brightest) at 45 degrees apart round the head that come in over the
/// first second after a landing and are gone by 2.3 s (`comet_strength`): how many, how many dots, how far from the middle of the handle the first dot stands,
/// and how strong a ray is at rest and at its fullest.
pub const COMET_RAYS: usize = 8;
pub const COMET_DOTS: usize = 3;
pub const COMET_FROM: f32 = 15.5;
pub const COMET_REST: f32 = 0.04;
pub const COMET_PEAK: f32 = 0.37;
/// How strong Comet's rays are on the show's clock, 0 to 1, as the one detector counts them in the video's window (15.65 s, ten frames a second): the dots round
/// the handle, as a share of the most (nine, at 1.1 and 1.2 s), are 0 until 0.3 s, a ninth (one dot) at 0.5 s, 0.44 at 0.6 s, 0.67 at 0.7 s, 1 at 1.1 to 1.2 s, 0.67 at 1.3 and 1.4 s,
/// 0.44 from 1.5 to 1.8 s, 0.22 at 1.9 and 2.0 s and 0 from 2.3 s. The first pass tied the rays to the breath of the glow (its crest at 0.31 s, the next at 1.56 s),
/// which has its top where the video's has its low and no second crest in the video (`build86_effort_like_the_video`, e7). The detector's count is not a straight
/// line of a ray's strength (a dot under its contrast of nine is not counted, one over it is, and the dots are all about as bright), so the points here are the
/// strengths at which the lab counted the video's numbers at the peak of 0.37: a fifth at 0.5 s gives 1, 0.44 gives 4 and 0.78 gives 7 to 9.
pub const COMET_ENVELOPE: [(f32, f32); 13] = [
    (0.30, 0.00), (0.50, 0.20), (0.60, 0.44), (0.70, 0.67), (0.85, 0.60), (1.00, 0.78), (1.15, 1.00), (1.25, 1.00), (1.35, 0.67), (1.50, 0.44), (1.85, 0.44), (2.00, 0.22), (2.30, 0.00),
];

/// The strength of Comet's rays at `t` seconds of its clock: `COMET_ENVELOPE`, a smooth step between its points, and 0 outside it.
pub fn comet_strength(t: f32) -> f32 {
    let list = &COMET_ENVELOPE;
    if t <= list[0].0 || t >= list[list.len() - 1].0 {
        return 0.0;
    }
    let at = list.iter().position(|point| point.0 > t).unwrap_or(list.len() - 1);
    let (from, to) = (list[at - 1], list[at]);
    from.1 + (to.1 - from.1) * smooth((t - from.0) / (to.0 - from.0))
}

/// Comet's dotted rays at `t` seconds of its clock: `comet_strength` says how strong they are, and each ray twinkles a little on its own.
pub fn comet_dots(seed: u64, t: f32) -> Vec<DottedRay> {
    let lift = COMET_REST + (COMET_PEAK - COMET_REST) * comet_strength(t);
    (0..COMET_RAYS)
        .map(|i| {
            let id = i as u64;
            let twinkle = 0.75 + 0.25 * (TAU * (t * (0.6 + 0.4 * unit(seed, 291, id, 0)) + unit(seed, 292, id, 0))).sin();
            DottedRay {
                angle: TAU * i as f32 / COMET_RAYS as f32 + 0.4 + 0.12 * (unit(seed, 293, id, 0) - 0.5),
                from: COMET_FROM,
                dots: COMET_DOTS,
                pitch: RAY_PITCH,
                alpha: lift * twinkle,
            }
        })
        .collect()
}

/// The dotted rays `since` seconds after a landing that was seen (none where there was none, and none from `RAY_LIFE` after the last was born).
pub fn dotted_rays(seed: u64, since: Option<f32>, flavour: Flavour) -> Vec<DottedRay> {
    let Some(since) = since.filter(|since| *since >= 0.0) else { return Vec::new() };
    let phase = TAU * unit(seed, 97, 0, 0);
    (0..flavour.rays)
        .filter_map(|i| {
            let id = i as u64;
            let born = between(flavour.rays_born, (i as f32 + unit(seed, 98, id, 0)) / flavour.rays as f32);
            let age = since - born;
            if !(0.0..flavour.ray_life).contains(&age) {
                return None;
            }
            let alpha = RAY_PEAK * smooth(age / RAY_COME) * (1.0 - smooth((age - flavour.ray_hold) / (flavour.ray_life - flavour.ray_hold)));
            let (count, from) = if flavour.long_rays { (LONG_DOTS, LONG_FROM) } else { (RAY_DOTS, RAY_FROM) };
            let dots = count.0 + (unit(seed, 99, id, 0) * (count.1 - count.0 + 1) as f32) as usize;
            Some(DottedRay { angle: phase + GOLDEN * i as f32, from: between(from, unit(seed, 100, id, 0)), dots: dots.min(count.1), pitch: RAY_PITCH, alpha })
        })
        .collect()
}

/// How long a speck lives, least and most, and how strong it is at its fullest. A speck is a lone tiny dot: in the video's windows the detector finds
/// as many dots as it finds icons (a half of Ultrathink's, nine in ten of Starfall's, all but all of Eureka's), and the icons of the schedule above
/// are only the glyphs of them.
pub const SPECK_LIFE: (f32, f32) = (0.35, 0.55);
pub const SPECK_PEAK: (f32, f32) = (0.55, 0.95);
/// The most specks that are alight at once.
pub const SPECK_MOST: usize = 24;

/// The lone specks of a landing, `t` seconds after the handle came: one each `every` seconds (a little early or late) from the kind's `from` to its
/// `to`, each up in a twentieth of a second 14 to 26 points from the middle of the handle, drifting out and gone in about half a second. They belong
/// to a landing that was seen, as the wave does.
pub fn specks(seed: u64, t: f32, landed: bool, flavour: Flavour) -> Vec<Twinkler> {
    let mut out = specks_all(seed, t, landed, flavour);
    out.truncate(SPECK_MOST);
    out
}

/// What `specks` has before it is cut to `SPECK_MOST` (see `twinklers_all`).
pub(super) fn specks_all(seed: u64, t: f32, landed: bool, flavour: Flavour) -> Vec<Twinkler> {
    let (from, to, every) = flavour.specks;
    if !landed || t < from || every <= 0.0 {
        return Vec::new();
    }
    let last = (((to - from) / every).floor() as i64).max(0);
    let phase = TAU * unit(seed, 101, 0, 0);
    (0..=last)
        .filter_map(|k| {
            let id = k as u64;
            let born = from + every * k as f32 + 0.4 * every * (unit(seed, 102, id, 0) - 0.5);
            let life = between(SPECK_LIFE, unit(seed, 103, id, 0));
            let age = t - born;
            if !(0.0..life).contains(&age) {
                return None;
            }
            let alpha = between(SPECK_PEAK, unit(seed, 104, id, 0)) * smooth(age / 0.05) * (1.0 - smooth((age - 0.4 * life) / (0.6 * life)));
            let radius = between(FIRST_R, unit(seed, 105, id, 0)) + between(DRIFT, unit(seed, 106, id, 0)) * age;
            let angle = phase + GOLDEN * (k as f32 + 3.0) + 0.5 * (unit(seed, 107, id, 0) - 0.5);
            Some(Twinkler { dx: radius * angle.cos(), dy: radius * angle.sin(), size: DOT, alpha, turn: 0.0, glyph: Glyph::Dot, warm: (1.0 - age / WARM).clamp(0.0, 1.0) })
        })
        .collect()
}
