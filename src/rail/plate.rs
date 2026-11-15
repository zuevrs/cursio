//! The rail's plate: the ONE dark surface that stands against the edge of the screen. It holds the column of tiles and, when a card is open,
//! the card, which is the column widened: there is no air between the edge and the plate, none between the tiles and the card, and the
//! tiles do not move when the card opens or goes.
//!
//! This is its geometry as data, with no window in it: where the column and the card are in the plate's window, and the outline that
//! goes round the plate. The outline has the plate's corners where it faces the screen (`PLATE_CORNER`) and, where it meets the edge, a
//! concave fillet (`FILLET`) that makes the plate grow out of the edge and not stand on it. The window draws the outline with a path;
//! glass cannot be cut to such a shape (`NSGlassEffectView` is one rounded rectangle), and the floating tone is solid in every scheme,
//! so the plate has none behind it and nothing of the look changes (`plate_tests.rs` holds both facts).

use super::{PAD, PILL_WIDTH, Side};
use crate::summon::Frame;
use std::f64::consts::{FRAC_PI_2, PI};

/// How round the plate is where it faces the screen: the corner of a panel (`design::R_PANEL`). Not called `CORNER`: the corner lint
/// (`look_rules`) finds a const by its name across the program, and a second `CORNER` made every use of `anatomy::CORNER` unreadable to it.
pub const PLATE_CORNER: f64 = crate::design::R_PANEL as f64;

/// How far the plate flares out along the edge where it meets it, on each side: a quarter of a circle of this radius, concave, that joins
/// the plate's flat top (or bottom) to the line of the edge.
pub const FILLET: f64 = 10.0;

/// How many straight pieces a quarter of a circle is cut into. The fill and the ring are drawn from the same points, so that the ring lies
/// on the fill's edge.
pub const ARC_STEPS: usize = 8;

/// A rectangle measured from the top left corner of the plate's window, in points, as GPUI lays things out (y grows downwards).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// The smallest rectangle that holds both.
    pub fn hull(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect { x, y, w: self.right().max(other.right()) - x, h: self.bottom().max(other.bottom()) - y }
    }

    /// `t` of the way from this one to `other`.
    pub fn mix(self, other: Rect, t: f64) -> Rect {
        let at = |a: f64, b: f64| a + (b - a) * t;
        Rect { x: at(self.x, other.x), y: at(self.y, other.y), w: at(self.w, other.w), h: at(self.h, other.h) }
    }
}

/// Where the parts of the plate are, in the plate's window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// The column of tiles (the pill's own box), against the edge of the screen. It is where it is whether a card is open or not.
    pub column: Rect,
    /// What the card is given: next to the column on the inner side, as wide as the card and as tall as it is. With no card it is no wide at all,
    /// standing against the column's inner edge, so that a card that opens grows out of the column.
    pub card: Rect,
    /// A bell that grows out of the plate's inner side toward a hand that pulls it (`pulled`); none while nothing pulls.
    pub bell: Option<Bell>,
}

impl Parts {
    /// The plate itself: the column and the card, and what lies between them (they touch). A plate that has no card is the column.
    pub fn body(&self) -> Rect {
        if self.card.w <= 0.0 { self.column } else { self.column.hull(self.card) }
    }

    /// `t` of the way from these parts to `other`. The window's frame is mixed with the same `t` (`panel::Look::mix`), so the column,
    /// which is where it was on the screen at both ends, stays there on the way.
    pub fn mix(self, other: Parts, t: f64) -> Parts {
        Parts { column: self.column.mix(other.column, t), card: self.card.mix(other.card, t), bell: mix_bell(self.bell, other.bell, t) }
    }
}

/// The plate's window and where its parts are in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// The window, in the system's coordinates: the pill's window, and the card's when one is open, taken together.
    pub frame: Frame,
    pub parts: Parts,
}

