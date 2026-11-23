//! The continuous corner: a bend that eases in and out, as the frameworks of the Mac draw one (Core Animation's `continuous` curve, which the
//! surfaces of Rex Beta carry).
//!
//! A circle meets a straight edge with a jump in how hard the line bends: nothing on the edge, all of `1 / r` on the arc. The eye reads the
//! jump as a corner that was cut, and a surface big enough to be looked at (a pane, a panel) looks hard at its corners for it. A continuous
//! corner has no jump: the bend grows from nothing to `1 / r` along a spiral (a clothoid), holds `1 / r` on a short arc and eases out the same
//! way, so how hard the line bends is continuous all the way round, and the same radius reads softer and begins its turn further along the
//! edge, `REACH` radii from the corner and not one.
//!
//! GPUI's renderer draws a box as one signed-distance shape with no way to say another, so a surface that wants this bend draws its outline as
//! a path (`Skin`, in `skin.rs`). This file is the geometry only: the outline, the ring inside it and where its edges land on the pixels of
//! the display. It knows nothing of a window.
//!
//! At one radius a continuous corner holds less of the box than a circle does (it cuts deeper, by about 0.06 radii at the diagonal, a point
//! at the radius of 16.5), so whatever is drawn at a surface's own edge has to take this shape too, or it shows past the corner. What lies
//! inside a surface's one point of border is already inside.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};
use std::sync::OnceLock;

/// How much of the quarter turn is spent easing in and out: 0 is a circle and 1 is two spirals with no arc between. It is the value at which
/// the bend begins `REACH` radii from the corner, which is where Core Animation's continuous corner begins it.
const SMOOTHING: f64 = 0.627_118_011_354_742_3;

/// How far from the corner of its box, along each edge, the bend of radius one begins: a circle begins at 1, this one at about 1.53, so a
/// radius of 10 leaves the straight edge 15.3 points from the corner.
pub const REACH: f32 = 1.528_664_8;

/// How many straight pieces each spiral and the arc between them are cut into. A piece of the arc at the radius of 40 (the most any surface
/// here has) is off the curve by about a fiftieth of a point, which a display cannot show.
const SPIRAL_PIECES: usize = 12;
const ARC_PIECES: usize = 9;
/// How finely each spiral piece is summed when the spiral is worked out (once, for a radius of one).
const SPIRAL_STEPS: usize = 64;

/// Two points this near are one.
const SAME: f32 = 1e-4;

/// The points of one corner of radius one, in the corner's own frame: it leaves the first edge at the origin heading along +x and meets the
/// second at `(REACH, REACH)` heading along +y, the turn being toward +y. Worked out once.
fn unit() -> &'static [(f32, f32)] {
    static UNIT: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    UNIT.get_or_init(|| {
        // Each spiral turns `phi` and is `2 phi` long: the bend rises from nothing to one over it, so the heading at a distance `l` along it is
        // `l * l / (2 * length)`, and the points are the sum of the steps taken at that heading. The arc between the spirals turns what is left
        // of the quarter turn.
        let phi = FRAC_PI_4 * SMOOTHING;
        let length = 2.0 * phi;
        let step = length / (SPIRAL_PIECES * SPIRAL_STEPS) as f64;
        let mut way_in = vec![(0.0_f64, 0.0_f64)];
        let (mut x, mut y) = (0.0_f64, 0.0_f64);
        for piece in 0..SPIRAL_PIECES {
            for sub in 0..SPIRAL_STEPS {
                let along = ((piece * SPIRAL_STEPS + sub) as f64 + 0.5) * step;
                let heading = along * along / (2.0 * length);
                x += heading.cos() * step;
                y += heading.sin() * step;
            }
            way_in.push((x, y));
        }
        let turn = FRAC_PI_2 - 2.0 * phi;
        let (cx, cy) = (x - phi.sin(), y + phi.cos());
        let on_the_arc = |heading: f64| (cx + heading.sin(), cy - heading.cos());
        // The way out is the way in seen in the line through the middle of the arc that slopes the other way across the corner: a point
        // `(x, y)` of the way in is `(sum - y, sum - x)` of it, and the end is `(sum, sum)`.
        let middle = on_the_arc(phi + turn / 2.0);
        let sum = middle.0 + middle.1;
        let mut points = way_in.clone();
        points.extend((1..ARC_PIECES).map(|piece| on_the_arc(phi + turn * piece as f64 / ARC_PIECES as f64)));
        points.extend(way_in.iter().rev().map(|&(x, y)| (sum - y, sum - x)));
        points.into_iter().map(|(x, y)| (x as f32, y as f32)).collect()
    })
}

