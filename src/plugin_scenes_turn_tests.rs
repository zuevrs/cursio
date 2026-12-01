//! The channels of a layer's table that a part needs, beyond a shift and a fade: a turn about a pivot (`rotate`), a growth (`scale`), a shear (`skew`), and a flip between poses by steps. Each is a pure function of the scene's
//! clock, and each is tried at its edges: a loop with one key, a number that is not one, a growth that is huge, a turn that is more than the table allows.

use super::*;
use crate::plugin_proto::MotionKey;

fn turning(rotate: f32, scale: Option<f32>, skew: f32) -> MotionKey {
    MotionKey { at: 1.0, rotate, scale, skew, ..MotionKey::default() }
}

fn table(keys: Vec<MotionKey>) -> LayerMotion {
    LayerMotion { period: 20.0, ease: MotionEase::Linear, steps: 0, alternate: true, phase: 0.0, keys, pivot: Some([0.5, 0.5]) }
}

fn said(edit: &dyn Fn(&mut LayerMotion)) -> String {
    let mut motion = table(vec![MotionKey::default(), turning(10.0, Some(1.5), 5.0)]);
    edit(&mut motion);
    motion.problem(1.0).expect("a fault")
}

#[test]
fn a_turn_a_growth_and_a_shear_go_between_their_keys_as_a_shift_does() {
    let motion = table(vec![MotionKey::default(), turning(90.0, Some(2.0), 20.0)]);
    let middle = motion.pose(5.0, 1.0);
    assert!((middle.rotate - 45.0).abs() < 1e-4 && (middle.scale - 1.5).abs() < 1e-5 && (middle.skew - 10.0).abs() < 1e-4, "{middle:?}");
    let far = motion.pose(10.0, 1.0);
    assert!((far.rotate - 90.0).abs() < 1e-4 && (far.scale - 2.0).abs() < 1e-5, "{far:?}");
    assert!(motion.pose(20.0, 1.0).rotate.abs() < 1e-4, "an alternating loop is back at the first key at the end of its period");
    assert_eq!(table(vec![MotionKey::default(), MotionKey { at: 1.0, ..MotionKey::default() }]).pose(7.0, 0.6), Pose::at_rest(0.6), "a table that says nothing of them leaves them at rest");
    assert!(!Pose::at_rest(1.0).is_affine() && Pose { rotate: 1.0, ..Pose::at_rest(1.0) }.is_affine() && Pose { scale: 0.0, ..Pose::at_rest(1.0) }.is_affine(), "a layer shrunk to nothing is a pose that is not at rest");
}

#[test]
fn a_key_that_says_no_scale_is_the_size_the_picture_has() {
    let motion = table(vec![MotionKey { scale: Some(2.0), ..MotionKey::default() }, MotionKey { at: 1.0, ..MotionKey::default() }]);
    assert!((motion.pose(0.0, 1.0).scale - 2.0).abs() < 1e-6);
    assert!((motion.pose(10.0, 1.0).scale - 1.0).abs() < 1e-6, "a key with no scale is 1, as a key with no opacity is the rest");
}

#[test]
fn a_flip_between_poses_by_steps_is_at_the_moment_of_the_key_and_one_pose_shows_at_a_time() {
    let flip = |first: f32, then: f32| LayerMotion {
        period: 8.0,
        ease: MotionEase::Steps,
        steps: 1,
        alternate: false,
        phase: 0.0,
        keys: vec![MotionKey { at: 0.0, opacity: Some(first), ..MotionKey::default() }, MotionKey { at: 0.5, opacity: Some(then), ..MotionKey::default() }, MotionKey { at: 1.0, opacity: Some(first), ..MotionKey::default() }],
        pivot: None,
    };
    let (a, b) = (flip(1.0, 0.0), flip(0.0, 1.0));
    for tenth in 0..80 {
        let second = f64::from(tenth) / 10.0;
        let (seen_a, seen_b) = (a.pose(second, 1.0).opacity, b.pose(second, 0.0).opacity);
        assert!((seen_a + seen_b - 1.0).abs() < 1e-6, "one of the two poses is whole and the other none at {second} s: {seen_a} {seen_b}");
        assert_eq!(seen_a == 1.0, second < 4.0, "the first pose goes at the key, 4 s, and no sooner: {second}");
    }
    assert_eq!(a.problem(1.0), None);
    assert_eq!(b.problem(0.0), None);
    // The jump is a frame of its own and the stretches between are none.
    let quantum = Quantum::of_picture(400.0, 300.0);
    assert!(a.wait(3.99, 1.0, quantum).is_some_and(|gap| gap < 0.1), "a frame is wanted right at the flip");
    assert_eq!(a.wait(4.01, 1.0, quantum), None, "and none while the pose holds");
}