/// The plate for the pill's window `pill` (flush with the edge: it has a margin only on the inner side, above and below) and, when a card is
/// open, the card's window `card`, which touches the column (`rail::card_frame_with` with no gap). Both are in the system's coordinates.
pub fn plate(pill: Frame, card: Option<Frame>, side: Side) -> Plate {
    // The column is the pill's own box: against the edge, which is the edge of the window.
    let column = Frame {
        x: match side {
            Side::Left => pill.x,
            Side::Right => pill.x + pill.w - PILL_WIDTH,
        },
        y: pill.y + PAD,
        w: PILL_WIDTH,
        h: pill.h - 2.0 * PAD,
    };
    // The card's box is its window without the margin it keeps for a shadow.
    let room = card.map(|card| Frame { x: card.x + PAD, y: card.y + PAD, w: card.w - 2.0 * PAD, h: card.h - 2.0 * PAD });
    let frame = card.map_or(pill, |card| hull(pill, card));
    // From the system's coordinates, which count upwards, to the window's, which count down from its top left corner.
    let within = |of: Frame| Rect { x: of.x - frame.x, y: frame.y + frame.h - (of.y + of.h), w: of.w, h: of.h };
    let column = within(column);
    let card = match room {
        Some(room) => within(room),
        // No card: no room at all, standing against the column's inner side, for a card to grow out of it.
        None => Rect {
            x: match side {
                Side::Left => column.right(),
                Side::Right => column.x,
            },
            y: column.y,
            w: 0.0,
            h: column.h,
        },
    };
    Plate { frame, parts: Parts { column, card, bell: None } }
}

