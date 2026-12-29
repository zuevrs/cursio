//! The named looks of a cursor's trail (`[terminal] cursor_trail_style`) as arithmetic of two cells, a time and a few inks, so that what they draw is pinned by
//! tests that need no window. `element.rs` and the preview in the settings give this file the cell that the cursor jumped from, the cell it stands on, how
//! long ago it jumped and the inks of the pane; what comes back is the shapes to fill, each one a polygon in one colour or in a ramp from one colour to another.
//! A shape lies under the text, so what is written is never dimmed by it.
//!
//! They are drawn as paths with the toolkit's two-stop gradient and not as shaders: a smear of light along a jump is a few polygons. A trail takes the cursor's
//! own colour, edged with a deeper shade of it; only the rainbow has hues of its own, the pane's bright colours. `Cells` is not here; it is the cells of
//! `trail.rs`, the trail as it has always been.

use crate::config::TrailStyle;
use crate::theme::{TermPalette, mix, to_hsla};
use gpui_kit::{Hsla, PathBuilder, Window, linear_color_stop, linear_gradient, point, px, white};
use std::time::Duration;

/// A place in the window, in points.
pub type Pt = (f32, f32);

/// A cell of the pane in points: where its top left corner is, and how wide and high it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn centre(self) -> Pt {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// This cell moved `share` of the way to `other` (0 is here, 1 is there).
    fn toward(self, other: Rect, share: f32) -> Rect {
        let step = |from: f32, to: f32| from + (to - from) * share;
        Rect { x: step(self.x, other.x), y: step(self.y, other.y), w: step(self.w, other.w), h: step(self.h, other.h) }
    }

    /// This cell with `by` more on every side.
    fn grown(self, by: f32) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + 2.0 * by, h: self.h + 2.0 * by }
    }

    /// The four corners: top left, top right, bottom right, bottom left.
    fn corners(self) -> Vec<Pt> {
        vec![(self.x, self.y), (self.x + self.w, self.y), (self.x + self.w, self.y + self.h), (self.x, self.y + self.h)]
    }

    /// The cell with its corners cut, so that a glow round it is not a box.
    fn octagon(self) -> Vec<Pt> {
        let cut = self.w.min(self.h) * 0.3;
        let (left, top, right, bottom) = (self.x, self.y, self.x + self.w, self.y + self.h);
        vec![
            (left + cut, top),
            (right - cut, top),
            (right, top + cut),
            (right, bottom - cut),
            (right - cut, bottom),
            (left + cut, bottom),
            (left, bottom - cut),
            (left, top + cut),
        ]
    }
}

/// The colours that the effects are drawn in: the cursor's own, two shades of it, and the six hues of a rainbow, which are the pane's bright colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub cursor: Hsla,
    /// A deeper shade of the cursor's colour: the edge and the back of a trail.
    pub deep: Hsla,
    /// A paler one: the core of a flame.
    pub pale: Hsla,
    /// The hues of a rainbow, from its back to its front.
    pub hues: [Hsla; 6],
}

impl Inks {
    /// The inks of a pane that is drawn in `palette`: its cursor, and its bright reds, yellows, greens, cyans, blues and magentas.
    pub fn of(palette: &TermPalette) -> Inks {
        let ansi = |index: usize| to_hsla(palette.ansi[index]);
        let cursor = to_hsla(palette.cursor);
        Inks {
            cursor,
            deep: Hsla { l: cursor.l * 0.6, s: (cursor.s * 1.15).min(1.0), ..cursor },
            pale: mix(cursor, white(), 0.55),
            hues: [ansi(9), ansi(11), ansi(10), ansi(14), ansi(12), ansi(13)],
        }
    }
}

/// What a shape is filled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Flat(Hsla),
    /// From `from` at the back to `to` at the front, along the way the cursor went (a unit vector).
    Ramp { from: Hsla, to: Hsla, way: Pt },
}

/// One shape of a trail: a polygon, as its corners in order, and what fills it.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub corners: Vec<Pt>,
    pub fill: Fill,
}

impl Piece {
    fn flat(corners: Vec<Pt>, ink: Hsla) -> Piece {
        Piece { corners, fill: Fill::Flat(ink) }
    }

    fn ramp(corners: Vec<Pt>, from: Hsla, to: Hsla, way: Pt) -> Piece {
        Piece { corners, fill: Fill::Ramp { from, to, way } }
    }

    /// How opaque the strongest part of the shape is.
    #[cfg(test)]
    pub fn strongest(&self) -> f32 {
        match self.fill {
            Fill::Flat(ink) => ink.a,
            Fill::Ramp { from, to, .. } => from.a.max(to.a),
        }
    }

