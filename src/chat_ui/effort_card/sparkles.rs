//! The little icons that leave the handle as it lands on the top stop and go on twinkling round it while the show runs, and the faint dotted
//! rays that stand out of it for a moment (`build73_effort_signatures`, t1). Every number below is read off the post's video, frame by frame, with
//! ONE detector for the video and for ours (`measure2.tsv` of that task's run folder has the table): the icons are thin six-armed asterisks mostly
//! (six in ten), pluses and crosses, 4.4 to 5.6 points tip to tip, drawn in the handle's own colour lightened and 40 to 95 in 100 strong; they
//! come up in a tenth of a second round the handle, 15 to 22 points from its middle, and drift out a few points a second; a first wave of seven
//! stands round the handle in the first second (three at 0.1 s, eight at 0.6 s, five at 0.95 s) and a steady trickle of three or four goes on
//! for as long as the show runs. The faint dotted rays are rows of tiny dots three points apart that stand out of the handle's edge for half a
//! second at a landing.
//!
//! All of it is arithmetic of a seed and the show's clock, as the figures and the arrival are: the same seed at the same time is the same
//! picture, and a test pins each curve. A wave belongs to a landing that was SEEN (`landed`): a card that is opened at the top stop, or a menu
//! that is closed and opened again there, has the trickle alone, already under way, so a burst never replays.

use super::arrival;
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

/// What a kind of show makes of the grammar, from the video's own window of it: how many of the slots of the schedule are lit (1 all), the shares of
/// the glyphs as running sums (asterisk, then plus, then cross; what is left of 1 is dots), how many dotted rays a landing throws, in which seconds
/// they are born and how long each lives, and the lone specks (tiny dots) that the detector counts besides the icons: from when to when, one each how
/// many seconds (`specks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flavour {
    pub density: f32,
    pub shares: [f32; 3],
    pub rays: usize,
    pub rays_born: (f32, f32),
    pub ray_life: f32,
    /// Whether the rays are long (Starfall's and Eureka's: from a few points out of the handle's middle to 25 or so, as the video's are, seven to nine dots
    /// each) and not the short ones of Ultrathink's window (three dots, 14 to 18 points out).
    pub long_rays: bool,
    pub specks: (f32, f32, f32),
}

/// Ultrathink's window (2.45 s of the video, which the five kinds that have no window of their own take too): one or two dotted rays in 0.3 to 0.6 s,
/// and a speck now and then (the video's detector finds as many dots as icons there).
pub const ULTRATHINK: Flavour = Flavour { density: 1.0, shares: [0.60, 0.80, 0.95], rays: 2, rays_born: (0.30, 0.60), ray_life: 0.55, long_rays: false, specks: (0.10, 1.25, 0.15) };
/// Comet's window (15.65 s): no icon but a few lone white specks, mostly from 0.6 s on, and the rays that Comet has of its own (`comet_dots`) are not these.
pub const COMET: Flavour = Flavour { density: 0.25, shares: [0.10, 0.20, 0.30], rays: 0, rays_born: (0.0, 0.0), ray_life: 0.0, long_rays: false, specks: (0.55, 1.45, 0.11) };
/// Starfall's window (24.45 s): a few pluses, and five dotted rays that stand from 0.12 s to a second and a bit.
pub const STARFALL: Flavour = Flavour { density: 0.5, shares: [0.15, 0.85, 0.92], rays: 5, rays_born: (0.12, 0.34), ray_life: 0.80, long_rays: true, specks: (0.20, 0.80, 0.12) };
/// Eureka's window (37.95 s): a few icons, and seven dotted rays in the first 0.15 s that are gone by 0.7 s.
pub const EUREKA: Flavour = Flavour { density: 0.35, shares: [0.40, 0.60, 0.75], rays: 7, rays_born: (0.0, 0.15), ray_life: 0.55, long_rays: true, specks: (0.05, 0.40, 0.07) };

/// The grammar of a kind of show: the video's window where it has one and Ultrathink's where it has none.
pub fn flavour(show: Show) -> Flavour {
    match show {
        Show::Comet => COMET,
        Show::Starfall => STARFALL,
        Show::Pulse => EUREKA,
        _ => ULTRATHINK,
    }
}

