//! The table of springs (`design::springs`): the shape each preset has, what the knob does, a move that is turned half way, and a move where
//! motion is not wanted. No window is needed: a move is a function of time, so a test says where it is at any millisecond.

use super::springs::*;
use crate::widgets;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// Whether two places are one to a thousandth of a point: a step that is asked for no time at all gives back what it was given, up to what
/// adding and taking away a big target costs a float.
fn near<const N: usize>(a: [f32; N], b: [f32; N]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

/// How far past its end a spring goes, as a part of the move, by the formula: nothing at critical damping and above.
fn overshoot(spring: Spring) -> f32 {
    let ratio = spring.damping / (2.0 * spring.stiffness.sqrt());
    if ratio >= 1.0 { 0.0 } else { (-PI * ratio / (1.0 - ratio * ratio).sqrt()).exp() }
}

/// How long a move of 100 points from rest takes to be over.
fn run_of(spring: Spring, start: Instant) -> Duration {
    Glide::between(spring, [0.0], [100.0], start).run()
}

/// The most a move from 0 to 1 is seen to reach, read off GPUI's own step every millisecond for two seconds.
fn highest(spring: Spring) -> f32 {
    let start = Instant::now();
    let glide = Glide::between(spring, [0.0], [1.0], start);
    (0..2000).map(|ms| glide.at(after(start, ms))[0]).fold(0.0, f32::max)
}

#[test]
fn the_table_is_the_numbers_it_was_taken_from() {
    for (spring, stiffness, damping) in [(FOLLOW, 900.0, 54.0), (SETTLE, 280.0, 24.0), (SOFT, 260.0, 32.0), (POP, 520.0, 26.0), (FADE, 420.0, 36.0)] {
        assert_eq!((spring.stiffness, spring.damping), (stiffness, damping));
    }
}

#[test]
fn each_preset_runs_past_its_end_by_what_the_table_says() {
    // Settle 3.9 per cent, Pop 11.3, and the rest under one: by the formula, and by GPUI's own step, which is what a window draws.
    for (name, spring, table) in [("settle", SETTLE, 0.039), ("pop", POP, 0.113)] {
        assert!((overshoot(spring) - table).abs() < 0.0006, "{name}: the formula says {}", overshoot(spring));
        assert!((highest(spring) - 1.0 - table).abs() < 0.001, "{name}: GPUI's step goes {} past the end", highest(spring) - 1.0);
    }
    for (name, spring) in [("follow", FOLLOW), ("soft", SOFT), ("fade", FADE)] {
        assert!(overshoot(spring) < 0.01, "{name}: the formula says {}", overshoot(spring));
        assert!(highest(spring) - 1.0 < 0.01, "{name}: GPUI's step goes {} past the end", highest(spring) - 1.0);
    }
}

#[test]
fn quicker_by_s_runs_the_same_way_in_one_sth_of_the_time() {
    let start = Instant::now();
    for spring in [SETTLE, SOFT, POP] {
        let (slow, quick) = (Glide::between(spring, [0.0], [100.0], start), Glide::between(spring.quicker(2.0), [0.0], [100.0], start));
        for ms in [10, 40, 90, 150, 300] {
            let (a, b) = (slow.at(after(start, ms * 2))[0], quick.at(after(start, ms))[0]);
            assert!((a - b).abs() < 0.05, "at {ms} ms the quick one is at {b}, the slow one at {ms}x2 ms is at {a}");
        }
        assert!((overshoot(spring.quicker(2.0)) - overshoot(spring)).abs() < 1e-5, "its damping ratio is what it was");
        let ratio = run_of(spring, start).as_secs_f32() / run_of(spring.quicker(2.0), start).as_secs_f32();
        assert!((ratio - 2.0).abs() < 0.02, "every time of it is halved: {ratio}");
    }
}

#[test]
fn at_the_tables_speed_settle_peaks_at_135_ms_and_soft_is_over_in_about_a_quarter_of_a_second() {
    assert_eq!(SPEED, 2.0);
    let start = Instant::now();
    let glide = Glide::between(SETTLE, [0.0], [100.0], start);
    let peak = (0..400u64).max_by(|a, b| glide.at(after(start, *a))[0].total_cmp(&glide.at(after(start, *b))[0])).unwrap();
    assert!((133..=137).contains(&peak), "the lit square's small step past its end is at {peak} ms");
    // A hundred points, to a tenth of a point.
    let soft = run_of(SOFT, start).as_millis();
    assert!((250..=400).contains(&soft), "a hundred points on Soft take {soft} ms");
}

#[test]
fn a_move_turned_half_way_goes_on_from_where_it_is_at_the_speed_it_has() {
    let start = Instant::now();
    let mut glide = Glide::between(SOFT, [0.0, 0.0], [200.0, 80.0], start);
    let half = after(start, 60);
    let speed_of = |glide: &Glide<2>| glide.state(half).map(|state| state.velocity);
    let (place, speed) = (glide.at(half), speed_of(&glide));
    assert!(speed[0] > 100.0 && speed[1] > 40.0, "it is still going: {speed:?}");
    glide.retarget([0.0, 0.0], half);
    // At the very moment it turns nothing jumps: the place and the speed are what they were.
    assert!(near(glide.at(half), place), "{:?} against {place:?}", glide.at(half));
    assert!(near(speed_of(&glide), speed), "{:?} against {speed:?}", speed_of(&glide));
    // It does not stop dead and it does not begin from rest: it goes on a little the way it was going, and then comes back.
    let a_little_later = glide.at(after(start, 70));
    assert!(a_little_later[0] > place[0] && a_little_later[1] > place[1], "{place:?} then {a_little_later:?}");
    // A curve that began again from this place has no speed here, and so it is already on its way back.
    let restarted = Glide::between(SOFT, place, [0.0, 0.0], half);
    assert_eq!(speed_of(&restarted), [0.0, 0.0]);
    assert!(restarted.at(after(start, 70))[0] < place[0], "from rest it goes straight back");
    // And it ends where it was last sent.
    let end = after(start, 2000);
    assert!(glide.settled(end), "it is over");
    assert!(glide.at(end).iter().all(|n| n.abs() < 0.1), "{:?}", glide.at(end));
}

#[test]
fn where_a_move_is_does_not_depend_on_the_frames_that_were_drawn() {
    let start = Instant::now();
    let glide = Glide::between(SETTLE, [0.0], [300.0], start);
    let straight = glide.at(after(start, 250))[0];
    // The same move turned on every frame of 6, 16 and 33 ms toward a target that is a thousandth of a point off and back (a retarget that
    // lands on the same end changes nothing, so this is the way to cut the move into frames): the exact step puts it where it was.
    for frame in [6u64, 16, 33] {
        let (mut cut, mut ms) = (glide, frame);
        while ms < 250 {
            cut.retarget([if (ms / frame) % 2 == 0 { 300.001 } else { 300.0 }], after(start, ms));
            ms += frame;
        }
        cut.retarget([300.0], after(start, ms.min(250)));
        let at = cut.at(after(start, 250))[0];
        assert!((at - straight).abs() < 0.05, "frames of {frame} ms: {at} against {straight}");
    }
}

#[test]
fn a_move_is_over_when_its_numbers_are_at_the_end_and_have_stopped() {
    let start = Instant::now();
    let glide = Glide::between(SOFT, [0.0, 0.0], [120.0, 4.0], start);
    assert!(!glide.settled(start));
    assert!(!glide.settled(after(start, 100)));
    let run = glide.run();
    assert!(glide.settled(start + run + Duration::from_millis(1)), "after `run` it is over");
    assert_eq!(Glide::resting(SOFT, [5.0, 6.0], start).run(), Duration::ZERO, "a thing at rest has no run");
    assert!(Glide::resting(SOFT, [5.0, 6.0], start).settled(start));
}

#[test]
fn a_move_that_is_over_is_drawn_at_its_end_whole_and_not_where_the_spring_is_a_tenth_short() {
    let start = Instant::now();
    let glide = Glide::between(SETTLE, [0.0], [46.0], start);
    let over = start + glide.run() + Duration::from_millis(1);
    assert!(glide.settled(over));
    assert_eq!(glide.drawn(over), [46.0], "the end itself, as soon as it is over");
    assert_eq!(glide.drawn(after(start, 5_000)), [46.0], "and long after");
}

#[test]
fn a_target_that_is_the_same_changes_nothing_and_a_time_before_the_beginning_is_the_beginning() {
    let start = Instant::now();
    let mut glide = Glide::between(SETTLE, [0.0], [50.0], start + Duration::from_millis(100));
    let before = glide;
    glide.retarget([50.0], after(start, 140));
    assert_eq!(glide, before, "the same end is not a turn");
    assert!(near(glide.at(start), [0.0]), "before it began it is where it began");
}

#[test]
fn where_motion_is_not_wanted_a_move_is_at_its_end_at_once_and_asks_for_no_frame() {
    let start = Instant::now();
    let glide = Glide::between(SOFT, [0.0, 10.0], [200.0, 90.0], start);
    let mid = after(start, 50);
    assert_ne!(glide.at(mid), glide.target(), "it is on its way at 50 ms");
    // Whether this process has motion is a flag that a window test turns for a moment, so the half that needs it is asked only when it is on.
    if widgets::moves() {
        assert_eq!(glide.drawn(mid), glide.at(mid), "with motion a window draws where it is");
    }
    assert_eq!(widgets::still(|| glide.drawn(mid)), glide.target(), "kept still it is at its end");
    assert!(!widgets::still(|| glide.wants_frame(mid)), "and asks for nothing");
}

#[test]
fn a_unit_ease_begins_at_0_ends_at_1_and_is_most_of_the_way_in_half_the_time() {
    for (name, spring) in [("soft", SOFT), ("fade", FADE)] {
        assert_eq!(spring.ease(0.0), 0.0, "{name}");
        assert_eq!(spring.ease(1.0), 1.0, "{name}");
        assert!(spring.ease(0.5) > 0.8, "{name}: {}", spring.ease(0.5));
        assert!((0..=100).all(|step| spring.ease(step as f32 / 100.0) <= 1.01), "{name}: it does not run past the end by more than a hair");
    }
    let soft: Vec<f32> = (0..=100).map(|step| SOFT.ease(step as f32 / 100.0)).collect();
    assert!(soft.windows(2).all(|pair| pair[0] <= pair[1]), "Soft never goes back");
    assert!((200..=400).contains(&SOFT.ease_run().as_millis()), "Soft: {:?}", SOFT.ease_run());
    assert!((110..=260).contains(&FADE.ease_run().as_millis()), "Fade: {:?}", FADE.ease_run());
}

#[test]
fn natural_is_a_little_slower_than_soft_and_swings_a_hair_past_its_end() {
    let swing = highest(NATURAL) - 1.0;
    assert!(swing > 0.0 && swing < 0.05, "a slight swing past its end, a part of a twentieth of the move: {swing}");
    assert!((overshoot(NATURAL) - swing).abs() < 0.002, "and it is the one the formula says: {}", overshoot(NATURAL));
    assert!(highest(SOFT) - 1.0 < 0.01, "Soft has none");
    assert!(NATURAL.ease_run() > SOFT.ease_run(), "and it takes longer than Soft: {:?} against {:?}", NATURAL.ease_run(), SOFT.ease_run());
}

#[test]
fn the_style_of_the_window_says_the_spring_the_way_and_whether_the_panes_move() {
    use crate::config::AnimationStyle;
    assert_eq!(style(), AnimationStyle::Snappy, "a window that was told nothing moves the way things always did");
    let snappy = |done: f32| done * 2.0;
    assert_eq!((pane(), way(0.25, snappy), chrome_moves()), (SOFT, 0.5, widgets::moves()));
    set_style(AnimationStyle::Natural);
    assert_eq!(pane(), NATURAL);
    assert_eq!(way(0.25, snappy), NATURAL.ease(0.25), "Natural's own way, whatever the other curve says");
    assert_eq!((way(0.0, snappy), way(1.0, snappy)), (0.0, 1.0), "it begins at the beginning and ends at the end");
    assert_eq!(chrome_moves(), widgets::moves());
    set_style(AnimationStyle::Off);
    assert!(!chrome_moves(), "Off moves nothing, where motion is wanted too");
    assert_eq!(pane(), SOFT, "and what is asked of the spring then is the quiet one");
    set_style(AnimationStyle::Snappy);
    assert_eq!(style(), AnimationStyle::Snappy);
}
