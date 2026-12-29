//! The motion of the layers of a scene that a plugin gives: what a layer's table says it does (`plugin_proto::LayerMotion`, read from `[backgrounds.layers.motion]`), worked out as a
//! function of one number, the scene's clock in seconds, so that a layer is in the same place at the same second on every machine and a test can walk an hour of it in a blink.
//!
//! A table is a loop of `period` seconds over a few KEYS (`at` from 0 to 1, and the pose at that point of the loop); between two keys the pose goes by the table's easing, `linear`, `smooth`
//! (a curve with no slope at either key) or `steps` (jumps, `steps` of them between two keys, the last at the key). A loop that `alternate`s goes along the keys and back again in one period, a
//! loop that does not must end where it began (`plugin_host::backgrounds` says so when the plugin is turned on), so that neither has a seam. `phase` (0 to 1) says how far into the loop the layer is
//! at second 0, as a negative delay does in a stylesheet, so that two layers of one period are not in step.
//!
//! The pose is a shift of the layer's picture in shares of the picture's own width and height (so that it is the same for a picture of any size, and of any size on screen), how much of the picture
//! shows, and, since a scene may be made of PARTS, how far the picture is turned, grown and sheared about the table's pivot (`rotate` in degrees, `scale`, `skew` in degrees: what a flipper that strokes, a leaf that
//! sways about its stem and a ribbon that leans are made of). A layer is a picture and the window can place it, fade it and, for a part, turn it: which is what clouds that drift, stars that wink, water that goes
//! to and fro, a fish that crosses and a limb that moves are made of.
//! A layer that is not drawn at rest (`opacity = 0` in the manifest) is a picture that only a moving scene shows, such as the other phase of a pattern that breathes.
//!
//! WHEN A FRAME IS WANTED. A layer that glides by a share of a pixel between two frames needs no frame between them, so the window does not ask for thirty a second of a slow cloud: `wait` says
//! how long the scene may go before some layer's pose is a step that the eye can see away from this one (a pixel of the screen, three hundredths of the opacity), looked for among the frames of thirty
//! a second at the most, and, for the jumps of a table of `steps`, right to the second of the jump.

use crate::plugin_proto::{
    LayerMotion, MAX_MOTION_ALONG, MAX_MOTION_KEYS, MAX_MOTION_PERIOD, MAX_MOTION_REACH, MAX_MOTION_SCALE, MAX_MOTION_SKEW, MAX_MOTION_STEPS, MAX_MOTION_TURN, MAX_PIVOT_REACH, MIN_MOTION_PERIOD, MotionEase,
};

/// Where a layer is at one moment, from where it lies at rest: its picture shifted by `x` of its own width and `y` of its own height (to the right and down are positive), how much of it shows, 0 to 1,
/// and how far it is turned (`rotate`, degrees, clockwise where positive), grown (`scale`, 1 for its own size) and sheared (`skew`, degrees along its width) about the table's pivot. `scale_y` is how much more it
/// is grown down than across (1 for none), and `along` where the visible part of the lines of a layer that draws lines begins (`MotionKey::along`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub opacity: f32,
    pub rotate: f32,
    pub scale: f32,
    pub skew: f32,
    pub scale_y: f32,
    pub along: f32,
}

impl Pose {
    /// A layer at rest: where it lies, showing as much as its manifest says, neither turned nor grown nor sheared.
    pub fn at_rest(opacity: f32) -> Pose {
        Pose { x: 0.0, y: 0.0, opacity, rotate: 0.0, scale: 1.0, skew: 0.0, scale_y: 1.0, along: 0.0 }
    }

    /// Whether the pose turns, grows or shears the picture: a picture that is only shifted is placed as a rectangle, one that is not has to be drawn again (`chat_ui::scene_turn`).
    pub fn is_affine(&self) -> bool {
        self.rotate != 0.0 || self.scale != 1.0 || self.skew != 0.0 || self.scale_y != 1.0
    }
}

