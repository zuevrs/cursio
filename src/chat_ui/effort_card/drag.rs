//! The handle's own motion, as curves of time and speed (`build64_effort_show_details`, s4 and s5): the trail it leaves when it is carried fast, the
//! speed lines behind it, how it is held (smaller under the hand, back with a small overshoot) and how it breathes at rest. Nothing here knows a
//! window or a clock: a speed or a time goes in and a number comes out, so that each curve is pinned by a test, and the painter (`paint`) only
//! draws what these say.
//!
//! The numbers are the post's video measured frame by frame (`measure.md`): in a drag of 1,167 pixels a second (580 points) the handle is smeared
//! over about 13 ms of its way, and the lines trail about 40 points behind it at that speed.

use std::f32::consts::TAU;
use std::time::Duration;

/// How long after the last move the card still asks for frames: the trail and the lines fade, the held handle comes back, the name finishes
/// coming in. (`rhythm` asks while the handle moves, the hand is on it, or it moved this long ago.)
pub const AFTER_MOVE: Duration = Duration::from_millis(500);

/// A speed under this (points a second) leaves no trail: a key's glide of a stop is about 500 and a drag is faster, a handle that drifts is not.
pub const TRAIL_FROM: f32 = 90.0;
/// The speed at which the trail is as strong as it gets.
pub const TRAIL_FULL: f32 = 600.0;
/// How far behind the handle the last copy is, in seconds of its way (the video's smear is about 13 ms), and how many copies there are.
pub const TRAIL_SECONDS: f32 = 0.013;
pub const COPIES: usize = 3;
/// The farthest a copy lies behind the handle, in points, so that a fast flick is not a streak across the card.
pub const TRAIL_REACH: f32 = 22.0;
/// How long the speed that is drawn from lasts after the handle has stopped (seconds, the time an exponential takes to fall to a third): the
/// trail does not vanish in a frame, it thins out in about a third of a second.
pub const SPEED_MEMORY: f32 = 0.12;

/// How strongly the trail shows at `speed` (points a second, either way): 0 up to `TRAIL_FROM`, 1 from `TRAIL_FULL`, and an even curve between.
pub fn trail_strength(speed: f32) -> f32 {
    let u = ((speed.abs() - TRAIL_FROM) / (TRAIL_FULL - TRAIL_FROM)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// One ghost of the handle behind it: how far back it lies along the way (points, a positive number: the sign of the speed is the painter's) and
/// how much of its light it keeps, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    pub back: f32,
    pub alpha: f32,
}

/// The copies for a handle that moves at `speed` points a second: each further back and fainter than the one before, none when it is slow.
pub fn trail(speed: f32) -> [Ghost; COPIES] {
    let strength = trail_strength(speed);
    let total = (speed.abs() * TRAIL_SECONDS).min(TRAIL_REACH);
    std::array::from_fn(|i| {
        let share = (i + 1) as f32 / COPIES as f32;
        Ghost { back: total * share, alpha: 0.38 * strength * (1.0 - 0.7 * share) }
    })
}

/// One speed line: how far above (negative) or below the handle's middle it runs, where it starts behind the handle, how long it is and how
/// much light it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Streak {
    pub dy: f32,
    pub from: f32,
    pub length: f32,
    pub alpha: f32,
}

/// The lines behind a handle that moves at `speed` points a second: three, the middle one the longest, each as long as the speed makes it.
pub fn streaks(speed: f32) -> [Streak; 3] {
    let strength = trail_strength(speed);
    let long = (speed.abs() * 0.065).min(40.0);
    [(-6.5_f32, 0.62_f32, 0.55_f32), (0.0, 1.0, 0.85), (6.5, 0.74, 0.45)].map(|(dy, length, alpha)| Streak { dy, from: 13.0, length: long * length, alpha: alpha * 0.5 * strength })
}

/// The speed that the trail is drawn from, `dt` seconds after the last frame: the speed of the move just made if it is the faster, else what was
/// remembered, thinning out as `SPEED_MEMORY` says. The sign of the faster one is kept.
pub fn remembered(before: f32, instant: f32, dt: f32) -> f32 {
    if instant.abs() >= before.abs() { instant } else { before * (-dt.max(0.0) / SPEED_MEMORY).exp() }
}