    /// Puts the shape on the window. A shape that has no area (a path that the toolkit cannot build) is left out.
    pub fn paint(&self, window: &mut Window) {
        #[cfg(all(test, feature = "offscreen"))]
        PAINTED.with(|painted| painted.borrow_mut().push(self.clone()));
        let mut path = PathBuilder::fill();
        for (index, &(x, y)) in self.corners.iter().enumerate() {
            let here = point(px(x), px(y));
            if index == 0 {
                path.move_to(here);
            } else {
                path.line_to(here);
            }
        }
        path.close();
        let Ok(built) = path.build() else { return };
        match self.fill {
            Fill::Flat(ink) => window.paint_path(built, ink),
            Fill::Ramp { from, to, way } => {
                // The toolkit's angle is the way of a gradient clockwise from the top: 0 runs up, 90 to the right, 180 down.
                let angle = (way.0.atan2(-way.1).to_degrees() + 360.0) % 360.0;
                window.paint_path(built, linear_gradient(angle, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0)));
            }
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    /// The shapes that frames painted on this thread (a window is one thread), until a test takes them: the test platform keeps a record of quads and none of paths.
    static PAINTED: std::cell::RefCell<Vec<Piece>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What was painted as a shape since the last look, and forgotten.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn take_painted() -> Vec<Piece> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

/// A straight band from one cell to another: as long as the way between the two, from the back edge of the first to the front edge of the second, as wide
/// across as a cell is, or narrower at its back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    back: Pt,
    front: Pt,
    /// The way the band runs, as a unit vector.
    way: Pt,
    /// Half of its width at the back and at the front.
    half: (f32, f32),
}

impl Band {
    /// The band from `back` to `front`, `tip` of a cell wide at the back (a hair, never nothing, so that the polygon has four corners). None when the two cells
    /// are in one place: there is no way to run.
    fn between(back: Rect, front: Rect, tip: f32) -> Option<Band> {
        let (from, to) = (back.centre(), front.centre());
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let length = dx.hypot(dy);
        if length < 0.01 {
            return None;
        }
        let (ux, uy) = (dx / length, dy / length);
        // How far a cell reaches from its middle along the way and across it.
        let along = |cell: Rect| (ux.abs() * cell.w + uy.abs() * cell.h) / 2.0;
        let across = |cell: Rect| (uy.abs() * cell.w + ux.abs() * cell.h) / 2.0;
        Some(Band {
            back: (from.0 - ux * along(back), from.1 - uy * along(back)),
            front: (to.0 + ux * along(front), to.1 + uy * along(front)),
            way: (ux, uy),
            half: (across(back) * tip.max(0.02), across(front)),
        })
    }

    /// The same band, `share` as wide.
    fn narrowed(self, share: f32) -> Band {
        Band { half: (self.half.0 * share, self.half.1 * share), ..self }
    }

    /// The part of the band from `a` to `b` of its length (0 is its back and 1 its front), as four corners.
    fn part(self, a: f32, b: f32) -> Vec<Pt> {
        let (nx, ny) = (-self.way.1, self.way.0);
        let at = |share: f32| {
            let centre = (self.back.0 + (self.front.0 - self.back.0) * share, self.back.1 + (self.front.1 - self.back.1) * share);
            (centre, self.half.0 + (self.half.1 - self.half.0) * share)
        };
        let ((from, wide_from), (to, wide_to)) = (at(a), at(b));
        vec![
            (from.0 + nx * wide_from, from.1 + ny * wide_from),
            (to.0 + nx * wide_to, to.1 + ny * wide_to),
            (to.0 - nx * wide_to, to.1 - ny * wide_to),
            (from.0 - nx * wide_from, from.1 - ny * wide_from),
        ]
    }