/// What one step of the picture on the screen is, for each part of a pose: a layer whose pose has moved by less than this on every part is drawn as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantum {
    /// A device pixel across and down, in shares of the picture's width and height.
    pub x: f32,
    pub y: f32,
    /// The degrees of a turn or a shear that move the farthest point of the picture by a device pixel, and the share of growth that does.
    pub angle: f32,
    pub scale: f32,
    /// The least change of the opacity that shows: three hundredths. A fade is a glow or a layer of dots whose own alpha is low, so a step of a hundredth was a frame for a change of a level or two of the
    /// screen's own 255, and the pulses of the scenes asked for twice and three times the frames that the eye could tell from the next.
    pub opacity: f32,
    /// How far the visible part of a line may go along it before it shows: a pixel of a line as long as the picture's far corner is from its near one, in lengths of the line.
    pub along: f32,
}

impl Quantum {
    /// The pixel's share of a picture that is `width` by `height` pixels on the screen (a picture that has no size is looked at as one pixel).
    pub fn of_picture(width: f32, height: f32) -> Quantum {
        let reach = width.hypot(height).max(1.0);
        Quantum { x: 1.0 / width.max(1.0), y: 1.0 / height.max(1.0), angle: (1.0 / reach).to_degrees(), scale: 1.0 / reach, opacity: 0.03, along: 1.0 / reach }
    }
}

/// The frames of a second that a moving scene is asked for at the most, and the longest it goes without asking while something of it still changes, in seconds.
pub const MOST_FRAMES: f32 = 30.0;
pub const LONGEST_WAIT: f32 = 4.0;

/// How far from the first key a loop's pose is, as the share `at` of the loop at `seconds` (0 to 1: an alternating loop goes there and back, so it is 0 at the start and the end, 1 half way).
fn progress(motion: &LayerMotion, seconds: f64) -> f64 {
    let loops = seconds / f64::from(motion.period.max(f32::MIN_POSITIVE)) + f64::from(motion.phase);
    let along = loops - loops.floor();
    if motion.alternate { 1.0 - (2.0 * along - 1.0).abs() } else { along }
}

/// The share of the way from one key to the next that the easing makes of `local` (0 to 1).
fn eased(ease: MotionEase, steps: u32, local: f64) -> f64 {
    match ease {
        MotionEase::Linear => local,
        MotionEase::Smooth => local * local * (3.0 - 2.0 * local),
        MotionEase::Steps => {
            let steps = f64::from(steps.max(1));
            if local >= 1.0 { 1.0 } else { (local * steps).floor() / steps }
        }
    }
}

impl LayerMotion {
    /// The pose of the layer at `seconds` of the scene's clock. `rest` is the opacity the layer has at rest, which a key that says none has too. A table with fewer than two keys is no motion: the layer
    /// stays at rest.
    pub fn pose(&self, seconds: f64, rest: f32) -> Pose {
        let keys = &self.keys;
        if keys.len() < 2 {
            return Pose::at_rest(rest);
        }
        let at = progress(self, seconds);
        let mut next = keys.iter().position(|key| f64::from(key.at) >= at).unwrap_or(keys.len() - 1).max(1);
        if next >= keys.len() {
            next = keys.len() - 1;
        }
        let (from, to) = (&keys[next - 1], &keys[next]);
        let span = f64::from(to.at - from.at);
        let local = if span > 0.0 { ((at - f64::from(from.at)) / span).clamp(0.0, 1.0) } else { 1.0 };
        let share = eased(self.ease, self.steps, local) as f32;
        let (from_opacity, to_opacity) = (from.opacity.unwrap_or(rest), to.opacity.unwrap_or(rest));
        let (from_scale, to_scale) = (from.scale.unwrap_or(1.0), to.scale.unwrap_or(1.0));
        let (from_down, to_down) = (from.scale_y.unwrap_or(1.0), to.scale_y.unwrap_or(1.0));
        Pose {
            x: from.x + (to.x - from.x) * share,
            y: from.y + (to.y - from.y) * share,
            opacity: (from_opacity + (to_opacity - from_opacity) * share).clamp(0.0, 1.0),
            rotate: from.rotate + (to.rotate - from.rotate) * share,
            scale: from_scale + (to_scale - from_scale) * share,
            skew: from.skew + (to.skew - from.skew) * share,
            scale_y: from_down + (to_down - from_down) * share,
            along: from.along + (to.along - from.along) * share,
        }
    }

