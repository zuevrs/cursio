//! The curves of a landing (`arrival`, `build64_effort_show_details`, s1 and s2), each pinned at its peak, its half time and its end to the numbers
//! that the post's video gives (`measure.tsv` in that task's run folder, quoted over each pin). A curve is a pure function of the seconds since the
//! handle came, so a pin here is the whole fact: nothing of a window is needed. (The icons and the dotted rays of a landing are pinned in `sparkles.rs`
//! of this folder: build73 took them out of `arrival` and replaced the old burst of ten with the video's own counts.)

use super::super::arrival::*;

/// The first time, in thousandths of a second from `from`, at which `f` is at or below `level`.
fn falls_to(from: f32, level: f32, f: impl Fn(f32) -> f32) -> f32 {
    (0..2000).map(|k| from + k as f32 / 1000.0).find(|&s| f(s) <= level).expect("the curve falls to the level")
}

#[test]
fn the_light_round_the_handle_swells_to_its_peak_and_is_back_to_what_it_keeps_by_the_end() {
    // measure.tsv, "bloom radius": 29 px at the landing, 43 px at 0.12 to 0.17 s, 33 to 35 px by 0.22 to 0.28 s, 28 px (the rest) from 0.40 s.
    assert_eq!(swell(-0.1), 0.0);
    assert_eq!(swell(0.0), 0.0);
    let peak = (0..1000).map(|k| (k as f32 / 1000.0, swell(k as f32 / 1000.0))).fold((0.0, 0.0), |best, now| if now.1 > best.1 { now } else { best });
    // MENDED for build64 (the profile of the light, `tools/prof.py`): the video's wings are widest at 0.2 s, not at 0.13 s.
    assert!((0.17..=0.23).contains(&peak.0) && peak.1 > 0.999, "the swell peaks at {peak:?}");
    let half = falls_to(SWELL_PEAK, 0.5, swell);
    assert!((0.31..=0.39).contains(&half), "the swell is half gone at {half} s");
    assert_eq!(swell(SWELL_END), 0.0);
    assert_eq!(swell(2.0), 0.0);
}

#[test]
fn the_ring_leaves_just_outside_the_handle_at_the_videos_pace_and_is_gone_when_it_says() {
    // measure.tsv, "ring": radius 37 px + 175 px/s from the middle of the handle (18.6 pt + 87.0 pt/s, measured over its whole life: the first
    // pins here, 17.8 + 92.6, came from the first half of it), a half width of 3 to 5 px (about 2 pt) and gone by 0.48 s. MENDED for build64: the
    // ring was drawn at 0.18 at the most and the lab's frames read it 1.6 times fainter than the video's (ring excess 27.8 against 43.8), so it
    // peaks at 0.27 and is about 0.21 at 0.3 s.
    assert!(ring(-0.01).is_none() && ring(RING_LIFE).is_none() && ring(4.0).is_none());
    let first = ring(0.0).expect("a ring at the landing");
    assert!((first.radius - RING_FIRST).abs() < 1e-4 && first.alpha == 0.0, "{first:?}");
    let mid = ring(0.3).expect("a ring at 0.3 s");
    assert!((mid.radius - (18.6 + 87.0 * 0.3)).abs() < 0.2, "radius at 0.3 s: {}", mid.radius);
    let peak = (0..500).map(|k| ring(k as f32 / 1000.0).map_or(0.0, |r| r.alpha)).fold(0.0_f32, f32::max);
    assert!((0.25..=0.29).contains(&peak), "the ring peaks at {peak}");
    // MENDED for build73 (t3): the video's ring is as clear as ever until 0.4 s and last seen at 0.42 s, so it is about 0.27 at 0.3 s (it was 0.21).
    assert!((0.24..=0.28).contains(&mid.alpha), "the ring is {} at 0.3 s", mid.alpha);
    let half = falls_to(0.12, peak / 2.0, |s| ring(s).map_or(0.0, |r| r.alpha));
    assert!((0.41..=0.46).contains(&half), "the ring is half as white at {half} s");
    let last = ring(RING_LIFE - 0.002).unwrap();
    assert!(last.alpha < 0.01 && last.radius > 59.0 && last.radius < 62.0, "{last:?}");
    // MENDED for build64: only while the ring lasts (it was 0 to 500 ms and the ring is gone at 480).
    // MENDED for build86 (e3), over its line: the ring is 1.5 points at its birth and 0.98 at its end (it was 2.0 and 1.3, which the window draws as 4 and 3
    // pixels on a Retina screen where the video's ring, by the one measure, is 1.44 points through its blur).
    for k in 0..480 {
        let now = ring(k as f32 / 1000.0).unwrap();
        assert!((0.95..=1.51).contains(&now.stroke), "{now:?}");
    }
}

#[test]
fn the_fill_gives_way_to_the_ground_in_the_time_it_says_and_comes_back_as_the_grid_folds() {
    // MENDED for build64: the video's fill is gone between two frames of the recording (33 ms apart), so it is 0.06 s here and not the 0.2 s that
    // the task guessed; the grid is swept in by 0.4 s. Leaving: the ground stays until half of the grid is gone and the fill is back with the last of it.
    assert_eq!(ground_in(-0.1), 0.0);
    assert_eq!(ground_in(0.0), 0.0);
    assert!((ground_in(FILL_FADE / 2.0) - 0.5).abs() < 1e-4);
    assert_eq!(ground_in(FILL_FADE), 1.0);
    assert_eq!(ground_out(1.0), 1.0);
    assert_eq!(ground_out(0.5), 1.0);
    assert!(ground_out(0.25) > 0.0 && ground_out(0.25) < 1.0);
    assert_eq!(ground_out(0.0), 0.0);
    let mut last = 0.0;
    for k in 0..=100 {
        let now = ground_out(k as f32 / 100.0);
        assert!(now >= last, "the ground only goes back as the grid folds: {k}");
        last = now;
    }
}
