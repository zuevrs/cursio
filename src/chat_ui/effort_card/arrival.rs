//! What happens at the top stop as the handle comes to it and as it leaves, as arithmetic of the time since (`build41_effort_show_polish`, e4, and
//! `build64_effort_show_details`, which measured the post's video frame by frame and set every number below to what it shows: `measure.md` in
//! that task's run folder has the table, and `tests/landing.rs` pins each curve at its peak, its half time and its end).
//!
//! The landing, in the video's order: the handle goes white-hot at once and holds it a tenth of a second (`heat`), the light round it swells
//! while it cools and keeps a smaller glow (`swell`), the fill of the track fades and the dark well of the show takes its place (`ground_in`),
//! the grid is swept in from the handle to the other end of the track behind a soft front (`cover_in`), ONE thin ring leaves the handle and thins
//! as it goes (`ring`), and a burst of little sparkles twinkles out over about a second, after which one or two at a time keep
//! coming for as long as the show runs (`sparkles`). The same sweep, run backwards, takes the grid out as the handle leaves (`cover_out`) and the
//! fill returns as the last of it folds back (`ground_out`).
//!
//! Each curve is a pure function of the seconds since the handle came, so a test pins it and a frame at any moment draws it; none asks for a
//! frame of its own (the card asks while the show runs, and for `LONGEST` after an arrival at a stop below the top). Where motion is not wanted
//! (`widgets::moves` is false: reduced motion, a script that does not step time) or the window is not in front none of this is drawn: the grid
//! is simply there at the top stop and not elsewhere, as it was before.

use std::f32::consts::{PI, TAU};

/// How long the sweep that brings the grid in takes from the handle to the far end of the track, and the one that takes it out. The video's front
/// runs at a steady 550 points a second over the 264 of the track, which is 0.45 s, and its last cells are in by 0.40 s: the front of a sweep that
/// has less far to go takes the share of this that is left.
pub const SWEEP_IN: f32 = 0.46;
pub const SWEEP_OUT: f32 = 0.25;
/// The handle goes white-hot in `HEAT_RISE`, holds it until `HEAT_HOLD` and has cooled by `HEAT_END` (the video: flash at once, near white for 0.12 s,
/// cooled by 0.28 s, settled by 0.45 s, when the colour that stays is the look's own).
pub const HEAT_RISE: f32 = 0.02;
pub const HEAT_HOLD: f32 = 0.12;
pub const HEAT_END: f32 = 0.30;
/// The light round the handle swells to its most at `SWELL_PEAK` and is back to what it keeps by `SWELL_END`. The video's light OUTSIDE the
/// white-hot creature, read as a profile over the radius (`tools/prof.py` of the task's run folder), is small at the landing (8 over the card at
/// 38 px from the middle at 0.05 s), widest at 0.2 s (86 and 64 at 26 and 32 px, against 35 and 27 at rest) and at rest by 0.3 s; the first
/// strips had it widest at 0.13 s and showed a big peach disc from the first frame where the video has a small hot one.
pub const SWELL_PEAK: f32 = 0.20;
pub const SWELL_END: f32 = 0.45;
/// How long the fill takes to fade as the dark well of the show takes its place. The video's fill (a bar as bright as the look at its head) is
/// gone to the dim ground between two frames of the recording (-0.017 s and +0.017 s of the landing: 149 to 45 in luminance, 33 ms apart) and the
/// last brown of it 0.05 s later, so it is not a slow fade: the first lab strips (0.2 s, the task's guess) showed a bright slab the video has not.
pub const FILL_FADE: f32 = 0.06;
/// The ring: where it begins (its radius from the middle of the handle, a little outside the handle), how fast it spreads, how long it lasts, how
/// white it is at the most, and how thick it is at first. The video's ring, measured over its whole life, is 37 px from the middle of the handle at
/// its first frame and goes out at 175 px a second (87 points), with a half width of 3 to 5 px, is whitest at 0.15 s and is gone at 0.48 s.
pub const RING_FIRST: f32 = 18.6;
pub const RING_SPEED: f32 = 87.0;
pub const RING_LIFE: f32 = 0.48;
pub const RING_PEAK_AT: f32 = 0.15;
pub const RING_PEAK: f32 = 0.27;
pub const RING_STROKE: f32 = 2.0;
/// The burst: how many sparkles there are, and in how long after the landing they are all born. Each lives from a third of a second to four
/// fifths, so that a handful are alight at 0.2 s, fewer at 0.6 s and none after 0.95 s, as in the video (whose blobs, counted by a program, are
/// about twenty at 0.2 s because a star of it is several blobs: to the eye it is six to ten sparkles).
pub const BURST: usize = 10;
pub const BURST_SPREAD: f32 = 0.15;
/// The sparkles that go on after the burst: how many slots of them there are (one or two are alight at a time) and when the first begins.
pub const STREAM: usize = 3;
pub const STREAM_FROM: f32 = 0.25;
/// How far from the middle of the handle a sparkle is born, and how far further it drifts: the video's sit 15 to 25 points out.
pub const SPARK_FIRST: f32 = 15.0;
pub const SPARK_DRIFT: f32 = 12.0;
/// The longest of the effects of an arrival that are drawn from the time since it (the heat, the swell, the ring, the fade of the fill and the
/// burst): after this long they are no more and the card asks for no frame for them at a stop below the top.
pub const LONGEST: f32 = 1.0;