/// The first wave: when each icon is born and how long it lives, in seconds after the handle landed. The video shows three of them at 0.1 s, five at
/// 0.25 s, seven or eight from 0.4 s to 0.8 s, five at 0.95 s and two or three at 1.1 s (the icons of the wave that the trickle has not taken over).
pub const WAVE: [(f32, f32); 7] = [(0.02, 0.90), (0.06, 0.95), (0.10, 0.80), (0.20, 0.75), (0.26, 0.80), (0.34, 0.80), (0.42, 0.65)];
/// The trickle that goes on after the wave: the first is born at `TRICKLE_FROM` and one more each `TRICKLE_EVERY` (a hair early or late, by up to
/// `TRICKLE_LOOSE` either way), each living `TRICKLE_LIFE` seconds (least and most). Three or four are alight at a time, as in the video from
/// 1.1 s to the end of the stay.
pub const TRICKLE_FROM: f32 = 0.70;
pub const TRICKLE_EVERY: f32 = 0.50;
pub const TRICKLE_LOOSE: f32 = 0.08;
pub const TRICKLE_LIFE: (f32, f32) = (1.5, 1.9);
/// How far from the middle of the handle an icon is born, least and most, and how fast it drifts outward after that, in points a second (the
/// video's, tracked: born 16 to 24 points out, a median of 18, drifting 5 to 7).
pub const FIRST_R: (f32, f32) = (15.5, 21.5);
pub const DRIFT: (f32, f32) = (3.5, 7.0);
/// How big an icon is, tip to tip, in points, and how thick its strokes are (0.65 in the video, through its blur).
pub const SIZE: (f32, f32) = (4.4, 5.6);
pub const STROKE: f32 = 0.7;
/// The diameter of a lone dot, in points.
pub const DOT: f32 = 1.7;
/// How long an icon takes to come up, and how much of its life it holds before it fades, linearly, to nothing.
pub const COME: f32 = 0.10;
pub const HOLD: f32 = 0.45;
/// How strong an icon is at its fullest, least and most (the video's icons run from a dim tan to a near-white cream), and how much it twinkles.
pub const PEAK: (f32, f32) = (0.40, 0.95);
pub const TWINKLE: f32 = 0.10;
/// How long a new icon stays cream before it settles to the look's own tint.
pub const WARM: f32 = 0.50;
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
fn slots(seed: u64, t: f32, landed: bool) -> Vec<Slot> {
    let mut out = Vec::new();
    if landed {
        for (i, &(born, life)) in WAVE.iter().enumerate() {
            let jitter = 0.02 * (unit(seed, 90, i as u64, 0) - 0.5);
            out.push(Slot { born: born + jitter, life: life * (0.92 + 0.16 * unit(seed, 91, i as u64, 0)), order: i as i64, wave: true, id: i as u64 });
        }
    }
    let first = if landed { 0 } else { ((t - TRICKLE_LIFE.1 - TRICKLE_FROM) / TRICKLE_EVERY).floor() as i64 - 1 };
    let last = ((t - TRICKLE_FROM) / TRICKLE_EVERY).ceil() as i64 + 1;
    for k in first..=last {
        let id = (k as u64).wrapping_add(1000);
        let born = TRICKLE_FROM + TRICKLE_EVERY * k as f32 + 2.0 * TRICKLE_LOOSE * (unit(seed, 92, id, 0) - 0.5);
        out.push(Slot { born, life: between(TRICKLE_LIFE, unit(seed, 93, id, 0)), order: WAVE.len() as i64 + k, wave: false, id });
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
    for slot in slots(seed, t, landed) {
        let age = t - slot.born;
        if !(0.0..slot.life).contains(&age) || unit(seed, 95, slot.id, 0) >= flavour.density {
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
        let warm = if slot.wave { (1.0 - age / WARM).clamp(0.0, 1.0) } else { 0.0 };
        out.push(Twinkler { dx: radius * angle.cos(), dy: radius * angle.sin(), size: between(SIZE, draw(8)), alpha, turn, glyph, warm });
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
pub const RAY_PEAK: f32 = 0.85;
/// How far apart the dots of a ray are (3.1 points in the video, to within a tenth), how far from the middle of the handle the first one stands,
/// least and most, how many dots a ray has, least and most, and how wide a dot is.
pub const RAY_PITCH: f32 = 3.1;
pub const RAY_FROM: (f32, f32) = (14.0, 18.0);
pub const RAY_DOTS: (usize, usize) = (3, 3);
pub const RAY_DOT: f32 = 1.4;
/// The long rays (`Flavour::long_rays`): at the same pitch, from nearer the handle, with more dots. The video's rays in the windows of Starfall and Eureka
/// are rows of dashes that reach past the handle's flare to 25 points or so, which three dots at 14 points did not.
pub const LONG_FROM: (f32, f32) = (7.0, 10.0);
pub const LONG_DOTS: (usize, usize) = (7, 9);

/// Comet's eight faint rays, which in the video are rows of tiny dots (three, outer one brightest) at 45 degrees apart round the head that stand
/// out at the peaks of the head's glow and are all but gone between them: how many, how many dots, how far from the middle of the handle the first
/// dot stands, and how strong a ray is between the peaks and at one.
pub const COMET_RAYS: usize = 8;
pub const COMET_DOTS: usize = 3;
pub const COMET_FROM: f32 = 15.5;
pub const COMET_REST: f32 = 0.04;
pub const COMET_PEAK: f32 = 0.28;

/// Comet's dotted rays at `t` seconds of its clock: the glow's own clock (`arrival::breathe`) says how near a peak it is, and each ray twinkles a little
/// on its own.
pub fn comet_dots(seed: u64, t: f32) -> Vec<DottedRay> {
    let crest = ((arrival::breathe(t) - 0.90) / 0.20).clamp(0.0, 1.0);
    let lift = COMET_REST + (COMET_PEAK - COMET_REST) * crest * crest;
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
            let alpha = RAY_PEAK * smooth(age / RAY_COME) * (1.0 - smooth((age - RAY_HOLD) / (flavour.ray_life - RAY_HOLD)));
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
pub const SPECK_MOST: usize = 10;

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
            Some(Twinkler { dx: radius * angle.cos(), dy: radius * angle.sin(), size: DOT, alpha, turn: 0.0, glyph: Glyph::Dot, warm: 0.0 })
        })
        .collect()
}