    fn whole(self) -> Vec<Pt> {
        self.part(0.0, 1.0)
    }
}

pub(crate) trait TrailDuration {
    fn life(self) -> Duration;
}

impl TrailDuration for TrailStyle {
    /// How long the trail of this style is seen after the jump. The cells go in the 160 ms that they always took; an effect takes a little longer to be what it is.
    fn life(self) -> Duration {
        let millis = match self {
            TrailStyle::Cells => return super::trail::LIFE,
            TrailStyle::Warp => 200,
            TrailStyle::Sweep => 250,
            TrailStyle::Comet => 320,
            TrailStyle::Blaze | TrailStyle::BlazeTapered | TrailStyle::BlazeNoTrail | TrailStyle::Gradient => 300,
            TrailStyle::Rainbow | TrailStyle::Frozen => 500,
        };
        Duration::from_millis(millis)
    }
}

/// How far into its life a trail is `age` after the jump: nothing at the jump and all of it at its end.
pub fn progress(style: TrailStyle, age: Duration) -> f32 {
    (age.as_secs_f32() / style.life().as_secs_f32()).clamp(0.0, 1.0)
}

/// How far the end that the cursor left has come after it: it goes fast at first and arrives gently.
fn follow(progress: f32) -> f32 {
    1.0 - (1.0 - progress) * (1.0 - progress)
}

/// How much of its strength a trail has: it goes quickly at first and gently at the end, so that the last frame is not a flash.
fn fade(progress: f32) -> f32 {
    (1.0 - progress) * (1.0 - progress)
}

/// The cursor stretched from the old cell to the new one: each corner of the cell goes from where it was to where it is; the corners on the side that the cursor went toward are
/// there at once, and the others follow `behind` of the way.
fn smear(from: Rect, to: Rect, behind: f32) -> Vec<Pt> {
    let (before, after) = (from.centre(), to.centre());
    let way = (after.0 - before.0, after.1 - before.1);
    from.corners()
        .into_iter()
        .zip(to.corners())
        .map(|((fx, fy), (tx, ty))| {
            let leads = (tx - after.0) * way.0 + (ty - after.1) * way.1 > 0.0;
            let share = if leads { 1.0 } else { behind };
            (fx + (tx - fx) * share, fy + (ty - fy) * share)
        })
        .collect()
}

/// What a flame is made of: the band in a ramp from the deeper shade of the cursor's colour to the colour itself, and a thinner and paler core along its middle.
fn flame(band: Band, inks: &Inks, strength: f32) -> Vec<Piece> {
    vec![
        Piece::ramp(band.whole(), inks.deep.opacity(0.15 * strength), inks.cursor.opacity(0.8 * strength), band.way),
        Piece::ramp(band.narrowed(0.4).whole(), inks.cursor.opacity(0.2 * strength), inks.pale.opacity(0.75 * strength), band.way),
    ]
}

/// The shapes of the trail of a cursor that jumped from the cell `from` to the cell `to`, `age` ago, in the style `style`; from the lowest to the top one.
/// None for the cells (the cells of `trail.rs` are not shapes) and none once the trail has lived its `TrailStyle::life`.
pub fn pieces(style: TrailStyle, from: Rect, to: Rect, age: Duration, inks: &Inks) -> Vec<Piece> {
    let at = progress(style, age);
    if style == TrailStyle::Cells || at >= 1.0 {
        return Vec::new();
    }
    let strength = fade(at);
    // The end that the cursor left comes after it.
    let behind = follow(at);
    let tail = from.toward(to, behind);
    let on = |tip: f32, make: &dyn Fn(Band) -> Vec<Piece>| Band::between(tail, to, tip).map(make).unwrap_or_default();
    match style {
        TrailStyle::Cells => Vec::new(),
        TrailStyle::Warp => vec![Piece::flat(smear(from, to, behind), inks.cursor.opacity(0.55 * strength))],
        TrailStyle::Sweep => {
            // The edge of the light is wiped from the old cell to the new in the first half of its life, and the light then goes out.
            let reach = (at * 2.0).min(1.0);
            let light = if at <= 0.5 { 1.0 } else { fade((at - 0.5) * 2.0) };
            Band::between(from, from.toward(to, reach), 1.0)
                .map(|band| vec![Piece::flat(band.whole(), inks.cursor.opacity(0.45 * light))])
                .unwrap_or_default()
        }
        TrailStyle::Comet => on(0.0, &|band| {
            // Soft: narrower than the cursor, and clear at its back.
            let band = band.narrowed(0.84);
            vec![Piece::ramp(band.whole(), inks.cursor.opacity(0.0), inks.cursor.opacity(0.7 * strength), band.way)]
        }),
        TrailStyle::Blaze => on(1.0, &|band| flame(band, inks, strength)),
        TrailStyle::BlazeTapered => on(0.15, &|band| flame(band, inks, strength)),
        TrailStyle::BlazeNoTrail => {
            // No trail: a flare of light round the cell that the cursor came to, which opens as it goes out.
            let open = to.h * (0.15 + 0.5 * at);
            vec![
                Piece::flat(to.grown(open).octagon(), inks.deep.opacity(0.4 * strength)),
                Piece::flat(to.grown(open * 0.5).octagon(), inks.cursor.opacity(0.5 * strength)),
            ]
        }
        TrailStyle::Rainbow => on(1.0, &|band| {
            let count = inks.hues.len() as f32;
            inks.hues
                .iter()
                .enumerate()
                .map(|(index, hue)| {
                    // A hair more than its share, so that the slices leave no seam.
                    let (a, b) = (index as f32 / count, ((index + 1) as f32 / count + 0.02).min(1.0));
                    Piece::flat(band.part(a, b), hue.opacity(0.6 * strength))
                })
                .collect()
        }),
        TrailStyle::Gradient => on(1.0, &|band| vec![Piece::ramp(band.whole(), inks.deep.opacity(0.2 * strength), inks.cursor.opacity(0.7 * strength), band.way)]),
        TrailStyle::Frozen => vec![Piece::flat(from.corners(), inks.cursor.opacity(0.45 * strength))],
    }
}