/// 0 below `from`, 1 above `to`, an even S between them.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The way of a front over its sweep, 0 to 1: nearly steady, and slowing a little as it covers the last of the track.
fn way(u: f32) -> f32 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powf(1.15)
}

/// The curve of the sweep out: slow at first and quick at the end, 0 to 1.
fn ease_in(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t
}

/// How much of the track the grid covers `since` seconds after the handle came to the top stop, when it had `from` of it (0 where it comes to a
/// bare track, more where it comes back while the grid is still going out): 0 nothing, 1 all of it. The way to all of it takes the time of the
/// whole sweep in times the share that is left to cover.
pub fn cover_in(from: f32, since: f32) -> f32 {
    let from = from.clamp(0.0, 1.0);
    let left = 1.0 - from;
    if left <= 0.0 {
        return 1.0;
    }
    from + left * way(since / (SWEEP_IN * left))
}

/// How much of the track the grid still covers `since` seconds after the handle left the top stop, when it had `from` of it: the way back to
/// nothing takes the time of the whole sweep out times the share that is left to uncover.
pub fn cover_out(from: f32, since: f32) -> f32 {
    let from = from.clamp(0.0, 1.0);
    if from <= 0.0 {
        return 0.0;
    }
    from * (1.0 - ease_in(since / (SWEEP_OUT * from)))
}

/// How white-hot the handle is, 0 to 1, `since` seconds after it came: full in `HEAT_RISE`, full until `HEAT_HOLD`, then cooled to nothing by
/// `HEAT_END` (the look's own colour is what is left). Before it came there is none.
pub fn heat(since: f32) -> f32 {
    if since <= 0.0 {
        return 0.0;
    }
    smooth(since / HEAT_RISE) * (1.0 - smooth((since - HEAT_HOLD) / (HEAT_END - HEAT_HOLD)))
}

/// How much wider and stronger than at rest the light round the handle is, 0 to 1: it swells to `SWELL_PEAK` and is back to what it keeps (the
/// smaller glow of a handle at rest at the top) by `SWELL_END`.
pub fn swell(since: f32) -> f32 {
    if since <= 0.0 || since >= SWELL_END {
        return 0.0;
    }
    if since < SWELL_PEAK { smooth(since / SWELL_PEAK) } else { 1.0 - smooth((since - SWELL_PEAK) / (SWELL_END - SWELL_PEAK)) }
}

/// How much of the track is the dark ground of the show and not the fill, 0 to 1, `since` seconds after the handle came: the fill fades and the
/// ground takes its place over `FILL_FADE`.
pub fn ground_in(since: f32) -> f32 {
    smooth(since / FILL_FADE)
}

/// The same while the grid folds back as the handle leaves, from how much of the track it still covers: the ground stays until half of the grid
/// is gone and the fill is back when all of it is.
pub fn ground_out(cover: f32) -> f32 {
    smooth(cover / 0.5)
}

/// How strong the light of the head is at the time `t` of the show, as a share of its rest: a breath of a tenth either way, eight times in ten
/// seconds.
pub fn breathe(t: f32) -> f32 {
    1.0 + 0.10 * (TAU * 0.8 * t).sin()
}

/// The ring: how far its edge is from the middle of the handle, how white it is and how thick, while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub radius: f32,
    pub alpha: f32,
    pub stroke: f32,
}

/// The ring `since` seconds after the handle came to the top stop: it leaves just outside the handle at a steady pace, comes up to `RING_PEAK` by
/// `RING_PEAK_AT` (quick at first), and thins away to nothing at `RING_LIFE`, slowly at first and quicker at the end as the video's does.
pub fn ring(since: f32) -> Option<Ring> {
    if !(0.0..RING_LIFE).contains(&since) {
        return None;
    }
    let comes = 1.0 - (1.0 - since / RING_PEAK_AT).clamp(0.0, 1.0).powi(2);
    let goes = 1.0 - ((since - RING_PEAK_AT) / (RING_LIFE - RING_PEAK_AT)).clamp(0.0, 1.0).powf(2.2);
    Some(Ring { radius: RING_FIRST + RING_SPEED * since, alpha: RING_PEAK * comes * goes, stroke: RING_STROKE * (1.0 - 0.35 * since / RING_LIFE) })
}

/// What a sparkle is drawn as: a plus, a star of eight points, or a cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glint {
    Plus,
    Star,
    Cross,
}

/// A sparkle: where it is from the middle of the handle in points, how big, how strong and what shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sparkle {
    pub dx: f32,
    pub dy: f32,
    pub size: f32,
    pub alpha: f32,
    pub kind: Glint,
}

