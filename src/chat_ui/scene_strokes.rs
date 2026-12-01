//! The lines that a layer of a scene draws (`plugin_proto::LayerStrokes`, the pack `scenes_originals_1to1`): which part of each line shows at one moment, and where it lies in the room. One layer holds many lines
//! (a pen's dots that go along the line they draw, a beam that runs along a ridge, a trail behind a comet) that share one loop and one table of motion; each line is `phase` of the loop ahead, and the table's
//! `along` says where along the line the visible part BEGINS, as `stroke-dashoffset` of a stylesheet moves a dash. This file is the geometry and nothing else, so that it is held to its edges without a window:
//! points in, the polylines to stroke out, and a number that is not a number is a line that is not drawn, never a panic.
//!
//! THE VISIBLE PART of a line is the stretch from `from` to `to` of its length (0 to 1 is the whole line), clipped to the line: a window that has gone past either end shows what is left of it and, past both,
//! nothing. A window of nothing is a DOT, round and as wide as the line, at the place `along` says.

use super::MIN_ALPHA;
use crate::plugin_proto::{LayerMotion, LayerStrokes};
use crate::plugin_scenes::motion::Pose;
use crate::plugin_scenes::nest::Affine;

/// A window of less than this much of a line is a dot: a pen's tip, which a stylesheet draws as a dash of a ten-thousandth with a round cap.
pub const DOT: f32 = 1.0e-3;

/// One line as the window paints it: its points in the room (points from the room's corner), how much of the colour shows, and whether it is a dot (its one point is its centre).
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<[f32; 2]>,
    pub alpha: f32,
    pub dot: bool,
}

/// The points that are numbers, as pairs, with the lengths of the line up to each: a point that is not a number is a point that is not there.
fn measured(points: &[[f32; 2]]) -> (Vec<[f32; 2]>, Vec<f32>) {
    let kept: Vec<[f32; 2]> = points.iter().copied().filter(|at| at[0].is_finite() && at[1].is_finite()).collect();
    let mut along = Vec::with_capacity(kept.len());
    let mut total = 0.0f32;
    for (number, at) in kept.iter().enumerate() {
        if number > 0 {
            let before = kept[number - 1];
            let step = (at[0] - before[0]).hypot(at[1] - before[1]);
            total += if step.is_finite() { step } else { 0.0 };
        }
        along.push(total);
    }
    (kept, along)
}

/// Where the point at `distance` along the line is, where `along` holds the length up to each point.
fn at_distance(kept: &[[f32; 2]], along: &[f32], distance: f32) -> [f32; 2] {
    if kept.len() < 2 {
        return kept.first().copied().unwrap_or([0.0, 0.0]);
    }
    // The first point that lies at or past the distance: the point is on the stretch that ends there.
    let next = along.partition_point(|reached| *reached < distance).clamp(1, kept.len() - 1);
    let (from, to) = (kept[next - 1], kept[next]);
    let span = along[next] - along[next - 1];
    let share = if span > 0.0 { ((distance - along[next - 1]) / span).clamp(0.0, 1.0) } else { 0.0 };
    [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share]
}

/// The place that is `share` of the way along the line (0 to 1; outside it, none). None for a line with no point that is a number. A line that has no length is its one place.
pub fn point_at(points: &[[f32; 2]], share: f32) -> Option<[f32; 2]> {
    if !(0.0..=1.0).contains(&share) {
        return None;
    }
    let (kept, along) = measured(points);
    let total = *along.last()?;
    if total <= 0.0 {
        return kept.first().copied();
    }
    Some(at_distance(&kept, &along, share * total))
}

/// The part of the line from `from` to `to` of its length, clipped to the line: the points the stretch starts at, goes through and ends at. Empty where the window is not a number, lies past either end of the line
/// or is turned round, and where the line has no point that is a number; a line that has no length gives its one point twice, and a window of nothing gives the place twice (a dot, for the caller to draw).
pub fn part_of(points: &[[f32; 2]], from: f32, to: f32) -> Vec<[f32; 2]> {
    if from.is_nan() || to.is_nan() {
        return Vec::new();
    }
    let (first, last) = (from.max(0.0), to.min(1.0));
    if first > last {
        return Vec::new();
    }
    let (kept, along) = measured(points);
    let Some(&total) = along.last() else { return Vec::new() };
    if total <= 0.0 {
        return vec![kept[0], kept[0]];
    }
    let (begin, end) = (first * total, last * total);
    let mut out = vec![at_distance(&kept, &along, begin)];
    for (at, reached) in kept.iter().zip(&along) {
        if *reached > begin && *reached < end {
            out.push(*at);
        }
    }
    out.push(at_distance(&kept, &along, end));
    out
}