/// The points of one corner of this radius in its own frame: from `(0, 0)` heading along +x to `(REACH * radius, REACH * radius)` heading along
/// +y, turning toward +y. What the tests read the shape of the bend from.
#[cfg(test)]
pub fn bend(radius: f32) -> Vec<(f32, f32)> {
    unit().iter().map(|&(u, v)| (u * radius, v * radius)).collect()
}

/// The radius of each corner of a box, clockwise from the top left. What is not more than nothing, or is not a number, is a sharp corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Radii {
    /// The same radius at all four corners.
    pub const fn all(radius: f32) -> Radii {
        Radii { top_left: radius, top_right: radius, bottom_right: radius, bottom_left: radius }
    }

    fn sane(radius: f32) -> f32 {
        if radius.is_finite() && radius > 0.0 { radius } else { 0.0 }
    }

    fn each(self) -> [f32; 4] {
        [Radii::sane(self.top_left), Radii::sane(self.top_right), Radii::sane(self.bottom_right), Radii::sane(self.bottom_left)]
    }

    fn of(each: [f32; 4]) -> Radii {
        Radii { top_left: each[0], top_right: each[1], bottom_right: each[2], bottom_left: each[3] }
    }

    /// Each radius `by` less, none below nothing: the corners of what lies `by` inside a box that has these, as the inner edge of its ring does.
    pub fn less(self, by: f32) -> Radii {
        Radii::of(self.each().map(|radius| (radius - by).max(0.0)))
    }

    /// The radii made smaller, all by the same share, until the bends along every edge fit it: the reach of the two corners at the ends of an
    /// edge may not be more than the edge is long, or the bends run into each other. A capsule (half the height for the radius) is fitted to
    /// 0.65 of that, and has no straight side at its ends.
    pub fn fitted(self, width: f32, height: f32) -> Radii {
        let each = self.each();
        let edges = [(each[0] + each[1], width), (each[1] + each[2], height), (each[2] + each[3], width), (each[3] + each[0], height)];
        let share = edges
            .iter()
            .filter(|(sum, _)| *sum > 0.0)
            .map(|(sum, length)| length / (REACH * sum))
            .fold(1.0_f32, f32::min)
            .max(0.0);
        Radii::of(each.map(|radius| radius * share))
    }
}

/// A box, as where its four edges are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { left: x, top: y, right: x + width, bottom: y + height }
    }

    pub fn width(self) -> f32 {
        self.right - self.left
    }

    pub fn height(self) -> f32 {
        self.bottom - self.top
    }

    /// The box `by` inside this one on every side (outside it where `by` is less than nothing).
    pub fn inset(self, by: f32) -> Area {
        Area { left: self.left + by, top: self.top + by, right: self.right - by, bottom: self.bottom - by }
    }

    /// Each edge moved to the nearest pixel of a display that has `scale` of them to the point, as GPUI places the box of a quad (a tie goes toward
    /// nothing), so that a straight side of a path is as crisp as the side of a box beside it.
    pub fn snapped(self, scale: f32) -> Area {
        let left = snap(self.left, scale);
        let top = snap(self.top, scale);
        Area { left, top, right: snap(self.right, scale).max(left), bottom: snap(self.bottom, scale).max(top) }
    }
}

/// A distance in points moved to the nearest pixel, a tie going toward nothing, and in points again.
fn snap(points: f32, scale: f32) -> f32 {
    if !(scale.is_finite() && scale > 0.0) || !points.is_finite() {
        return points;
    }
    let pixels = points * scale;
    (pixels.abs() - 0.5).ceil().copysign(pixels) / scale
}