/// A number from a seed and two words, evenly 0 to 1.
fn unit(seed: u64, a: u64, b: u64) -> f32 {
    let mut x = seed ^ a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(21);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// One sparkle `age` seconds after it was born, of a life of `life`: it drifts out from the handle on a slowing curve, comes up and goes down
/// again, and twinkles a little on the way. None before it is born and after it is gone.
fn glint(seed: u64, slot: u64, cycle: u64, age: f32, life: f32) -> Option<Sparkle> {
    if !(0.0..life).contains(&age) {
        return None;
    }
    let along = age / life;
    let angle = TAU * unit(seed, 82 + slot, cycle);
    let out = 1.0 - (1.0 - along) * (1.0 - along);
    let radius = SPARK_FIRST + SPARK_DRIFT * (0.5 + 0.5 * unit(seed, 83, slot * 31 + cycle)) * out;
    let lit = (PI * along).sin().powf(0.6);
    let twinkle = 0.78 + 0.22 * (TAU * (age * 5.0 + unit(seed, 84, slot * 31 + cycle))).sin();
    let kind = match (slot * 7 + cycle) % 3 {
        0 => Glint::Plus,
        1 => Glint::Star,
        _ => Glint::Cross,
    };
    let big = 4.0 + 2.0 * unit(seed, 85, slot * 31 + cycle);
    Some(Sparkle { dx: radius * angle.cos(), dy: radius * angle.sin(), size: big * (0.55 + 0.45 * lit), alpha: (0.85 * lit * twinkle).clamp(0.0, 1.0), kind })
}

/// The sparkles at the time `t` of the show for a pane's `seed` (so that two panes do not twinkle alike): the burst of `BURST` that a landing
/// throws, while `landed` (the handle came by a move that was seen), and the one or two at a time that go on after `STREAM_FROM`, each in a slot
/// that begins again as it ends. At most `BURST + STREAM` at any time, and none before the show began.
pub fn sparkles(seed: u64, t: f32, landed: bool) -> Vec<Sparkle> {
    let mut out = Vec::new();
    if t < 0.0 {
        return out;
    }
    if landed {
        for i in 0..BURST as u64 {
            let born = BURST_SPREAD * unit(seed, 80, i);
            out.extend(glint(seed, i, 0, t - born, 0.35 + 0.45 * unit(seed, 81, i)));
        }
    }
    for j in 0..STREAM as u64 {
        let period = 0.9 + 0.4 * unit(seed, 86, j);
        let phase = period * unit(seed, 87, j);
        let since = t - STREAM_FROM - phase;
        if since < 0.0 {
            continue;
        }
        let cycle = (since / period).floor();
        out.extend(glint(seed, 40 + j, cycle as u64, since - cycle * period, 0.8));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sweep_in_goes_from_what_is_covered_to_all_of_the_track_in_the_time_of_what_is_left_and_never_back() {
        for from in [0.0_f32, 0.4, 0.9] {
            let takes = SWEEP_IN * (1.0 - from);
            assert_eq!(cover_in(from, 0.0), from);
            assert_eq!(cover_in(from, takes), 1.0);
            assert_eq!(cover_in(from, 5.0), 1.0);
            assert_eq!(cover_in(from, -1.0), from);
            let mut last = from;
            for k in 0..=100 {
                let now = cover_in(from, k as f32 * takes / 100.0);
                assert!(now >= last - 1e-6, "from {from} at {k}");
                last = now;
            }
            assert!(cover_in(from, takes / 2.0) > from + (1.0 - from) / 2.0, "a front that slows at the end is further than the middle at the middle of the time");
        }
        assert_eq!(cover_in(1.0, 0.1), 1.0);
    }

    #[test]
    fn the_sweep_out_takes_what_is_covered_back_to_nothing_in_the_time_of_what_is_left() {
        for from in [1.0_f32, 0.5, 0.1] {
            assert_eq!(cover_out(from, 0.0), from);
            assert_eq!(cover_out(from, SWEEP_OUT * from), 0.0);
            assert_eq!(cover_out(from, 9.0), 0.0);
            let mut last = from;
            for k in 0..=50 {
                let now = cover_out(from, k as f32 * SWEEP_OUT * from / 50.0);
                assert!(now <= last + 1e-6, "from {from} at {k}");
                last = now;
            }
        }
        assert_eq!(cover_out(0.0, 0.1), 0.0);
    }

    #[test]
    fn nothing_of_the_arrival_that_is_drawn_from_the_time_since_it_outlasts_the_longest() {
        const { assert!(HEAT_END <= LONGEST && SWELL_END <= LONGEST && RING_LIFE <= LONGEST && FILL_FADE <= LONGEST && SWEEP_IN <= LONGEST) };
        for since in [LONGEST, LONGEST + 0.01, 3.0] {
            assert!(heat(since) == 0.0 && swell(since) == 0.0 && ring(since).is_none(), "at {since}");
            assert_eq!(ground_in(since), 1.0);
        }
        // The burst's last sparkle goes out before `LONGEST` too, so that a still frame after it is the stream's alone.
        for seed in [1_u64, 2, 99] {
            let burst_only = |t: f32| sparkles(seed, t, true).len() - sparkles(seed, t, false).len();
            assert_eq!(burst_only(LONGEST), 0, "seed {seed}: a burst sparkle is still alight at {LONGEST} s");
        }
    }
}
