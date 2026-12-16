//! The ring chart of the report: the geometry of its pieces (read by a test and by the pointer's hit test), and the element that draws it.
//!
//! The pieces are the slices of the shape on a ring that is the whole window (`Shape::spans`, which keeps a speck as wide as a person can aim at and a gap between neighbours), with what is
//! left of the window after them as neutral pieces: the room that is free, and at the end of the window the reserve that the agent keeps for compacting. Everything is a fraction of a turn from twelve
//! o'clock, clockwise, and every number is bounded, so that a count an agent got wrong draws a whole ring and not a broken one.

use crate::chat::parts::figures::{Shape, Span};
use crate::progress_ring::TURN;
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Window, point};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The narrowest piece that a pointer or a finger can aim at, as a fraction of a turn (about 4 degrees), and the gap between pieces.
pub(super) const MIN_TURN: f32 = 0.011;
pub(super) const GAP_TURN: f32 = 0.004;

/// What is left of the window as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rest {
    /// Where the free room begins and how long it is, as fractions of a turn.
    pub free: (f32, f32),
    /// Where the reserve of the agent begins and how long it is: none where the agent keeps none.
    pub reserve: Option<(f32, f32)>,
}

/// The geometry of the ring for a shape: the spans of its slices and what is left after them.
pub(super) fn pieces_of(shape: &Shape) -> (Vec<Span>, Rest) {
    let spans = shape.spans(1.0, MIN_TURN, GAP_TURN);
    let begin = spans.last().map_or(0.0, |last| (last.x + last.w + GAP_TURN).min(1.0));
    let room = (1.0 - begin).max(0.0);
    let denominator = shape.denominator();
    let reserve = match shape.buffer {
        Some(buffer) if denominator > 0 && room > 0.0 => {
            let share = (buffer as f64 / denominator as f64) as f32;
            // The reserve is the end of the window, and never more than what is left after what is used.
            let length = share.clamp(0.0, room);
            (length > 0.0).then(|| (1.0 - length, length))
        }
        _ => None,
    };
    let free_to = reserve.map_or(1.0, |(from, _)| (from - GAP_TURN).max(begin));
    (spans, Rest { free: (begin, (free_to - begin).max(0.0)), reserve })
}

/// Which piece of a ring a point is on, if any: `centre` and the two radii (`inner`, `outer`) say where the ring is, `spans` where each piece stands. A point in a gap belongs to the nearer piece, so
/// that moving the pointer along the ring does not flicker through nothing, and a point in the hole or outside the ring is on none.
pub(super) fn part_at(at: (f32, f32), centre: (f32, f32), inner: f32, outer: f32, spans: &[Span]) -> Option<String> {
    let (dx, dy) = (at.0 - centre.0, at.1 - centre.1);
    let distance = (dx * dx + dy * dy).sqrt();
    if !distance.is_finite() || distance < inner || distance > outer || spans.is_empty() {
        return None;
    }
    // From twelve o'clock, clockwise: the screen's y grows downward, so a positive angle is clockwise.
    let turn = ((dy.atan2(dx) + FRAC_PI_2) / TAU).rem_euclid(1.0);
    let half = GAP_TURN / 2.0;
    // The room that is free after the last piece is on no piece.
    spans.iter().find(|span| turn >= span.x - half && turn <= span.x + span.w + half).map(|span| span.id.clone())
}

/// The points of a line about `centre` at `radius` from `from` to `to`, as fractions of a turn from twelve o'clock and clockwise.
pub(super) fn arc_between(centre: (f32, f32), radius: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0));
    if !(to > from) || !(radius > 0.0) {
        return Vec::new();
    }
    let pieces = (((to - from) * TURN as f32).ceil() as usize).max(1);
    (0..=pieces)
        .map(|step| {
            let angle = -FRAC_PI_2 + TAU * (from + (to - from) * step as f32 / pieces as f32);
            (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
        })
        .collect()
}

/// One line of `points` in `colour`.
fn stroke(window: &mut Window, points: Vec<(f32, f32)>, width: f32, colour: Hsla) {
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(Pixels::from(width));
    for (ix, (x, y)) in points.iter().enumerate() {
        let at = point(Pixels::from(*x), Pixels::from(*y));
        if ix == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// What the ring is drawn with: a colour for each slice (`faded` says which are let fall back while one is pointed at) and for what is left.
pub(super) struct Inks {
    pub slices: Vec<(String, Hsla)>,
    pub free: Hsla,
    pub reserve: Hsla,
    /// The piece that is pointed at: all others are drawn at `FADED` of their colour.
    pub pointed: Option<String>,
}

/// How much of its colour a piece keeps while another is pointed at.
pub(super) const FADED: f32 = 0.3;

/// Draws the ring in `bounds`: `thickness` wide, the pieces of `spans` in their inks and the room after them.
pub(super) fn paint(bounds: Bounds<Pixels>, thickness: f32, spans: &[Span], rest: Rest, inks: &Inks, window: &mut Window) {
    let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
    let centre = (f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0, f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0);
    let radius = (side - thickness) / 2.0;
    if !(radius > 0.0) {
        return;
    }
    let lit = |id: &str| inks.pointed.as_deref().is_none_or(|pointed| pointed == id);
    if rest.free.1 > 0.0 {
        stroke(window, arc_between(centre, radius, rest.free.0, rest.free.0 + rest.free.1), thickness, inks.free);
    }
    if let Some((from, length)) = rest.reserve {
        stroke(window, arc_between(centre, radius, from, from + length), thickness, inks.reserve);
    }
    for span in spans {
        let Some((_, ink)) = inks.slices.iter().find(|(id, _)| *id == span.id) else { continue };
        let ink = if lit(&span.id) { *ink } else { ink.opacity(FADED) };
        stroke(window, arc_between(centre, radius, span.x, span.x + span.w), thickness, ink);
    }
}

#[cfg(test)]
mod tests;
