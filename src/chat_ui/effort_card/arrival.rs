//! What happens at the top stop as the handle comes to it and as it leaves, as arithmetic of the time since (`build41_effort_show_polish`, e4): the
//! show's grid is brought in by a SWEEP that runs from the handle's end of the track to the other, a burst of light flares at the handle, one
//! thin ring spreads from it and fades, and a few sparks fly off. Each is a pure function of the seconds since the handle came, so a test pins
//! it and a frame at any moment draws it; none asks for a frame of its own (the card asks while `LONGEST` has not passed, and not after).
//!
//! The same sweep, run backwards, takes the grid out as the handle leaves. Where motion is not wanted (`widgets::moves` is false: reduced motion,
//! a script that does not step time) or the window is not in front none of this is drawn: the grid is simply there at the top stop and not
//! elsewhere, as it was before.

use std::f32::consts::PI;

/// How long the sweep that brings the grid in takes, and the one that takes it out (the longer way it has to go, the longer it takes).
pub const SWEEP_IN: f32 = 0.45;
pub const SWEEP_OUT: f32 = 0.30;
/// How long the burst of light, the ring and the sparks last.
pub const FLASH: f32 = 0.50;
pub const RING: f32 = 0.70;
pub const SPARKS: f32 = 0.60;
/// The longest of the effects of an arrival: after this long nothing of it is drawn and the card asks for no frame for it.
pub const LONGEST: f32 = RING;
/// How many sparks fly off.
pub const SPARK_COUNT: usize = 10;

/// The curve of the sweep in: quick at first and slowing as it covers the last of the track, 0 to 1.
fn ease_out(t: f32) -> f32 {
    let left = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left * left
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
    from + left * ease_out(since / (SWEEP_IN * left))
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

/// The burst of light at the handle, as a share of the most it gives: it rises in a few hundredths of a second and falls away over `FLASH`.
pub fn flash(since: f32) -> f32 {
    if !(0.0..FLASH).contains(&since) {
        return 0.0;
    }
    let rise = 1.0 - (-since / 0.03).exp();
    let fall = (-since / 0.14).exp();
    // The product of the two peaks at 0.568, a twentieth of a second in; it is scaled to 1 there and closed down to nothing at `FLASH`.
    (rise * fall / 0.568).min(1.0) * (1.0 - since / FLASH).sqrt()
}

/// The ring: how far its edge is from the handle's edge in points and how strong it is, while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub reach: f32,
    pub alpha: f32,
}

/// The ring `since` seconds after the handle came to the top stop: it leaves the handle's edge at a quick pace that slows, and thins as it goes.
pub fn ring(since: f32) -> Option<Ring> {
    if !(0.0..RING).contains(&since) {
        return None;
    }
    let along = since / RING;
    Some(Ring { reach: 56.0 * ease_out(along), alpha: (1.0 - along).powi(2) })
}

/// A spark: where it is from the middle of the handle in points, how big and how strong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub dx: f32,
    pub dy: f32,
    pub size: f32,
    pub alpha: f32,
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

/// The sparks `since` seconds after the handle came, for a pane's `seed` (so that two panes do not throw alike): each leaves the handle in a
/// direction of its own on the track's side, at a pace of its own that falls away, and fades. Before the handle came and after `SPARKS` there
/// are none.
pub fn sparks(seed: u64, since: f32) -> Vec<Spark> {
    if !(0.0..SPARKS).contains(&since) {
        return Vec::new();
    }
    let fade = (1.0 - since / SPARKS).powi(2);
    (0..SPARK_COUNT as u64)
        .map(|i| {
            // Mostly to the left, where the track is, and up and down a little: from 100 to 260 degrees.
            let angle = (100.0 + 160.0 * unit(seed, 70, i)) * PI / 180.0;
            let pace = 46.0 + 70.0 * unit(seed, 71, i);
            let slow = 0.22;
            let gone = pace * slow * (1.0 - (-since / slow).exp());
            Spark { dx: gone * angle.cos(), dy: gone * angle.sin(), size: 1.5 + 1.2 * unit(seed, 72, i), alpha: fade * (0.55 + 0.45 * unit(seed, 73, i)) }
        })
        .collect()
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
            assert!(cover_in(from, takes / 2.0) > from + (1.0 - from) / 2.0, "an ease-out is further than the middle at the middle of the time");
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
    fn the_burst_rises_at_once_peaks_near_one_and_is_gone_when_it_says() {
        assert_eq!(flash(-0.1), 0.0);
        assert_eq!(flash(0.0), 0.0);
        assert!(flash(0.02) > 0.0);
        let peak = (0..500).map(|k| flash(k as f32 / 1000.0)).fold(0.0_f32, f32::max);
        assert!((0.8..=1.0).contains(&peak), "the burst peaks at {peak}");
        assert_eq!(flash(FLASH), 0.0);
        assert_eq!(flash(3.0), 0.0);
        let mut worst = 0.0_f32;
        for k in 1..600 {
            worst = worst.max((flash(k as f32 / 1200.0) - flash((k - 1) as f32 / 1200.0)).abs());
        }
        assert!(worst < 0.06, "the burst steps by {worst} in a 1200th of a second");
    }

    #[test]
    fn the_ring_spreads_and_thins_and_is_gone_when_it_says() {
        assert!(ring(-0.01).is_none() && ring(RING).is_none() && ring(4.0).is_none());
        let (mut reach, mut alpha) = (-1.0_f32, 2.0_f32);
        for k in 0..70 {
            let now = ring(k as f32 / 100.0).expect("a ring while it lasts");
            assert!(now.reach >= reach && now.alpha <= alpha, "at {k}");
            (reach, alpha) = (now.reach, now.alpha);
        }
        assert_eq!(ring(0.0).map(|r| r.reach), Some(0.0));
        assert!(reach > 40.0 && alpha < 0.05);
    }

    #[test]
    fn the_sparks_are_the_same_for_a_seed_bounded_in_number_and_in_reach_and_gone_when_they_say() {
        assert!(sparks(3, -0.1).is_empty() && sparks(3, SPARKS).is_empty() && sparks(3, 5.0).is_empty());
        for since in [0.0_f32, 0.05, 0.2, 0.4, 0.59] {
            let a = sparks(3, since);
            assert_eq!(a, sparks(3, since));
            assert_eq!(a.len(), SPARK_COUNT);
            for spark in &a {
                assert!(spark.dx.hypot(spark.dy) <= 46.0 + 70.0, "{spark:?} is too far");
                assert!((0.0..=1.0).contains(&spark.alpha) && spark.size >= 1.0 && spark.size <= 3.0, "{spark:?}");
                assert!(spark.dx <= 0.01, "a spark flies to the track's side and not out of the handle's other: {spark:?}");
            }
        }
        assert_ne!(sparks(3, 0.2), sparks(4, 0.2), "two panes do not throw alike");
        assert!(sparks(3, 0.0).iter().all(|spark| spark.dx == 0.0 && spark.dy == 0.0), "they start at the handle");
    }

    #[test]
    fn nothing_of_the_arrival_outlasts_the_longest() {
        const { assert!(FLASH <= LONGEST && RING <= LONGEST && SPARKS <= LONGEST && SWEEP_IN <= LONGEST) };
        for since in [LONGEST, LONGEST + 0.01, 3.0] {
            assert!(flash(since) == 0.0 && ring(since).is_none() && sparks(1, since).is_empty(), "at {since}");
        }
    }
}
