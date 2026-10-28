//! The thin rays that stand round the handle of a show that has them (`build64_effort_show_details`, s1 and s6, from the post's video): Starfall's
//! landing throws a starburst of them that settles in half a second and then stays faint, twinkling, for as long as the show runs. They are
//! arithmetic of a seed and a time as the figures are, and the painter draws each as a thin tapered triangle from the handle's edge outwards.
//! Comet's eight faint rays are no triangles: in the video they are rows of tiny dots that stand out at the peaks of the head's glow
//! (`build73_effort_signatures`, t2), so they are `sparkles::comet_dots` and Comet has none of these.

use super::engine::unit;
use crate::vendors::effort_look::Show;
use std::f32::consts::TAU;

/// How many rays a kind has: none for the rest.
pub fn count(show: Show) -> usize {
    match show {
        Show::Starfall => 10,
        _ => 0,
    }
}

/// How long a landing's burst takes to settle to the faint rays, in seconds, and how long after the landing it begins: the video's rows of dashes are there
/// from about 0.1 s, and the first frames are the star alone (`build86_effort_like_the_video`, e7).
pub const SETTLE: f32 = 0.5;
pub const BURST_AFTER: f32 = 0.10;
/// How long a burst takes to come up.
pub const COME: f32 = 0.04;
/// How bright a ray is when it only stays, 0 to 1, and how much brighter it is at the top of a burst.
pub const FAINT: f32 = 0.05;
pub const BURST: f32 = 0.30;
/// How far a ray reaches from the handle's edge at rest, in points, the long ones and the short ones; a burst takes them half as far again.
/// The video's whole star is about 22 points across from its middle (its right ray, read at 0.05 s, is 197, 131, 78 and 39 in luminance at 18, 24,
/// 30 and 42 px from the middle over a card of 22), and ours stands on a handle of 24 points: the first strips had rays of 30 and 17 and a star
/// twice as wide as the video's.
pub const LONG: f32 = 9.0;
pub const SHORT: f32 = 5.0;
/// How wide a ray is where it leaves the handle, in points.
pub const WIDTH: f32 = 1.2;

/// One ray: where it points, how far it reaches from the handle's edge, how bright it is and how wide at its root.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub angle: f32,
    pub reach: f32,
    pub alpha: f32,
    pub width: f32,
}

fn smooth(x: f32) -> f32 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// How much of a landing's burst is left, `since` seconds after the handle landed: 0 before, up to 1 in `COME`, and down to 0 at `SETTLE`.
pub fn burst(since: f32) -> f32 {
    smooth(since / COME) * (1.0 - smooth((since - COME) / (SETTLE - COME)))
}

/// The rays of `show` at `t` seconds of its clock, for a `seed`; `since` is the seconds since a landing that was seen, where one is on.
pub fn rays(show: Show, seed: u64, t: f32, since: Option<f32>) -> Vec<Ray> {
    let n = count(show);
    let flare = if show == Show::Starfall { since.map_or(0.0, |since| burst(since - BURST_AFTER)) } else { 0.0 };
    (0..n)
        .map(|i| {
            let k = i as u64;
            let angle = TAU * (i as f32 + 0.35 * (unit(seed, 81, k, 0) - 0.5)) / n as f32 + 0.4;
            let long = i % 2 == 0;
            let own = 0.8 + 0.4 * unit(seed, 82, k, 0);
            let twinkle = 0.65 + 0.35 * (TAU * (t * (0.5 + 0.5 * unit(seed, 83, k, 0)) + unit(seed, 84, k, 0))).sin();
            Ray {
                angle,
                reach: (if long { LONG } else { SHORT }) * own * (1.0 + 0.5 * flare),
                alpha: (FAINT * twinkle + BURST * flare * (0.7 + 0.3 * unit(seed, 85, k, 0))).clamp(0.0, 1.0),
                width: WIDTH * (1.0 + 0.6 * flare),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_starfall_has_rays_and_has_its_count() {
        // MENDED for build73 (t2): Comet's eight faint rays are the video's rows of tiny dots now (`sparkles::comet_dots`), not tapered triangles.
        for show in Show::ALL {
            let expect = match show {
                Show::Starfall => 10,
                _ => 0,
            };
            assert_eq!(rays(show, 3, 1.0, Some(0.1)).len(), expect, "{show:?}");
        }
    }

    #[test]
    fn a_burst_comes_up_fast_settles_in_half_a_second_and_leaves_the_faint_rays() {
        assert_eq!(burst(0.0), 0.0);
        assert!((burst(COME) - 1.0).abs() < 1e-6, "the top is at the end of the rise");
        assert!(burst(0.25) > 0.3 && burst(0.25) < 0.7, "half gone near the middle: {}", burst(0.25));
        assert_eq!(burst(SETTLE), 0.0);
        assert_eq!(burst(3.0), 0.0);
        // MENDED for build86 (e7): the burst begins `BURST_AFTER` after the landing, so its top is at `BURST_AFTER + COME`.
        let at_top = rays(Show::Starfall, 3, BURST_AFTER + COME, Some(BURST_AFTER + COME));
        let settled = rays(Show::Starfall, 3, 1.5, Some(1.5));
        let (top, rest): (f32, f32) = (at_top.iter().map(|r| r.alpha).sum(), settled.iter().map(|r| r.alpha).sum());
        assert!(top > 2.0 * rest, "the burst is much brighter than the rays that stay: {top} against {rest}");
        assert!(settled.iter().all(|r| r.alpha > 0.0 && r.alpha <= FAINT + 1e-6), "they stay faint, never off and never over {FAINT}");
        let (long_top, long_rest) = (at_top.iter().map(|r| r.reach).fold(0.0, f32::max), settled.iter().map(|r| r.reach).fold(0.0, f32::max));
        assert!(long_top > 1.3 * long_rest, "a burst reaches further than the rest: {long_top} against {long_rest}");
    }

    #[test]
    fn the_burst_waits_for_the_star_alone_and_then_comes_in_a_twentieth_of_a_second() {
        let faint = |since: f32| rays(Show::Starfall, 3, since, Some(since)).iter().map(|r| r.alpha).fold(0.0, f32::max);
        assert!(faint(BURST_AFTER * 0.5) <= FAINT + 1e-6, "no burst at {} s: {}", BURST_AFTER * 0.5, faint(BURST_AFTER * 0.5));
        assert!(faint(BURST_AFTER + COME) > 2.0 * FAINT, "the burst is up at {} s", BURST_AFTER + COME);
        assert!(rays(Show::Starfall, 3, 0.0, None).iter().all(|r| r.alpha <= FAINT + 1e-6), "no landing, no burst");
    }

    #[test]
    fn a_ray_is_bounded_and_deterministic_at_every_moment() {
        for show in [Show::Starfall] {
            for k in 0..200 {
                let t = k as f32 * 0.071;
                let a = rays(show, 9, t, Some(t));
                assert_eq!(a, rays(show, 9, t, Some(t)), "{show:?} at {t} s");
                for ray in a {
                    assert!((0.0..=1.0).contains(&ray.alpha) && ray.reach > 0.0 && ray.reach < 60.0 && ray.width > 0.0 && ray.width < 3.0, "{show:?} at {t} s: {ray:?}");
                }
            }
        }
    }

    #[test]
    fn comet_has_no_tapered_rays_and_no_burst_of_its_own() {
        // MENDED for build73 (t2): the faint rays of Comet are dotted and are pinned in `tests/sparkles.rs`.
        assert!(rays(Show::Comet, 4, 0.04, Some(0.04)).is_empty());
        assert!(rays(Show::Comet, 4, 0.04, None).is_empty());
    }
}