/// The most places in a loop that the frame-asking looks at for one layer: lines that stand at more places than this share the last of them.
pub const MOST_PHASES: usize = 64;

/// The places in a layer's loop that its lines stand at (each line's `phase`, to a thousandth, each once, from the least): where the window has to look to know when a line next moves.
pub fn phases_of(strokes: &LayerStrokes) -> Vec<f32> {
    let mut phases: Vec<f32> = strokes.lines.iter().map(|line| line.phase).filter(|phase| phase.is_finite()).map(|phase| (phase * 1000.0).round() / 1000.0).collect();
    phases.sort_by(f32::total_cmp);
    phases.dedup();
    phases.truncate(MOST_PHASES);
    phases
}

/// What every line of a layer shows at the second `seconds` of the scene's clock, in the room: `motion` is the layer's table (none: the lines are at rest, whole), `rest` the layer's opacity at rest, `carried` how
/// much of it the layers that carry it leave, `map` takes a point of the canvas, in heights (`x` of the canvas's width is `aspect` of them across), to the room, and `aspect` is the canvas's shape. Each line is
/// `phase` of the loop ahead of the layer's own place in it. A line that shows nothing (the window is past its ends, or the opacity is nothing) is left out.
pub fn lines_of(strokes: &LayerStrokes, motion: Option<&LayerMotion>, rest: f32, seconds: f64, carried: f32, map: Affine, aspect: f32) -> Vec<Stroke> {
    if !map.is_finite() || !aspect.is_finite() || aspect <= 0.0 || !seconds.is_finite() {
        return Vec::new();
    }
    let window = if strokes.window.is_finite() { strokes.window.clamp(0.0, 2.0) } else { 0.0 };
    let period = motion.map_or(1.0, |motion| f64::from(motion.period));
    let carried = if carried.is_finite() { carried.clamp(0.0, 1.0) } else { 0.0 };
    let mut out = Vec::with_capacity(strokes.lines.len());
    for line in &strokes.lines {
        let pose = match motion {
            Some(motion) => {
                // A phase that is not a number puts the line nowhere in the loop, so the line is not drawn.
                let own = seconds + f64::from(line.phase) * period;
                if !own.is_finite() {
                    continue;
                }
                motion.pose(own, rest)
            }
            None => Pose { along: strokes.at_rest, ..Pose::at_rest(rest) },
        };
        let alpha = carried * pose.opacity * if line.opacity.is_finite() { line.opacity.clamp(0.0, 1.0) } else { 0.0 };
        // A line whose strength is not a number is not drawn either.
        if alpha.is_nan() || alpha < MIN_ALPHA {
            continue;
        }
        let canvas: Vec<[f32; 2]> = line.points.as_chunks::<2>().0.iter().map(|at| [at[0] * aspect, at[1]]).collect();
        let shown: Vec<[f32; 2]> = if window < DOT {
            match point_at(&canvas, pose.along) {
                Some(at) => vec![at],
                None => continue,
            }
        } else {
            part_of(&canvas, pose.along, pose.along + window)
        };
        let points: Vec<[f32; 2]> = shown.into_iter().map(|at| map.apply(at)).filter(|at| at[0].is_finite() && at[1].is_finite()).collect();
        // A stroke that has no length is no stroke: a window that has just reached the start of its line, or has just left the end of it.
        if points.is_empty() || (window >= DOT && points.windows(2).all(|pair| pair[0] == pair[1])) {
            continue;
        }
        out.push(Stroke { points, alpha, dot: window < DOT });
    }
    out
}

#[cfg(test)]
#[path = "scene_strokes_tests.rs"]
mod tests;