    /// How far the keys take the picture from where it lies at rest, in shares of its width and of its height: the most of `x` and of `y` over the keys, by their size. Only the tests ask it.
    #[cfg(test)]
    pub fn reach(&self) -> (f32, f32) {
        self.keys.iter().fold((0.0, 0.0), |(x, y), key| (x.max(key.x.abs()), y.max(key.y.abs())))
    }

    /// What is wrong with the table, in words that follow "motion": nothing when it is one the window can work out and the limits of `plugin_proto` hold. `rest` is the opacity the layer has at rest,
    /// which a key that says none has too (a loop that does not alternate must end as it began, opacity as well).
    pub fn problem(&self, rest: f32) -> Option<String> {
        if !self.period.is_finite() || !(MIN_MOTION_PERIOD..=MAX_MOTION_PERIOD).contains(&self.period) {
            return Some(format!("has a period of {} seconds, which must be from {MIN_MOTION_PERIOD} to {MAX_MOTION_PERIOD}", self.period));
        }
        if !self.phase.is_finite() || !(0.0..=1.0).contains(&self.phase) {
            return Some(format!("has a phase of {}, which must be from 0 to 1", self.phase));
        }
        if self.keys.len() < 2 || self.keys.len() > MAX_MOTION_KEYS {
            return Some(format!("has {} keys (from 2 to {MAX_MOTION_KEYS} are allowed)", self.keys.len()));
        }
        if self.ease == MotionEase::Steps && !(1..=MAX_MOTION_STEPS).contains(&self.steps) {
            return Some(format!("eases by steps and says {} of them (from 1 to {MAX_MOTION_STEPS} are allowed)", self.steps));
        }
        let (first, last) = (self.keys[0], self.keys[self.keys.len() - 1]);
        if first.at != 0.0 || last.at != 1.0 {
            return Some("must have its first key at 0 and its last at 1".to_string());
        }
        let mut before = 0.0f32;
        for key in &self.keys {
            if !key.at.is_finite() || key.at < before || key.at > 1.0 {
                return Some("has keys that are not in the order of `at`, from 0 to 1".to_string());
            }
            before = key.at;
            if !key.x.is_finite() || !key.y.is_finite() || key.x.abs() > MAX_MOTION_REACH || key.y.abs() > MAX_MOTION_REACH {
                return Some(format!("has a key that takes the picture further than {MAX_MOTION_REACH} of its own size"));
            }
            if let Some(opacity) = key.opacity
                && (!opacity.is_finite() || !(0.0..=1.0).contains(&opacity))
            {
                return Some(format!("has an opacity of {opacity}, which must be from 0 to 1"));
            }
            if !key.rotate.is_finite() || key.rotate.abs() > MAX_MOTION_TURN {
                return Some(format!("has a turn of {} degrees, which must be from -{MAX_MOTION_TURN} to {MAX_MOTION_TURN}", key.rotate));
            }
            if let Some(scale) = key.scale
                && (!scale.is_finite() || !(0.0..=MAX_MOTION_SCALE).contains(&scale))
            {
                return Some(format!("has a scale of {scale}, which must be from 0 to {MAX_MOTION_SCALE}"));
            }
            if let Some(scale) = key.scale_y
                && (!scale.is_finite() || !(0.0..=MAX_MOTION_SCALE).contains(&scale))
            {
                return Some(format!("has a scale down of {scale}, which must be from 0 to {MAX_MOTION_SCALE}"));
            }
            if !key.along.is_finite() || key.along.abs() > MAX_MOTION_ALONG {
                return Some(format!("has a place along its lines of {}, which must be from -{MAX_MOTION_ALONG} to {MAX_MOTION_ALONG}", key.along));
            }
            if !key.skew.is_finite() || key.skew.abs() > MAX_MOTION_SKEW {
                return Some(format!("has a skew of {} degrees, which must be from -{MAX_MOTION_SKEW} to {MAX_MOTION_SKEW}", key.skew));
            }
        }
        if let Some([x, y]) = self.pivot
            && (!x.is_finite() || !y.is_finite() || x.abs() > MAX_PIVOT_REACH || y.abs() > MAX_PIVOT_REACH)
        {
            return Some(format!("has a pivot further than {MAX_PIVOT_REACH} of the canvas from its corner"));
        }
        let alike = |a: f32, b: f32| (a - b).abs() <= 1.0e-5;
        // A turn of a whole number of rounds ends where it began (a compass that goes round once), so two turns are alike where they differ by a multiple of 360 degrees.
        let turn_alike = |a: f32, b: f32| {
            let gap = (a - b).rem_euclid(360.0);
            gap <= 1.0e-3 || 360.0 - gap <= 1.0e-3
        };
        // `along` is not compared: the two ends of a loop of lines usually show nothing (a dot that has gone past its line's end and one that has not begun it), which is no seam, and where they do show something
        // the jump is the plugin's own, as it is in a stylesheet.
        let ends_as_it_began = alike(first.x, last.x)
            && alike(first.y, last.y)
            && alike(first.opacity.unwrap_or(rest), last.opacity.unwrap_or(rest))
            && turn_alike(first.rotate, last.rotate)
            && alike(first.scale.unwrap_or(1.0), last.scale.unwrap_or(1.0))
            && alike(first.scale_y.unwrap_or(1.0), last.scale_y.unwrap_or(1.0))
            && alike(first.skew, last.skew);
        if !self.alternate && !ends_as_it_began {
            return Some("does not end where it began: its last key must be as its first, or the loop must `alternate`".to_string());
        }
        None
    }