/// How much smaller than at rest the handle is while the hand holds it (6%), and how it comes back: `HELD_FOR` seconds to go down, then, on
/// the hand letting go, up past its size (an overshoot of 3%) and down to it in `SETTLES`.
pub const PRESSED: f32 = 0.94;
pub const HELD_FOR: f32 = 0.09;
pub const SETTLES: f32 = 0.34;

/// The handle's size, 1 at rest, `held` seconds after it was pressed (none: it is not), and `let_go` seconds after the hand let go of it (none:
/// it did not lately). A press takes it down to `PRESSED` over `HELD_FOR` and a letting go brings it back past 1 (by 3%) and settles on 1.
pub fn press_scale(held: Option<f32>, let_go: Option<f32>) -> f32 {
    if let Some(held) = held {
        let u = (held / HELD_FOR).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - u) * (1.0 - u);
        return 1.0 - (1.0 - PRESSED) * eased;
    }
    let Some(after) = let_go.filter(|&after| after < SETTLES) else { return 1.0 };
    // A spring from the pressed size to 1 that is not fully damped: it goes past 1 by half of the way it came (3% of 6%) a tenth of a second
    // later, dips a little under 1 and is brought to rest exactly at the end of `SETTLES` by a fade, so that no step is left at the end.
    let (zeta, natural) = (0.2155_f32, 26.8_f32);
    let swing = natural * (1.0 - zeta * zeta).sqrt();
    let spring = (-zeta * natural * after).exp() * ((swing * after).cos() + zeta * natural / swing * (swing * after).sin());
    let u = ((after - 0.7 * SETTLES) / (0.3 * SETTLES)).clamp(0.0, 1.0);
    let fade = 1.0 - u * u * (3.0 - 2.0 * u);
    1.0 - (1.0 - PRESSED) * spring * fade
}

/// How much the handle breathes at rest at the top stop, as a share of its size: 3% either way, once in 1.25 s (0.8 Hz, the head glow's pace).
pub fn breath_scale(t: f32) -> f32 {
    1.0 + 0.03 * (TAU * 0.8 * t).sin()
}