/// The smallest frame that holds both.
fn hull(a: Frame, b: Frame) -> Frame {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Frame { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// A bell that grows out of the plate's inner side toward a hand that pulls it: its tip stands `reach` out from the side, level with `at`
/// (measured from the top of the window), and its foot is `half` wide each way from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bell {
    pub at: f64,
    pub reach: f64,
    pub half: f64,
}

impl Bell {
    /// `t` of the way from this bell to `other`.
    pub fn mix(self, other: Bell, t: f64) -> Bell {
        let at = |a: f64, b: f64| a + (b - a) * t;
        Bell { at: at(self.at, other.at), reach: at(self.reach, other.reach), half: at(self.half, other.half) }
    }
}

/// `t` of the way from one bell, or none, to another. A bell that comes grows out of the plate where it is going to stand, and one that goes shrinks into it
/// where it stood; both ends are exact.
fn mix_bell(from: Option<Bell>, to: Option<Bell>, t: f64) -> Option<Bell> {
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    match (from, to) {
        (None, None) => None,
        (Some(a), Some(b)) => Some(a.mix(b, t)),
        (None, Some(b)) => Some(Bell { reach: b.reach * t, ..b }),
        (Some(a), None) => Some(Bell { reach: a.reach * (1.0 - t), ..a }),
    }
}

/// How wide the bell is at its foot, each way from its middle, at the most: it grows with how far it reaches and stops at this.
pub const BELL_HALF: f64 = 22.0;

/// The plate when a hand pulls it away from the edge. It is stretched `shift` further out on its inner side and stays against the edge: it is one plate
/// that touches it, and does not come away from it. A bell grows out of it `reach` points, level with `level` (the hand's height, in the system's
/// coordinates). The window grows on its inner side to hold both, with the margin the plate had.
pub fn pulled(plate: Plate, side: Side, shift: f64, reach: f64, level: f64) -> Plate {
    let (shift, reach) = (shift.max(0.0), reach.max(0.0));
    let grow = shift + reach;
    if grow <= 0.0 {
        return plate;
    }
    let Plate { frame, parts } = plate;
    // The window grows on its inner side. For the right edge that is its left, so everything in it is that much further right in the new window.
    let (frame, dx) = match side {
        Side::Left => (Frame { w: frame.w + grow, ..frame }, 0.0),
        Side::Right => (Frame { x: frame.x - grow, w: frame.w + grow, ..frame }, grow),
    };
    let moved = |rect: Rect| Rect { x: rect.x + dx, ..rect };
    let (column, card) = (moved(parts.column), moved(parts.card));
    // The stretch is given to the card's room, which lies on the inner side of the column: it is wider by `shift`, toward the screen.
    let card = match side {
        Side::Left => Rect { w: card.w + shift, ..card },
        Side::Right => Rect { x: card.x - shift, w: card.w + shift, ..card },
    };
    let bell = (reach > 0.0).then(|| Bell { at: frame.y + frame.h - level, reach, half: (reach * 0.75).min(BELL_HALF) });
    Plate { frame, parts: Parts { column, card, bell } }
}

/// How many pieces the bell is drawn in, on each side of its tip.
const BELL_STEPS: usize = 12;

/// The outline of the plate's body as a line of points, from the edge of the screen above the plate, round the plate, to the edge below it. The
/// edge's own side is left out: the fill closes the line along the edge, and the ring is the line as it stands, so none is drawn on the
/// screen's edge. `bell` is a bell on the inner side.
pub fn outline(body: Rect, side: Side, bell: Option<Bell>) -> Vec<(f64, f64)> {
    // Worked out as if the edge were on the left, in `u`, the distance from the edge, and `y`; the other edge is the same turned over.
    let (top, bottom, w) = (body.y, body.bottom(), body.w);
    // A plate that is too small for its corners has smaller ones.
    let r = PLATE_CORNER.min(body.h / 2.0).min((w - FILLET).max(0.0) / 2.0);
    let mut line: Vec<(f64, f64)> = Vec::new();
    // Where the plate leaves the edge, above it: a concave quarter of a circle that ends flat on the plate's top.
    arc(&mut line, (FILLET, top - FILLET), FILLET, PI, FRAC_PI_2);
    // The top, and the corner that faces the screen.
    arc(&mut line, (w - r, top + r), r, -FRAC_PI_2, 0.0);
    if let Some(bell) = bell {
        line.extend(bell_points(w, top + r, bottom - r, bell));
    }
    // The side, the corner under it and the bottom, and the fillet back to the edge.
    arc(&mut line, (w - r, bottom - r), r, 0.0, FRAC_PI_2);
    arc(&mut line, (FILLET, bottom + FILLET), FILLET, -FRAC_PI_2, -PI);
    let at = |u: f64| match side {
        Side::Left => body.x + u,
        Side::Right => body.right() - u,
    };
    line.into_iter().map(|(u, y)| (at(u), y)).collect()
}

/// The points of an arc of a circle from angle `from` to angle `to` (in radians, with y growing downwards), both ends included.
fn arc(line: &mut Vec<(f64, f64)>, centre: (f64, f64), radius: f64, from: f64, to: f64) {
    for step in 0..=ARC_STEPS {
        let angle = from + (to - from) * step as f64 / ARC_STEPS as f64;
        line.push((centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin()));
    }
}

/// The bell as points beyond the side at `w`: a raised cosine, round at the tip and level with the side at its foot. The foot is kept on the
/// straight part of the side, between `from` and `to`, so a bell that is asked for near a corner stands a little lower.
fn bell_points(w: f64, from: f64, to: f64, bell: Bell) -> Vec<(f64, f64)> {
    if bell.reach <= 0.0 || bell.half <= 0.0 || to <= from {
        return Vec::new();
    }
    let half = bell.half.min((to - from) / 2.0);
    let at = bell.at.clamp(from + half, to - half);
    (0..=2 * BELL_STEPS)
        .map(|step| {
            let across = (step as f64 - BELL_STEPS as f64) / BELL_STEPS as f64;
            (w + bell.reach * 0.5 * (1.0 + (PI * across).cos()), at + across * half)
        })
        .collect()
}