    /// Whether the table moves the layer at all: some key takes it somewhere else than the first key does, or shows another share of it.
    pub fn is_alive(&self, rest: f32) -> bool {
        let Some(first) = self.keys.first() else { return false };
        self.keys.len() >= 2
            && self.keys.iter().any(|key| {
                (key.x - first.x).abs() > f32::EPSILON
                    || (key.y - first.y).abs() > f32::EPSILON
                    || (key.opacity.unwrap_or(rest) - first.opacity.unwrap_or(rest)).abs() > f32::EPSILON
                    || (key.rotate - first.rotate).abs() > f32::EPSILON
                    || (key.scale.unwrap_or(1.0) - first.scale.unwrap_or(1.0)).abs() > f32::EPSILON
                    || (key.scale_y.unwrap_or(1.0) - first.scale_y.unwrap_or(1.0)).abs() > f32::EPSILON
                    || (key.skew - first.skew).abs() > f32::EPSILON
                    || (key.along - first.along).abs() > f32::EPSILON
            })
    }

    /// How many seconds of the scene's clock may go from `seconds` before this layer's pose is a step away that shows (`Quantum`): the first of the frames of thirty a second, and then of fewer,
    /// at which it has changed, and, where that is between two of them, the moment of the change (found to a thirtieth of the gap). None where it does not change within `LONGEST_WAIT`: the
    /// layer is at a still part of its loop, and the caller looks again after that long.
    pub fn wait(&self, seconds: f64, rest: f32, quantum: Quantum) -> Option<f32> {
        if !self.is_alive(rest) {
            return None;
        }
        let here = self.pose(seconds, rest);
        let shows = |gap: f64| {
            let there = self.pose(seconds + gap, rest);
            (there.x - here.x).abs() >= quantum.x
                || (there.y - here.y).abs() >= quantum.y
                || (there.opacity - here.opacity).abs() >= quantum.opacity
                || (there.rotate - here.rotate).abs() >= quantum.angle
                || (there.skew - here.skew).abs() >= quantum.angle
                || (there.scale - here.scale).abs() >= quantum.scale
                || (there.scale_y - here.scale_y).abs() >= quantum.scale
                || (there.along - here.along).abs() >= quantum.along
        };
        let first = 1.0 / f64::from(MOST_FRAMES);
        let mut before = 0.0;
        let mut gap = first;
        while gap <= f64::from(LONGEST_WAIT) {
            if shows(gap) {
                // Somewhere between `before` and `gap`: the jump of a table of steps is at one moment, and a frame at the next probe would show it late.
                let (mut low, mut high) = (before, gap);
                for _ in 0..5 {
                    let middle = (low + high) / 2.0;
                    if shows(middle) {
                        high = middle;
                    } else {
                        low = middle;
                    }
                }
                return Some(high.max(first) as f32);
            }
            before = gap;
            gap *= 1.6;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_proto::MotionKey;

    fn key(at: f32, x: f32, y: f32, opacity: Option<f32>) -> MotionKey {
        MotionKey { at, x, y, opacity, ..MotionKey::default() }
    }

    fn drift() -> LayerMotion {
        LayerMotion { period: 40.0, ease: MotionEase::Linear, steps: 0, alternate: true, phase: 0.0, keys: vec![key(0.0, 0.0, 0.0, None), key(1.0, 0.04, 0.0, None)], pivot: None }
    }

    #[test]
    fn an_alternating_loop_goes_there_and_back_in_one_period() {
        let motion = drift();
        assert_eq!(motion.pose(0.0, 1.0), Pose::at_rest(1.0));
        assert!((motion.pose(10.0, 1.0).x - 0.02).abs() < 1e-6);
        assert!((motion.pose(20.0, 1.0).x - 0.04).abs() < 1e-6);
        assert!((motion.pose(30.0, 1.0).x - 0.02).abs() < 1e-6);
        assert!(motion.pose(40.0, 1.0).x.abs() < 1e-6);
    }

    #[test]
    fn a_loop_that_does_not_alternate_comes_round_and_a_phase_is_a_head_start() {
        let mut motion = drift();
        motion.alternate = false;
        motion.keys = vec![key(0.0, 0.0, 0.0, None), key(0.5, 0.1, 0.0, None), key(1.0, 0.0, 0.0, None)];
        assert!((motion.pose(10.0, 1.0).x - 0.05).abs() < 1e-6);
        assert!((motion.pose(20.0, 1.0).x - 0.1).abs() < 1e-6);
        assert!(motion.pose(40.0, 1.0).x.abs() < 1e-6);
        motion.phase = 0.25;
        assert!((motion.pose(0.0, 1.0).x - 0.05).abs() < 1e-6, "a quarter of a loop in at second 0");
        assert!((motion.pose(-20.0, 1.0).x - 0.05).abs() < 1e-6, "a clock that is before the start is the loop as well");
    }

    #[test]
    fn a_pose_is_the_same_function_of_the_second_whatever_came_before() {
        let motion = drift();
        let a: Vec<Pose> = (0..200).map(|n| motion.pose(f64::from(n) * 0.37, 1.0)).collect();
        let b: Vec<Pose> = (0..200).rev().map(|n| motion.pose(f64::from(n) * 0.37, 1.0)).rev().collect();
        assert_eq!(a, b);
        assert_eq!(motion.pose(1.0e6 + 3.0, 1.0), motion.pose(1.0e6 + 3.0, 1.0));
    }

    #[test]
    fn steps_jump_at_their_moments_and_the_last_is_at_the_key() {
        let mut motion = drift();
        motion.ease = MotionEase::Steps;
        motion.steps = 4;
        motion.alternate = false;
        motion.keys = vec![key(0.0, 0.0, 0.0, None), key(1.0, 0.08, 0.0, None)];
        assert_eq!(motion.pose(0.0, 1.0).x, 0.0);
        assert_eq!(motion.pose(9.9, 1.0).x, 0.0);
        assert!((motion.pose(10.0, 1.0).x - 0.02).abs() < 1e-6);
        assert!((motion.pose(29.9, 1.0).x - 0.04).abs() < 1e-6);
        assert!((motion.pose(39.9, 1.0).x - 0.06).abs() < 1e-6);
    }

    #[test]
    fn smooth_has_no_slope_at_the_keys_and_opacity_without_a_key_is_the_rest() {
        let mut motion = drift();
        motion.ease = MotionEase::Smooth;
        motion.keys = vec![key(0.0, 0.0, 0.0, Some(0.5)), key(1.0, 0.0, 0.0, None)];
        assert!((motion.pose(0.0, 1.0).opacity - 0.5).abs() < 1e-6);
        assert!((motion.pose(20.0, 1.0).opacity - 1.0).abs() < 1e-6, "the key with no opacity shows what the layer shows at rest");
        let near = motion.pose(0.4, 1.0).opacity - 0.5;
        let middle = motion.pose(10.0, 1.0).opacity - 0.5;
        assert!(near < 0.0006 && middle > 0.2, "{near} {middle}");
        assert!(motion.pose(20.0, 0.0).opacity.abs() < 1e-6, "rest 0: a key without opacity is nothing");
    }

    #[test]
    fn a_table_with_one_key_or_none_is_no_motion() {
        let mut motion = drift();
        motion.keys.truncate(1);
        assert_eq!(motion.pose(5.0, 0.6), Pose::at_rest(0.6));
        assert!(!motion.is_alive(0.6));
        motion.keys.clear();
        assert_eq!(motion.pose(5.0, 0.6), Pose::at_rest(0.6));
        assert_eq!(motion.reach(), (0.0, 0.0));
    }

    #[test]
    fn a_table_is_refused_for_what_the_window_could_not_work_out_or_would_not_stand() {
        let good = drift();
        assert_eq!(good.problem(1.0), None);
        let said = |edit: &dyn Fn(&mut LayerMotion)| {
            let mut motion = drift();
            edit(&mut motion);
            motion.problem(1.0).expect("a fault")
        };
        assert!(said(&|m| m.period = 1.0).contains("period"), "a loop of a second is a flicker");
        assert!(said(&|m| m.period = 7200.0).contains("period"));
        assert!(said(&|m| m.period = f32::NAN).contains("period"));
        assert!(said(&|m| m.phase = 1.5).contains("phase"));
        assert!(said(&|m| m.keys.truncate(1)).contains("keys"));
        assert!(said(&|m| m.keys = (0..=MAX_MOTION_KEYS).map(|n| key(n as f32 / MAX_MOTION_KEYS as f32, 0.0, 0.0, None)).collect()).contains("keys"), "one more than the most");
        assert!(said(&|m| {
            m.ease = MotionEase::Steps;
            m.steps = 0;
        })
        .contains("steps"));
        assert!(said(&|m| m.keys[0].at = 0.1).contains("first key at 0"));
        assert!(said(&|m| m.keys[1].at = 0.9).contains("last at 1"));
        assert!(said(&|m| m.keys = vec![key(0.0, 0.0, 0.0, None), key(0.7, 0.0, 0.0, None), key(0.3, 0.0, 0.0, None), key(1.0, 0.0, 0.0, None)]).contains("order"));
        assert!(said(&|m| m.keys[1].x = 2.0).contains("further than"), "a share and a half of the picture is the most");
        assert!(said(&|m| m.keys[1].y = f32::INFINITY).contains("further than"));
        assert!(said(&|m| m.keys[1].opacity = Some(1.5)).contains("opacity"));
        // A loop that does not alternate must end as it began, or it jumps at its seam; one that alternates need not.
        assert!(said(&|m| m.alternate = false).contains("does not end where it began"));
        let mut round = drift();
        round.alternate = false;
        round.keys = vec![key(0.0, 0.0, 0.0, None), key(0.5, 0.05, 0.0, None), key(1.0, 0.0, 0.0, Some(1.0))];
        assert_eq!(round.problem(1.0), None, "a key with no opacity is the rest, which is the one the first key shows too");
        round.keys[2].opacity = Some(0.5);
        assert!(round.problem(1.0).is_some(), "but not where the last key shows another opacity than the first");
    }

    #[test]
    fn the_reach_is_the_furthest_key() {
        let mut motion = drift();
        motion.keys = vec![key(0.0, -0.03, 0.01, None), key(0.5, 0.05, -0.02, None), key(1.0, -0.03, 0.01, None)];
        assert_eq!(motion.reach(), (0.05, 0.02));
        assert!(motion.is_alive(1.0));
    }

    #[test]
    fn a_slow_drift_asks_for_few_frames_and_a_fast_one_for_thirty_a_second() {
        let quantum = Quantum::of_picture(1920.0, 1080.0);
        let slow = drift();
        let gap = slow.wait(3.0, 1.0, quantum).expect("a drift changes");
        assert!(gap > 0.2 && gap < 1.0, "0.04 of 1920 pixels in 20 seconds is 3.8 pixels a second, a frame for each pixel: {gap}");
        let mut fast = drift();
        fast.period = 4.0;
        let gap = fast.wait(0.3, 1.0, quantum).expect("a fast drift changes");
        assert!((gap - 1.0 / 30.0).abs() < 1e-4, "{gap}");
    }

    #[test]
    fn a_table_of_steps_asks_for_the_frame_of_the_jump_and_for_none_between() {
        let quantum = Quantum::of_picture(1920.0, 1080.0);
        let mut motion = drift();
        motion.ease = MotionEase::Steps;
        motion.steps = 4;
        motion.alternate = false;
        motion.keys = vec![key(0.0, 0.0, 0.0, None), key(1.0, 0.08, 0.0, None)];
        // The jump from the first step to the second is at 10 s: a second away from 9 s, and not a frame sooner.
        let gap = motion.wait(9.0, 1.0, quantum).expect("a jump comes");
        assert!((1.0..1.02).contains(&gap), "{gap}");
        let near = motion.wait(9.99, 1.0, quantum).expect("the jump is a hundredth of a second away");
        assert!((near - 1.0 / MOST_FRAMES).abs() < 1e-4, "no sooner than a frame of thirty a second: {near}");
        // Just after a jump the next is 10 s away, more than the longest wait: the caller looks again then.
        assert_eq!(motion.wait(10.01, 1.0, quantum), None);
    }

    #[test]
    fn a_layer_that_does_not_change_asks_for_nothing() {
        let quantum = Quantum::of_picture(1920.0, 1080.0);
        let mut still = drift();
        still.keys = vec![key(0.0, 0.0, 0.0, None), key(1.0, 0.0, 0.0, None)];
        assert_eq!(still.wait(1.0, 1.0, quantum), None);
        // A loop that rests for a long part of its period asks for nothing while it does.
        let mut crossing = drift();
        crossing.alternate = false;
        crossing.period = 600.0;
        crossing.keys = vec![key(0.0, 0.0, 0.0, Some(0.0)), key(0.9, 0.0, 0.0, Some(0.0)), key(0.95, 0.0, 0.0, Some(1.0)), key(1.0, 0.0, 0.0, Some(0.0))];
        assert_eq!(crossing.wait(10.0, 1.0, quantum), None);
        assert!(crossing.wait(542.0, 1.0, quantum).is_some());
    }
}

#[cfg(test)]
#[path = "plugin_scenes_turn_tests.rs"]
mod turn_tests;
