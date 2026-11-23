//! Where the curtain, the creature and its eyes stand on one frame of the launch reveal: closed lines in the window's points. No window and no clock here; a pose and a size give the lines.

use super::timeline::Pose;
use crate::pebble;

/// How tall the creature stands at rest, as a share of the window's shorter side, and the least and the most that is in points (Rex Beta's: 26 per cent, between 96 and 200).
const SHARE: f32 = 0.26;
const LEAST: f32 = 96.0;
const MOST: f32 = 200.0;
/// How far past the farthest corner of the window the opening is grown: 8 per cent.
const MARGIN: f32 = 1.08;

/// The lines of one frame, each a closed outline (x to the right, y down, the window's top left corner at 0, 0). A fill by the rule of odd and even takes the room that lies inside an odd number of them.
pub(super) struct Scene {
    /// The curtain: the window's rectangle and, once the creature opens, the creature's outline inside it, so that the creature is a hole through which the window shows. The eyes are not cut out of the
    /// hole: they are only in its ink, and that has gone before the hole is much bigger.
    pub curtain: Vec<Vec<(f32, f32)>>,
    /// The creature's own ink: its outline with the eyes cut out of it.
    pub ink: Vec<Vec<(f32, f32)>>,
}

/// How many points of the window one point of the pebble's canvas is, at the creature's size at rest.
fn unit(width: f32, height: f32) -> f32 {
    (SHARE * width.min(height)).clamp(LEAST, MOST) / pebble::HEIGHT
}

/// How many times the creature must grow from its size at rest for what it opens to hold the whole window: the biggest circle in it is made to reach past the farthest corner.
pub(super) fn reach(width: f32, height: f32) -> f32 {
    let far = (width / 2.0).hypot(height / 2.0);
    (MARGIN * far / (pebble::inner_radius() * unit(width, height))).max(1.0)
}

/// Where a point of the pebble's canvas (y up) stands on the window: squeezed, grown and turned about the pebble's middle, which is put in the middle of the window.
fn place(point: (f32, f32), pose: &Pose, unit: f32, middle: (f32, f32)) -> (f32, f32) {
    let (x, y) = (point.0 - pebble::MIDDLE.0, pebble::MIDDLE.1 - point.1);
    let (x, y) = (x * unit * pose.scale * (1.0 + pose.squeeze), y * unit * pose.scale * (1.0 - pose.squeeze));
    let (sin, cos) = pose.tilt.to_radians().sin_cos();
    (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos)
}

/// The lines of the frame of a window `width` by `height` at `pose`.
pub(super) fn scene(width: f32, height: f32, pose: &Pose) -> Scene {
    let (unit, middle) = (unit(width, height), (width / 2.0, height / 2.0));
    let put = |line: Vec<(f32, f32)>| -> Vec<(f32, f32)> { line.into_iter().map(|point| place(point, pose, unit, middle)).collect() };
    let body = put(pebble::outline());
    let mut curtain = vec![vec![(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]];
    if pose.open > 0.0 {
        curtain.push(body.clone());
    }
    let mut ink = vec![body];
    ink.extend(pebble::MARK_EYES.iter().map(|eye| put(pebble::pill(*eye, pose.eyes))));
    Scene { curtain, ink }
}