#[test]
fn a_table_with_one_key_does_not_turn_whatever_it_says() {
    let mut motion = table(vec![turning(90.0, Some(3.0), 30.0)]);
    motion.keys[0].at = 0.0;
    assert_eq!(motion.pose(5.0, 0.7), Pose::at_rest(0.7));
    assert!(!motion.is_alive(0.7));
    assert!(motion.problem(0.7).is_some(), "and a manifest that says one key is refused");
}

#[test]
fn what_a_key_may_turn_grow_and_shear_by_is_held_and_a_number_that_is_not_one_is_refused() {
    assert_eq!(table(vec![MotionKey::default(), turning(720.0, Some(4.0), 60.0)]).problem(1.0), None, "the ends are allowed: two rounds, four times, sixty degrees");
    assert_eq!(table(vec![MotionKey::default(), turning(-720.0, Some(0.0), -60.0)]).problem(1.0), None, "and a layer may shrink to nothing");
    assert!(said(&|m| m.keys[1].rotate = 721.0).contains("turn"));
    assert!(said(&|m| m.keys[1].rotate = f32::NAN).contains("turn"));
    assert!(said(&|m| m.keys[1].rotate = f32::INFINITY).contains("turn"));
    assert!(said(&|m| m.keys[1].scale = Some(4.1)).contains("scale"));
    assert!(said(&|m| m.keys[1].scale = Some(1.0e30)).contains("scale"), "a growth that is huge");
    assert!(said(&|m| m.keys[1].scale = Some(-0.1)).contains("scale"));
    assert!(said(&|m| m.keys[1].scale = Some(f32::NAN)).contains("scale"));
    assert!(said(&|m| m.keys[1].skew = 60.5).contains("skew"));
    assert!(said(&|m| m.keys[1].skew = f32::NEG_INFINITY).contains("skew"));
    assert!(said(&|m| m.pivot = Some([f32::NAN, 0.5])).contains("pivot"));
    assert!(said(&|m| m.pivot = Some([0.5, 1.6])).contains("pivot"));
    assert!(said(&|m| m.period = 0.0).contains("period"), "a loop of no time");
    assert!(said(&|m| m.keys.truncate(1)).contains("keys"));
}

#[test]
fn a_loop_that_does_not_alternate_ends_as_it_began_in_every_channel_and_a_whole_round_does() {
    let round = |last: MotionKey| {
        let mut motion = table(vec![MotionKey::default(), MotionKey { at: 0.5, rotate: 100.0, ..MotionKey::default() }, last]);
        motion.alternate = false;
        motion
    };
    assert_eq!(round(MotionKey { at: 1.0, rotate: 360.0, ..MotionKey::default() }).problem(1.0), None, "a compass that goes round once ends where it began");
    assert_eq!(round(MotionKey { at: 1.0, rotate: -720.0, ..MotionKey::default() }).problem(1.0), None);
    assert!(round(MotionKey { at: 1.0, rotate: 180.0, ..MotionKey::default() }).problem(1.0).is_some_and(|text| text.contains("does not end")));
    assert!(round(MotionKey { at: 1.0, scale: Some(1.2), ..MotionKey::default() }).problem(1.0).is_some_and(|text| text.contains("does not end")));
    assert!(round(MotionKey { at: 1.0, skew: 3.0, ..MotionKey::default() }).problem(1.0).is_some_and(|text| text.contains("does not end")));
    assert_eq!(round(MotionKey { at: 1.0, ..MotionKey::default() }).problem(1.0), None);
}

#[test]
fn a_layer_that_only_turns_is_alive_and_one_whose_keys_agree_is_not() {
    assert!(table(vec![MotionKey::default(), turning(5.0, None, 0.0)]).is_alive(1.0));
    assert!(table(vec![MotionKey::default(), turning(0.0, Some(1.1), 0.0)]).is_alive(1.0));
    assert!(table(vec![MotionKey::default(), turning(0.0, None, 2.0)]).is_alive(1.0));
    assert!(!table(vec![MotionKey::default(), turning(0.0, Some(1.0), 0.0)]).is_alive(1.0), "a scale of 1 is no scale");
}

#[test]
fn a_slow_turn_asks_for_few_frames_and_a_fast_one_for_thirty() {
    // The sky of the braille stars turns three degrees in 140 seconds: at 2200 pixels across the corner, a pixel is a twentieth of a degree.
    let mut sky = table(vec![MotionKey::default(), MotionKey { at: 1.0, rotate: 3.0, ..MotionKey::default() }]);
    sky.period = 280.0;
    let quantum = Quantum::of_picture(1920.0, 1080.0);
    let gap = sky.wait(30.0, 1.0, quantum).expect("a turn changes");
    assert!(gap > 0.5 && gap < 4.0, "{gap}");
    let mut quick = sky.clone();
    quick.period = 4.0;
    assert!((quick.wait(0.3, 1.0, quantum).expect("a quick turn changes") - 1.0 / MOST_FRAMES).abs() < 1e-4);
}