/// How wide a line of `width` points is drawn on a display of `scale` pixels to the point: a whole number of pixels, and never none for a line
/// that was asked for, so a thin one does not vanish (as GPUI draws the border of a box). Nothing for what is not more than nothing.
pub fn stroke(width: f32, scale: f32) -> f32 {
    if !(width.is_finite() && width > 0.0) {
        return 0.0;
    }
    if !(scale.is_finite() && scale > 0.0) {
        return width;
    }
    (snap(width, scale) * scale).max(1.0) / scale
}

#[derive(Clone, Copy)]
enum Corner {
    TopRight,
    BottomRight,
    BottomLeft,
    TopLeft,
}

/// The points of one corner of a box, in the order a line goes round it clockwise on a screen (y grows downward): from where the bend leaves one
/// edge to where it meets the next. A sharp corner is the one point of the box's corner.
fn corner_points(points: &mut Vec<(f32, f32)>, radius: f32, corner: Corner, area: Area) {
    let Area { left, top, right, bottom } = area;
    if radius <= SAME {
        points.push(match corner {
            Corner::TopRight => (right, top),
            Corner::BottomRight => (right, bottom),
            Corner::BottomLeft => (left, bottom),
            Corner::TopLeft => (left, top),
        });
        return;
    }
    let reach = REACH * radius;
    for &(u, v) in unit() {
        let (u, v) = (u * radius, v * radius);
        points.push(match corner {
            Corner::TopRight => (right - reach + u, top + v),
            Corner::BottomRight => (right - v, bottom - reach + u),
            Corner::BottomLeft => (left + reach - u, bottom - v),
            Corner::TopLeft => (left + v, top + reach - u),
        });
    }
}

/// The outline of a box with continuous corners, as the points of a closed line that goes clockwise on a screen from where the bend of the top
/// left corner ends, along the top edge. The last point is not the first again, and no two points that follow each other are the same. Radii that
/// do not fit are made to (`Radii::fitted`); a box that has no width or no height, or an edge that is not a number, has no outline.
pub fn outline(area: Area, radii: Radii) -> Vec<(f32, f32)> {
    let (width, height) = (area.width(), area.height());
    if !(area.left.is_finite() && area.top.is_finite() && width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let [top_left, top_right, bottom_right, bottom_left] = radii.fitted(width, height).each();
    let mut points = Vec::with_capacity(4 * unit().len());
    corner_points(&mut points, top_right, Corner::TopRight, area);
    corner_points(&mut points, bottom_right, Corner::BottomRight, area);
    corner_points(&mut points, bottom_left, Corner::BottomLeft, area);
    corner_points(&mut points, top_left, Corner::TopLeft, area);
    // The line was begun at the first corner it meets; it is to begin where the top left one ends.
    points.rotate_right(1);
    let same = |a: &(f32, f32), b: &(f32, f32)| (a.0 - b.0).abs() < SAME && (a.1 - b.1).abs() < SAME;
    points.dedup_by(|a, b| same(a, b));
    if points.len() > 1 && same(&points[0], &points[points.len() - 1]) {
        points.pop();
    }
    points
}

/// What a surface draws in a box: the line round its outline, and, when it has a ring, the line round the inside of the ring. The surface's fill
/// is `outer`, and its ring is what lies between `outer` and `inner`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub outer: Vec<(f32, f32)>,
    /// None where there is no ring, and where the ring is as wide as half the box or more and so fills it.
    pub inner: Option<Vec<(f32, f32)>>,
}

/// The outline of `area` (its edges moved to the pixels of the display first, `Area::snapped`) and the inner edge of a ring `ring` points wide,
/// on a display of `scale` pixels to the point. The inner edge is the outline of the box that lies a ring's width inside, with each radius a
/// ring's width less, so the ring is as wide as asked on the straights and at least 0.94 of it at the middle of a bend (an offset curve would
/// be exactly its width, and the difference is a twentieth of a pixel at a point's width).
pub fn plan(area: Area, radii: Radii, ring: f32, scale: f32) -> Plan {
    let area = area.snapped(scale);
    let radii = radii.fitted(area.width(), area.height());
    let outer = outline(area, radii);
    let width = stroke(ring, scale);
    let inner = if width > 0.0 && !outer.is_empty() {
        Some(outline(area.inset(width), radii.less(width))).filter(|inner| !inner.is_empty())
    } else {
        None
    };
    Plan { outer, inner }
}
