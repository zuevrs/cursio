//! The outline of the creature of the app's icon, kept once (`icon/art/mascot_light.png`): the menu bar draws it small as the mark of the app (`statusbar`) and the first window draws it large
//! for its launch reveal (`launch_reveal`), so both read this table and the pebble is one shape wherever it stands. The table is a picture's edge smoothed to ten harmonics, in a canvas of 18 by
//! 18 points with y up; the eyes are pills cut out of it.

use std::f32::consts::PI;

/// The mark's pebble: the outline of the icon's mascot (`icon/art/mascot_light.png`), 15 points high on a canvas of 18 with y
/// up, in 72 points round it. It is smoothed to ten harmonics, which is nowhere more than a tenth of a point off the picture's edge.
pub(crate) const MARK_BODY: [(f64, f64); 72] = [
        (14.67, 8.99), (14.95, 8.37), (15.11, 7.72), (15.12, 7.07),
        (14.95, 6.44), (14.60, 5.89), (14.10, 5.44), (13.48, 5.12),
        (12.82, 4.90), (12.16, 4.78), (11.55, 4.70), (11.02, 4.61),
        (10.55, 4.49), (10.13, 4.31), (9.74, 4.07), (9.35, 3.76),
        (8.94, 3.38), (8.48, 2.93), (7.95, 2.46), (7.34, 2.01),
        (6.66, 1.67), (5.95, 1.52), (5.27, 1.61), (4.68, 1.96),
        (4.22, 2.53), (3.91, 3.21), (3.71, 3.93), (3.59, 4.62),
        (3.50, 5.25), (3.43, 5.82), (3.38, 6.34), (3.34, 6.83),
        (3.31, 7.30), (3.28, 7.74), (3.25, 8.16), (3.20, 8.57),
        (3.15, 8.99), (3.11, 9.41), (3.10, 9.84), (3.09, 10.29),
        (3.08, 10.76), (3.03, 11.28), (2.96, 11.87), (2.89, 12.53),
        (2.86, 13.26), (2.93, 14.01), (3.13, 14.74), (3.47, 15.38),
        (3.96, 15.90), (4.56, 16.26), (5.24, 16.45), (5.95, 16.48),
        (6.66, 16.34), (7.33, 16.07), (7.95, 15.70), (8.50, 15.27),
        (8.99, 14.84), (9.41, 14.42), (9.79, 14.04), (10.15, 13.70),
        (10.49, 13.38), (10.81, 13.07), (11.13, 12.77), (11.43, 12.47),
        (11.74, 12.16), (12.05, 11.85), (12.37, 11.54), (12.72, 11.21),
        (13.09, 10.86), (13.49, 10.47), (13.90, 10.04), (14.31, 9.54),
];
/// The pebble's eyes, which are cut out: centre, length, width and how far the long side leans to the right, in the same points (y is up, so a
/// negative number leans it to the left, as the creature's eyes lean: 8 degrees in the matte pair, `build173_mascot_matte_everywhere`).
/// A little larger than the icon's, so that they stay open when a point is one pixel.
pub(crate) const MARK_EYES: [(f64, f64, f64, f64, f64); 2] = [(7.01, 9.07, 3.5, 1.8, -8.0), (9.90, 9.73, 3.5, 1.8, -8.0)];

/// How tall the pebble is, in the points of its canvas (its outline runs from 1.5 to 16.5).
pub(crate) const HEIGHT: f32 = 15.0;
/// The middle of the pebble, which it turns and grows about: the middle of its canvas.
pub(crate) const MIDDLE: (f32, f32) = (9.0, 9.0);
/// How many short pieces each piece of the table is cut into where the pebble is drawn large: the table's points are 0.7 of a point apart, and at the size of a window that would show as corners.
const PIECES: usize = 4;
/// How many straight pieces the round end of an eye is cut into.
const CAP: usize = 12;

/// The table's point `at` (the table goes round, so a number past the end is the first again).
fn corner(at: usize) -> (f32, f32) {
    let (x, y) = MARK_BODY[at % MARK_BODY.len()];
    (x as f32, y as f32)
}

/// The outline as a closed line of many short pieces, in the points of the canvas (y up): a Catmull-Rom curve through the table's points, so the pebble is round at any size. The last point is
/// not the first again.
pub(crate) fn outline() -> Vec<(f32, f32)> {
    let count = MARK_BODY.len();
    let mut line = Vec::with_capacity(count * PIECES);
    for at in 0..count {
        let (before, from, to, after) = (corner(at + count - 1), corner(at), corner(at + 1), corner(at + 2));
        for step in 0..PIECES {
            let t = step as f32 / PIECES as f32;
            let along = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            line.push((along(before.0, from.0, to.0, after.0), along(before.1, from.1, to.1, after.1)));
        }
    }
    line
}

/// One eye as a closed line, in the points of the canvas (y up): a pill `length` long and `width` across with its middle at (x, y) and its long side leaning `lean` degrees to the right of upright.
/// `open` is how much of its length is left: 1 is an eye that is open, a number towards 0 is one that is shutting (a blink flattens it).
pub(crate) fn pill((x, y, length, width, lean): (f64, f64, f64, f64, f64), open: f32) -> Vec<(f32, f32)> {
    let (radius, reach) = (width as f32 / 2.0, (length as f32 - width as f32) / 2.0);
    let (sin, cos) = (lean as f32).to_radians().sin_cos();
    let mut line = Vec::with_capacity(2 * (CAP + 1));
    // The round end at the top, from its right side over to its left, and then the one at the foot.
    for (end, turn) in [(1.0_f32, 0.0_f32), (-1.0, PI)] {
        for step in 0..=CAP {
            let angle = turn + PI * step as f32 / CAP as f32;
            let (across, along) = (radius * angle.cos(), (end * reach + radius * angle.sin()) * open);
            line.push((x as f32 + across * cos + along * sin, y as f32 - across * sin + along * cos));
        }
    }
    line
}

/// How far the point `p` is from the piece of a line between `a` and `b`.
fn distance_to_piece(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (along, to) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let length = along.0 * along.0 + along.1 * along.1;
    let share = if length > 0.0 { ((to.0 * along.0 + to.1 * along.1) / length).clamp(0.0, 1.0) } else { 0.0 };
    ((to.0 - share * along.0).powi(2) + (to.1 - share * along.1).powi(2)).sqrt()
}

/// The radius of the biggest circle about `MIDDLE` that the pebble holds: how far its edge is from the middle where it is nearest. What grows from the middle until this circle is past the corners of
/// a window holds the whole window.
pub(crate) fn inner_radius() -> f32 {
    (0..MARK_BODY.len()).map(|at| distance_to_piece(MIDDLE, corner(at), corner(at + 1))).fold(f32::MAX, f32::min)
}