/// How strong the halo of a held handle is, 0 to 1: it comes in over `HELD_FOR` after the press and is gone `SETTLES` after the letting go.
pub fn halo(held: Option<f32>, let_go: Option<f32>) -> f32 {
    match (held, let_go) {
        (Some(held), _) => (held / HELD_FOR).clamp(0.0, 1.0),
        (None, Some(after)) => (1.0 - after / SETTLES).clamp(0.0, 1.0),
        (None, None) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_handle_leaves_no_trail_and_a_fast_one_the_most_it_can() {
        for speed in [0.0, 30.0, TRAIL_FROM, -TRAIL_FROM] {
            assert_eq!(trail_strength(speed), 0.0, "{speed} points a second");
            assert!(trail(speed).iter().all(|c| c.alpha == 0.0));
            assert!(streaks(speed).iter().all(|s| s.alpha == 0.0));
        }
        assert_eq!(trail_strength(TRAIL_FULL), 1.0);
        assert_eq!(trail_strength(-3.0 * TRAIL_FULL), 1.0, "either way");
        let mut last = 0.0;
        for speed in (0..800).step_by(20) {
            let now = trail_strength(speed as f32);
            assert!(now >= last, "the trail never gets weaker as the speed grows: {speed}");
            last = now;
        }
    }

    #[test]
    fn the_trail_is_about_thirteen_milliseconds_of_the_way_and_each_copy_is_further_and_fainter() {
        // The video: a drag of 580 points a second smears the handle over 7.5 points, which is 13 ms of its way.
        let copies = trail(580.0);
        let last = copies[COPIES - 1];
        assert!((last.back - 580.0 * TRAIL_SECONDS).abs() < 1e-3, "the last copy lies {} points behind", last.back);
        assert!((7.0..=8.0).contains(&last.back), "7.5 points at the video's speed: {}", last.back);
        for pair in copies.windows(2) {
            assert!(pair[1].back > pair[0].back && pair[1].alpha < pair[0].alpha, "{pair:?}");
        }
        assert!(copies.iter().all(|c| (0.0..=0.4).contains(&c.alpha)), "a copy is never as strong as the handle");
        assert!(trail(100_000.0)[COPIES - 1].back <= TRAIL_REACH, "a flick is no streak across the card");
    }

    #[test]
    fn the_speed_lines_are_three_and_as_long_as_the_speed_and_never_longer_than_forty_points() {
        let lines = streaks(580.0);
        assert!(lines[1].length > lines[0].length && lines[1].length > lines[2].length, "the middle line is the longest");
        assert!((30.0..=40.0).contains(&lines[1].length), "about 37 points at the video's speed: {}", lines[1].length);
        assert!(streaks(100_000.0).iter().all(|line| line.length <= 40.0 && (0.0..=0.5).contains(&line.alpha)));
    }

    #[test]
    fn the_speed_that_is_drawn_from_thins_out_after_a_stop_and_keeps_its_way() {
        assert_eq!(remembered(0.0, 500.0, 0.016), 500.0);
        assert_eq!(remembered(-500.0, -800.0, 0.016), -800.0, "a faster move replaces it, with its sign");
        let mut speed: f32 = 500.0;
        let mut elapsed = 0.0;
        while speed.abs() > TRAIL_FROM {
            speed = remembered(speed, 0.0, 0.016);
            elapsed += 0.016;
            assert!(elapsed < 0.5, "the trail is gone well before the half second after a move that the card keeps asking frames for");
        }
        assert!(elapsed > 0.1, "and it does not vanish in a frame: {elapsed}");
        assert!(remembered(-500.0, 0.0, 0.1) < 0.0, "the way is kept");
    }

    #[test]
    fn a_press_takes_the_handle_six_percent_smaller_and_a_letting_go_brings_it_back_with_a_small_overshoot() {
        assert_eq!(press_scale(None, None), 1.0);
        assert_eq!(press_scale(Some(0.0), None), 1.0, "at the press nothing has moved yet");
        assert!((press_scale(Some(HELD_FOR), None) - PRESSED).abs() < 1e-5);
        assert!((press_scale(Some(5.0), None) - PRESSED).abs() < 1e-5, "held, it stays that small");
        let mut peak = 0.0_f32;
        let mut low = f32::MAX;
        for step in 0..=40 {
            let scale = press_scale(None, Some(SETTLES * step as f32 / 40.0));
            peak = peak.max(scale);
            low = low.min(scale);
        }
        assert!((1.02..=1.04).contains(&peak), "it goes past its size by about 3%: {peak}");
        assert!(low >= PRESSED - 0.01, "and never smaller than it was held: {low}");
        assert!((press_scale(None, Some(0.0)) - PRESSED).abs() < 0.01, "it comes back from the pressed size");
        assert!((press_scale(None, Some(SETTLES)) - 1.0).abs() < 1e-5, "and is on its size when the settling is over");
        assert_eq!(press_scale(None, Some(2.0)), 1.0);
    }

    #[test]
    fn the_handle_breathes_three_percent_either_way_at_the_pace_of_the_head_glow() {
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        let mut crossings = 0;
        let mut before = breath_scale(0.37 * 0.01) - 1.0;
        // MENDED for build64: the samples fall a little off the whole hundredths, where a crossing is (a breath of 1.25 s crosses its middle at
        // every 0.625 s, and a sample AT the crossing is exactly 1.0 in f32, so the one sign it has is lost and the test counted half of them).
        for step in 1..=1000 {
            let now = breath_scale((step as f32 + 0.37) * 0.01);
            least = least.min(now);
            most = most.max(now);
            let sign = now - 1.0;
            if sign * before < 0.0 {
                crossings += 1;
            }
            before = sign;
        }
        assert!((1.029..=1.0301).contains(&most) && (0.9699..=0.971).contains(&least), "{least} {most}");
        assert!((15..=17).contains(&crossings), "eight breaths in ten seconds make 16 crossings of the middle: {crossings}");
    }

    #[test]
    fn the_halo_of_a_held_handle_comes_in_with_the_press_and_goes_after_the_letting_go() {
        assert_eq!(halo(None, None), 0.0);
        assert_eq!(halo(Some(0.0), None), 0.0);
        assert_eq!(halo(Some(HELD_FOR), None), 1.0);
        assert_eq!(halo(None, Some(0.0)), 1.0, "it goes from where it was");
        assert!(halo(None, Some(SETTLES / 2.0)) > 0.4 && halo(None, Some(SETTLES / 2.0)) < 0.6);
        assert_eq!(halo(None, Some(SETTLES)), 0.0);
    }
}
