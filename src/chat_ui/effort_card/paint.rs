//! The track of the card in ONE canvas: the well, the strip of tint that the fill is, the stops, the characters that the fill is made of (two lines of text,
//! `glyph_fill` says which characters), the cells of the show, the light round the handle, the handle (the agent's mark, which has no plate of its own) and
//! what a landing throws. It is a painter and nothing else: where the handle is, which moment of which show and which moment of a change of level is drawn
//! and the colours are handed in, and the canvas takes no room in the layout, so it cannot push a row or hold one back. A cell is a quad of this canvas and
//! never a view of its own (the show has up to 192 of them: 48 columns of 4).
//!
//! The geometry is in points and is the card's. Every x is worked out from the width the track is PAINTED in, so that the stops, the handle and
//! the cells are where the kit's slider maps a press to (it maps over the same box less `PAD` at both ends), whatever width the card was given.
//! The canvas itself is `ROOM` points bigger than the track on every side, so that the ring of a landing is drawn over the rows of the card
//! round the track (`build64_effort_show_details`, s1) and is not cut at the track's edge; nothing in it is pressed, and it is not in the layout.

use super::arrival;
use super::colours::{self, Colours};
use super::drag;
use super::name;
use super::engine::{self, ROWS};
use super::glyph_fill;
use super::rays::{self, Ray};
use super::signatures::{self, Piece, Thing, Tone};
use super::sparkles::{self, DottedRay, Glyph, Twinkler};
use super::sprite::{self, Cells};
use crate::theme;
use crate::vendors::effort_look::{Handle, Ramp, Show, Sprite};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
use gpui_kit::{
    App, Bounds, BorderStyle, BoxShadow, ContentMask, Corners, Hsla, IntoElement, PathBuilder, Pixels, Point, SharedString, Styled, TextAlign, TextRun, TransformationMatrix, Window,
    canvas, fill, font, hsla, linear_color_stop, linear_gradient, point, px, quad, size,
};

/// How wide the card is, and the room it keeps round what is in it.
pub const CARD_W: f32 = 288.0;
pub const CARD_PAD: f32 = 12.0;
/// How high the track is, which is as high as the four rows of cells and the air round them make it (the owner's A868 to A874: a thin strip, not the 32 that it was).
pub const TRACK_H: f32 = 24.0;
/// The handle's size, and the air between it and the end of the track when it is at an end, which is the air above and under it too (the track is as high as the handle and
/// twice the air) and the air that the rows of cells keep from the track's edges.
pub const HANDLE: f32 = 20.0;
pub const GAP: f32 = 2.0;
/// How far the first stop and the last are from the ends of the track: the handle's radius and the air, so that the handle at an end is as
/// far from the end as from the top of the track.
pub const PAD: f32 = HANDLE / 2.0 + GAP;
/// How much room each cell of the show takes, and how big the cell is in it.
/// (The video's grid, measured: a column each 5.45 points and a cell 3.5 points wide, four rows.)
pub const PITCH: f32 = 5.5;
pub const CELL: f32 = 3.5;
/// How round the corner of a cell is, in points.
const CELL_RADIUS: f32 = 1.0;
/// The characters of the fill (`glyph_fill`): how big they are, and how far apart the columns and the two rows stand, in points. They are small and airy, a
/// texture more than text: a column is the advance of a monospace face at that size, rounded to a whole point (5 for the 8 points of the size), and the text
/// system is asked for exactly that width, so every column of every row stands on a whole point at 1x and at 2x; the rows are as far apart as leaves the band
/// between them clear for the dots of the stops (a dot is 2.9 points high and the characters are some 6).
pub const GLYPH_SIZE: f32 = 8.0;
pub const GLYPH_PITCH: f32 = 5.0;
pub const GLYPH_ROW: f32 = 10.0;
/// How far short of the handle's mark the characters end, in points: the mark has no plate and stands on bare ground, with the field ending before it.
const FIELD_AIR: f32 = 4.0;
/// How much of its own colour a cell of the show has where it has no light, 0 to 1, and the light from which it has all of it. The grid lies over the field
/// of characters at the top stop, and a cell that is off is nearly one with the ground, so it would hide the characters under it for nothing: it lets them
/// through, and a cell that the show has lit is whole.
const THROUGH_LEAST: f32 = 0.30;
const THROUGH_FULL: f32 = 0.35;
/// How wide the soft edge of a sweep's front is, in points: a cell is brought in over this much of the front's way past it.
const SOFT: f32 = 26.0;
/// The handle is at the top stop from this place on (0 the first stop, 1 the last): the light round it, the agent's mark on it and the grid are the
/// top stop's.
pub const TOP_FROM: f32 = 0.999;
/// How far behind the front of a sweep the glow of it trails over the grid.
const TRAIL: f32 = 22.0;
/// How far round the track on every side the canvas reaches: the ring of a landing is 64 points from the middle of the handle at its end, the
/// icons of `sparkles` are born up to 21.5 points out and drift at most 7 points a second for under two seconds, and the things of `signatures`
/// are pinned to stay inside it (`tests/signatures.rs`), so this is the room of the rows round the track that they are drawn over.
pub const ROOM: f32 = 72.0;
/// How big the agent's mark is on the handle, in points: the video's creature is about as wide as the handle, and the marks are drawn in a box
/// of their own that has some air round the figure.
pub const MARK: f32 = 18.0;
/// The side of the small box that a picture of cells (the creature) casts its light from: smaller than the figure at any scale (24 by 15 points at 2x), so
/// that what a drop shadow leaves out of its own box is under the figure.
const HIDDEN: f32 = 6.0;

/// Where (from the left end of a track `width` wide, in points) the middle of the handle is at `place`, 0 to 1.
pub fn x_of(place: f32, width: f32) -> f32 {
    PAD + place.clamp(0.0, 1.0) * (width - 2.0 * PAD).max(0.0)
}

/// The show at the top stop as one frame of the track draws it.
#[derive(Clone, Copy, Debug)]
pub struct ShowFrame {
    pub kind: Show,
    /// The number that makes the show this pane's own.
    pub seed: u64,
    /// The moment of the show's clock, in seconds (`engine::STILL_T` where it stands still).
    pub t: f32,
    /// How much of the track the grid covers from the handle's end: 1 all of it, at rest, and less while a sweep brings it in or takes it out.
    pub cover: f32,
    /// Seconds since the handle came to the top stop by a move that was seen, while the heat, the swell, the ring and the burst of an arrival last.
    pub arrival: Option<f32>,
    /// How much of the track is the dark ground of the show and not the fill, 0 to 1: the fill fades as the handle lands and returns as the grid folds back.
    pub ground: f32,
    /// Whether the show moves (motion is wanted, the window is in front): the sparkles are drawn only for one that does.
    pub alive: bool,
    /// Whether the handle came to the top stop by a move that was seen and is still there: the first wave of icons and the dotted rays are a
    /// landing's, so a card opened at the top stop, or a menu opened there again, has only the trickle of icons that goes on (`sparkles`).
    pub landed: bool,
    /// Whether the grid is a rainbow, a hue for each column that turns with `t` (Claude's `Ultrathink`).
    pub rainbow: bool,
}

/// A change of level that the characters are still playing: the places (0 to 1, as `Track::place`) the handle went from and to, and the seconds since it was sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub from: f32,
    pub to: f32,
    pub t: f32,
}

/// The field of characters that is the fill (`glyph_fill`).
#[derive(Clone)]
pub struct Field {
    /// The characters, from the lightest to the heaviest: the agent's own (`EffortLook::ramp`).
    pub ramp: Ramp,
    /// The number that makes the field this agent's own, as the show's seed does.
    pub seed: u64,
    /// The family of the window's monospace font, which the characters are set in.
    pub family: SharedString,
    /// The change of level being played, where there is one: none for a field at rest, which is one still grid.
    pub wave: Option<Wave>,
}

/// What one frame of the track is.
#[derive(Clone)]
pub struct Track {
    pub colours: Colours,
    /// How many stops there are, and which of them is the agent's own default (it has a tick and not a dot).
    pub stops: usize,
    pub default: Option<usize>,
    /// Where the middle of the handle is, 0 at the first stop and 1 at the last.
    pub place: f32,
    /// The show of the top stop where it is drawn, which is while the handle is at the top stop and while a sweep still covers the track.
    pub show: Option<ShowFrame>,
    pub shape: Handle,
    /// The asset path of the agent's mark, which is the handle.
    pub logo: Option<&'static str>,
    /// How fast the handle moves, in places of the track a second (either way): a fast one leaves a trail and lines of speed (`drag`).
    pub speed: f32,
    /// How big the handle is next to its size at rest (smaller while a hand holds it), and how strong the halo of a held handle is, 0 to 1.
    pub press: f32,
    pub halo: f32,
    /// The characters that the fill is made of.
    pub field: Field,
}

/// The canvas that paints `track`: as big as the box it is put in and `ROOM` more on every side (the track is the middle of it).
pub fn track(track: Track) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let inner = Bounds::new(point(bounds.origin.x + px(ROOM), bounds.origin.y + px(ROOM)), size(bounds.size.width - px(2.0 * ROOM), bounds.size.height - px(2.0 * ROOM)));
            paint(&track, inner, window, cx)
        },
    )
    .absolute()
    .top(px(-ROOM))
    .left(px(-ROOM))
    .right(px(-ROOM))
    .bottom(px(-ROOM))
}

/// `c` with its alpha taken to `alpha` of what it was.
fn faded(c: Hsla, alpha: f32) -> Hsla {
    Hsla { a: (c.a * alpha).clamp(0.0, 1.0), ..c }
}

fn at(origin: Point<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(origin.x + px(x), origin.y + px(y))
}

fn boxed(origin: Point<Pixels>, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(at(origin, x, y), size(px(w), px(h)))
}

/// A drop shadow that is a light: `down` points under the box, blurred over `blur` points and `spread` points wider than the box.
fn cast(color: Hsla, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.0), px(down)), blur_radius: px(blur), spread_radius: px(spread), inset: false }
}

/// Where the front of a sweep is, in points from the track's left end, when it has covered `cover` of the track from the handle's end: past the
/// right end by a whole soft edge when it has covered nothing and past the left end by one when it has covered all, so that at both ends of a
/// sweep every cell is out or every cell is in and nothing is half way.
fn front_at(cover: f32, width: f32) -> f32 {
    (width + SOFT) * (1.0 - cover) - SOFT
}

/// How much of a cell standing at `x` the front has brought in: 0 while the front is to the right of it and 1 once it is a soft edge past it.
fn reveal(x: f32, front: f32) -> f32 {
    let u = ((x - front) / SOFT).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// How much of its light a cell has at each end of the track, as a gain that goes straight from the far end (the first number, the left) to the handle (the
/// second): `(far, near)`. The kinds that the video does not show keep 0.70 at the far end and a gain of 1 at the handle (see `grid`).
pub(super) const FALL_FAR: (f32, f32) = (0.70, 1.0);

/// The same for the four kinds whose video windows are measured (`build86_effort_like_the_video`, e4; the mean light of the near third of the crop against the far
/// third, the same function for the video's frames and ours, over eleven frames of +1.0 to +2.0 s after the landing). The first pass (build73) gave only the far
/// end a gain and that moved the ratio by less than the gain did, because what is near the handle is lit by the show itself (a comet's head, a creature, the
/// streaks and rings that begin at the handle) and by the handle's own glow, so a gain at the near end is the other lever:
///
/// | look (kind) | video | before | now | gains `(far, near)` |
/// |---|---|---|---|---|
/// | Claude (Critters) | 1.58 | 1.86 | 1.64 | `(1.0, 0.7)` |
/// | dsh (Comet) | 2.23 | 1.37 | 2.13 | `(0.0, 2.6)` |
/// | Gemini (Starfall) | 1.08 | 1.53 | 1.15 | `(1.3, 0.25)` |
/// | Cursor (Pulse) | 1.06 | 1.58 | 1.13 | `(1.6, 0.15)` |
///
/// Comet's near end is raised and its far end taken to nothing (its video window is the most uneven); Starfall's and Pulse's figures all begin at the handle
/// while the video's windows are flat, so their near light is held to a quarter and a seventh. A gain over 1 only brightens a cell that was dim: a cell is
/// never over its hottest colour (`Colours::cell` clamps).
pub(super) fn fall_of(kind: Show) -> (f32, f32) {
    match kind {
        Show::Critters => (1.0, 0.7),
        Show::Comet => (0.0, 2.6),
        Show::Starfall => (1.3, 0.25),
        Show::Pulse => (1.6, 0.15),
        _ => FALL_FAR,
    }
}

/// How much of its colour a cell lit to `light` has over the characters of the field: `THROUGH_LEAST` where it is off, all of it from `THROUGH_FULL` of light.
fn through(light: f32) -> f32 {
    THROUGH_LEAST + (1.0 - THROUGH_LEAST) * (light / THROUGH_FULL).clamp(0.0, 1.0)
}

/// The grid of the show in `bounds`, which is the whole track: a cell for each light of `cells`, and over them the light that the hot cells give
/// to what is round them (the window's own blurred shadow of a box, two layers of it for each cell that glows, kept inside the track). The ground
/// the cells are lit on is the track's own (`paint` lays it first), and a sweep that has brought in only some of the grid clips this with a content mask.
/// `fall` is the gain of the light at the far end and at the handle (`fall_of`).
fn grid(cells: &engine::Cells, c: &Colours, bounds: Bounds<Pixels>, front: f32, rainbow: Option<f32>, fall: (f32, f32), window: &mut Window) {
    let origin = bounds.origin;
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    // The cells: a grid centred in the track, its rows centred in the height.
    let top = height / 2.0 - ROWS as f32 * PITCH / 2.0 + (PITCH - CELL) / 2.0;
    let left = (width - cells.cols as f32 * PITCH) / 2.0 + (PITCH - CELL) / 2.0;
    // The video's grid is brighter or dimmer towards the far end of the track by a different amount for each look (`fall_of`): the gain goes straight from
    // `fall.0` at the far end to `fall.1` at the handle.
    let lit = |col: usize, row: usize| cells.at(col, row) * (fall.0 + (fall.1 - fall.0) * (col as f32 + 1.0) / cells.cols as f32);
    let colour = |col: usize, row: usize| match rainbow {
        Some(t) => c.cell_rainbow(lit(col, row), name::grid_hue(col, t)),
        None => c.cell(lit(col, row)),
    };
    for col in 0..cells.cols {
        let brought_in = reveal(left + col as f32 * PITCH + CELL / 2.0, front);
        if brought_in <= 0.0 {
            continue;
        }
        for row in 0..ROWS {
            let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
            window.paint_quad(fill(cell, faded(colour(col, row), brought_in * through(lit(col, row)))).corner_radii(px(CELL_RADIUS)));
        }
    }
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for col in 0..cells.cols {
            let brought_in = reveal(left + col as f32 * PITCH + CELL / 2.0, front);
            for row in 0..ROWS {
                let heat = colours::heat(lit(col, row)) * brought_in;
                if heat <= 0.02 {
                    continue;
                }
                let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
                let light = if rainbow.is_some() { colour(col, row) } else { c.bloom };
                let lights = [cast(faded(light, 0.46 * heat), 0.0, 4.0, 0.5), cast(faded(light, 0.18 * heat), 0.0, 11.0, 1.5)];
                window.paint_drop_shadows(cell, Corners::all(px(CELL_RADIUS)), &lights);
            }
        }
    });
}

/// The front of a sweep, `cover` of the way across the track: a soft light on both sides of the middle of its edge, short and faint where it is
/// going, longer behind it over the grid, with no line in it (the video's front is soft). It is strongest in the middle of a sweep and gone at both
/// ends of it, so that nothing is left standing where the sweep is done.
fn front_of_sweep(c: &Colours, bounds: Bounds<Pixels>, cover: f32, window: &mut Window) {
    let origin = bounds.origin;
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let centre = front_at(cover, width) + SOFT / 2.0;
    let strength = (cover.min(1.0 - cover) * 6.0).min(1.0);
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let ahead = linear_gradient(90.0, linear_color_stop(faded(c.bloom, 0.0), 0.0), linear_color_stop(faded(c.bloom, 0.38 * strength), 1.0));
        window.paint_quad(fill(boxed(origin, centre - 9.0, 0.0, 9.0, height), ahead));
        let behind = linear_gradient(90.0, linear_color_stop(faded(c.bloom, 0.38 * strength), 0.0), linear_color_stop(faded(c.bloom, 0.0), 1.0));
        window.paint_quad(fill(boxed(origin, centre, 0.0, TRAIL.min((width - centre).max(0.0)), height), behind));
    });
}

/// How far behind the handle the fill fades from full to its thin end, in points: the video's fill is bright at the handle and nearly clear about
/// this far back (measured at its lower stops, where the same fade is seen over a track not yet full).
const FADE_LEN: f32 = 130.0;
/// How the fill's share of its head's colour rises from the thin end to the handle, as a power of the way along (`build73_effort_signatures`, t3):
/// the video's is 0.12 at the left end and 0.61 at the middle of the track with the handle three quarters along, a straight rise has 0.43 there.
/// The places along the fade where the three straight pieces of it meet (`FILL_PIECES`, 0 the thin end, 1 the handle).
const FILL_CURVE: f32 = 0.55;
const FILL_PIECES: [f32; 4] = [0.0, 0.15, 0.40, 1.0];
/// How much of its ink the dot of a stop keeps once the fill has passed it and the handle is a little way beyond, 0 to 1 (`build86_effort_like_the_video`, e5).
/// The video's dot over the fill is about half as bright as one of ours that came to full (90 in luminance over the fill against 183). `build73_effort_signatures`
/// (t3) meant to bring it down with a ceiling of 0.35, but its line took the larger of the ink's strength and the ceiling, which can only RAISE a strength, and a
/// dot's ink is never under 0.70 (`Colours::dot_over` makes it as firm as it takes to read 3 : 1 along the fill), so nothing was dimmed and the lab read the dots
/// at 127 where the video reads 90. A dot that the fill has passed is a decoration (the stop is also in the head of the block as its name, and in the keys), so
/// it may read less than a stop that lies ahead, which keeps its 3 : 1 on the well; 0.71 of the ink reads 86 in the lab's luminance (Claude) and 95 (dsh).
pub(super) const PASSED_SHARE: f32 = 0.71;

/// How much of its ink a stop's dot has when the handle is `reached` of the way past it (0 on the stop, 1 from `14` points on): the whole of it ahead of the
/// handle and `PASSED_SHARE` of it from a little beyond, along a smooth step.
pub(super) fn passed_ink(reached: f32) -> f32 {
    let r = reached.clamp(0.0, 1.0);
    1.0 - (1.0 - PASSED_SHARE) * r * r * (3.0 - 2.0 * r)
}

/// The strip under the characters `along` the fade (0 the thin end, 1 the handle): its colour and its strength on the curve, `left` of them while the dark
/// ground of the show has not taken the place of the fill. It is the fill's gradient at `colours::STRIP_SHARE` of its strength (`Colours::strip_at`).
fn fill_at(c: &Colours, along: f32, left: f32) -> Hsla {
    faded(c.strip_at(along.clamp(0.0, 1.0).powf(FILL_CURVE)), left)
}

/// One icon of `sparkles`, `centre` the middle of the handle it stands off from by its own `dx` and `dy`: the strokes of an asterisk, a plus or a
/// cross as ONE thin path (the window's own stroke of a line, which is smooth at any turn where a quad is a staircase), a lone dot as a small disc.
fn twinkler(window: &mut Window, centre: Point<Pixels>, icon: &Twinkler, ink: Hsla) {
    let ink = faded(ink, icon.alpha);
    if icon.glyph == Glyph::Dot {
        let edge = sparkles::DOT;
        window.paint_quad(fill(Bounds::new(at(centre, icon.dx - edge / 2.0, icon.dy - edge / 2.0), size(px(edge), px(edge))), ink).corner_radii(px(edge / 2.0)));
        return;
    }
    let mut path = PathBuilder::stroke(px(sparkles::STROKE));
    for (from, to) in sparkles::strokes(icon.glyph, icon.size, icon.turn) {
        path.move_to(at(centre, icon.dx + from.0, icon.dy + from.1));
        path.line_to(at(centre, icon.dx + to.0, icon.dy + to.1));
    }
    if let Ok(built) = path.build() {
        window.paint_path(built, ink);
    }
}

/// The dotted rays of a landing, each a row of tiny discs from `from` points out of the middle of the handle, three points apart, the outer ones
/// stronger (the video's rows end in their brightest dot).
fn paint_dotted(window: &mut Window, centre: Point<Pixels>, list: &[DottedRay], ink: Hsla) {
    let edge = sparkles::RAY_DOT;
    for ray in list {
        let (sin, cos) = ray.angle.sin_cos();
        for i in 0..ray.dots {
            let reach = ray.from + ray.pitch * i as f32;
            let along = if ray.dots > 1 { i as f32 / (ray.dots - 1) as f32 } else { 1.0 };
            window.paint_quad(fill(Bounds::new(at(centre, cos * reach - edge / 2.0, sin * reach - edge / 2.0), size(px(edge), px(edge))), faded(ink, ray.alpha * (0.45 + 0.55 * along))).corner_radii(px(edge / 2.0)));
        }
    }
}

/// A stroke as its two ends, in points from the place it is drawn at.
type Segment = ((f32, f32), (f32, f32));

/// One piece of `signatures`, `centre` the middle of the handle it stands off from by its own `x` and `y`: filled squares and dots, thin rings, a
/// star as one small filled path, strokes as ONE thin path, a hairline as two gradients that fade as they go out, and the agent's own mark again.
fn paint_thing(window: &mut Window, centre: Point<Pixels>, piece: &Thing, ink: Hsla, logo: Option<&'static str>, creature: Option<(&Sprite, Hsla)>, cx: &mut App) {
    let (x, y, edge) = (piece.x, piece.y, piece.size);
    let ink = faded(ink, piece.alpha);
    let square = |across: f32| Bounds::new(at(centre, x - across / 2.0, y - across / 2.0), size(px(across), px(across)));
    let strokes = |window: &mut Window, width: f32, ends: &[Segment]| {
        let mut path = PathBuilder::stroke(px(width));
        for (from, to) in ends {
            path.move_to(at(centre, x + from.0, y + from.1));
            path.line_to(at(centre, x + to.0, y + to.1));
        }
        if let Ok(built) = path.build() {
            window.paint_path(built, ink);
        }
    };
    match piece.piece {
        Piece::Square => window.paint_quad(fill(square(edge), ink).corner_radii(px(0.4))),
        Piece::Dot => window.paint_quad(fill(square(edge), ink).corner_radii(px(edge / 2.0))),
        Piece::Bubble => {
            window.paint_quad(quad(square(edge), px(edge / 2.0), Hsla { a: 0.0, ..ink }, 1.0, ink, BorderStyle::Solid));
            let glint = 0.9;
            let at_glint = Bounds::new(at(centre, x - edge * 0.2 - glint / 2.0, y - edge * 0.2 - glint / 2.0), size(px(glint), px(glint)));
            window.paint_quad(fill(at_glint, ink).corner_radii(px(glint / 2.0)));
        }
        Piece::Ellipse => {
            let (long, short) = (edge, edge * 0.32);
            let (sin, cos) = piece.turn.sin_cos();
            let mut path = PathBuilder::stroke(px(0.8));
            for i in 0..=ELLIPSE_STEPS {
                let a = TAU * i as f32 / ELLIPSE_STEPS as f32;
                let (ex, ey) = (long * a.cos(), short * a.sin());
                let here = at(centre, x + ex * cos - ey * sin, y + ex * sin + ey * cos);
                if i == 0 {
                    path.move_to(here);
                } else {
                    path.line_to(here);
                }
            }
            if let Ok(built) = path.build() {
                window.paint_path(built, ink);
            }
        }
        Piece::Star => {
            let mut path = PathBuilder::fill();
            for i in 0..8 {
                let (sin, cos) = (i as f32 * FRAC_PI_4 - FRAC_PI_2).sin_cos();
                let reach = if i % 2 == 0 { edge / 2.0 } else { edge * 0.14 };
                let here = at(centre, x + cos * reach, y + sin * reach);
                if i == 0 {
                    path.move_to(here);
                } else {
                    path.line_to(here);
                }
            }
            path.close();
            if let Ok(built) = path.build() {
                window.paint_path(built, ink);
            }
        }
        Piece::Plus => strokes(window, 0.8, &sparkles::strokes(Glyph::Plus, edge, 0.0)),
        Piece::Stroke => {
            let (sin, cos) = piece.turn.sin_cos();
            strokes(window, 0.8, &[((-cos * edge / 2.0, -sin * edge / 2.0), (cos * edge / 2.0, sin * edge / 2.0))]);
        }
        Piece::Pi => strokes(window, 0.9, &signatures::pi_strokes(edge)),
        Piece::Hair => {
            let (root, dim) = (HANDLE / 2.0 + 1.0, Hsla { a: 0.0, ..ink });
            let along_x = piece.turn == 0.0;
            for way in [-1.0_f32, 1.0] {
                let (near, far) = (way * root, way * (root + edge));
                let (low, high) = (near.min(far), near.max(far));
                // The gradient runs the way of the page (left to right, top to bottom): the strong end is the one at the handle.
                let (first, second) = if way > 0.0 { (ink, dim) } else { (dim, ink) };
                let (angle, bounds) = if along_x {
                    (90.0, Bounds::new(at(centre, low, -HAIR / 2.0), size(px(high - low), px(HAIR))))
                } else {
                    (180.0, Bounds::new(at(centre, -HAIR / 2.0, low), size(px(HAIR), px(high - low))))
                };
                window.paint_quad(fill(bounds, linear_gradient(angle, linear_color_stop(first, 0.0), linear_color_stop(second, 1.0))));
            }
        }
        Piece::Mark => {
            // The mark is drawn in a box that has air round the figure, so the box is bigger than the figure's height that `size` says.
            let across = edge * MARK_BOX;
            match (creature, logo) {
                // A look whose handle is a picture crawls as the same picture, `edge` points high (a cell is a whole pixel, at least one).
                (Some((figure, eye)), _) => {
                    let unit = edge / (sprite::CELL_POINTS * figure.body.len() as f32);
                    let scale = window.scale_factor();
                    let cells = sprite::cells(figure, unit, scale, (f32::from(centre.x) + x, f32::from(centre.y) + y));
                    paint_figure(window, figure, &cells, ink, faded(eye, piece.alpha));
                }
                (None, Some(path)) => {
                    let _ = window.paint_svg(square(across), SharedString::from(path), None, TransformationMatrix::unit(), ink, cx);
                }
                (None, None) => window.paint_quad(fill(square(edge * 0.6), ink).corner_radii(px(edge / 4.0))),
            }
        }
    }
}

/// The rectangle of `rect` (points: x, y, width, height) as bounds.
fn rect_of(rect: (f32, f32, f32, f32)) -> Bounds<Pixels> {
    Bounds::new(point(px(rect.0), px(rect.1)), size(px(rect.2), px(rect.3)))
}

/// A figure of cells where `cells` puts it: the body in `body` and the eyes in `eye`, each a few rectangles of whole pixels (`sprite::blocks`), the body's
/// without the eyes' cells so that a faint copy has no eye over a body.
fn paint_figure(window: &mut Window, figure: &Sprite, cells: &Cells, body: Hsla, eye: Hsla) {
    let solid: Vec<u16> = figure.body.iter().zip(figure.eyes).map(|(set, eyes)| set & !eyes).collect();
    for block in sprite::blocks(&solid, figure.cols) {
        window.paint_quad(fill(rect_of(cells.rect(block)), body));
    }
    for block in sprite::blocks(figure.eyes, figure.cols) {
        window.paint_quad(fill(rect_of(cells.rect(block)), eye));
    }
}

/// The creature that is the handle (`Handle::Sprite`), its middle at `centre`. Carried at `carried` points a second (the sign is the way) it is drawn
/// again behind itself, each copy faint and a whole number of pixels further back (`sprite::smear`): its eyes become a row of slits with a pixel between,
/// its legs a comb and its arm one long bar, and as it slows the copies draw in and it is whole again.
fn paint_creature(window: &mut Window, figure: &Sprite, centre: Point<Pixels>, body: Hsla, eye: Hsla, carried: f32) {
    let at_rest = sprite::cells(figure, 1.0, window.scale_factor(), (f32::from(centre.x), f32::from(centre.y)));
    let way = carried.signum();
    for ghost in sprite::smear(carried) {
        paint_figure(window, figure, &at_rest.moved(-way * ghost.back), faded(body, ghost.alpha), faded(eye, ghost.alpha));
    }
    paint_figure(window, figure, &at_rest, body, eye);
}

/// How many segments the tilted ring of an orbit has, how thick a hairline is, and how much bigger than the figure the box of a mark is.
const ELLIPSE_STEPS: usize = 36;
const HAIR: f32 = 0.7;
const MARK_BOX: f32 = 1.35;

/// How far apart the dots of a ray of the show are, in points, and how much narrower the outermost dot is than the first (`build86_effort_like_the_video`, e7).
const RAY_STEP: f32 = 4.0;
const RAY_TAPER: f32 = 0.30;
/// The widest a dot of a ray is, in points: the detector counts a piece of more than four pixels as an icon and not as a dot, and so does the eye.
const RAY_DOT_MOST: f32 = 1.1;

/// The rays of the show, each a row of tiny round dots that leaves the edge of the handle, `centre` its middle, and points where the ray says: a dot every
/// `RAY_STEP` points out to the ray's reach, the first as wide as the ray (at most `RAY_DOT_MOST`) and the last under a third narrower, and fainter as they go.
/// They were thin tapered triangles until e7: the video's spokes are rows of dashes, and the one detector that reads the video and ours counted each of our
/// triangles as an icon (nine of fourteen at 0.1 s where the video has two) and a row of dashes as dots, which is what the video's are.
fn paint_rays(window: &mut Window, centre: Point<Pixels>, list: &[Ray], ink: Hsla) {
    let root = HANDLE / 2.0 + 1.5;
    for ray in list {
        let (sin, cos) = ray.angle.sin_cos();
        let count = ((ray.reach / RAY_STEP).ceil() as usize).max(1);
        for i in 0..count {
            let along = i as f32 / count as f32;
            let (reach, edge) = (root + RAY_STEP * i as f32, ray.width.min(RAY_DOT_MOST) * (1.0 - RAY_TAPER * along));
            let dot = Bounds::new(at(centre, cos * reach - edge / 2.0, sin * reach - edge / 2.0), size(px(edge), px(edge)));
            window.paint_quad(fill(dot, faded(ink, ray.alpha * (1.0 - 0.55 * along))).corner_radii(px(edge / 2.0)));
        }
    }
}

/// The agent's mark (an svg) in `bounds`, stretched by `grown` about its middle. The window makes a picture of an svg for each size it is asked for in whole
/// device pixels, and for a mark with many curves (Codex's) that is a millisecond or more; the handle breathes by 3 in 100 and is pressed and let go, so
/// every frame of a landing asked for a size that had not been made, and Codex's busiest frame stood at 1.9 ms (`build86_effort_like_the_video`, e8). Here the
/// window is always asked for the same size, which it keeps, and the stretch is a scale of the picture on its way to the screen, so there are three
/// pictures of the mark in all (it, and the two faint halos) and no frame makes one after the menu has opened.
fn paint_mark(window: &mut Window, bounds: Bounds<Pixels>, grown: f32, path: &'static str, ink: Hsla, cx: &mut App) {
    let _ = window.paint_svg(bounds, SharedString::from(path), None, stretch(window, bounds, grown), ink, cx);
}

/// A scale of `by` about the middle of `bounds` (window points), as the transform of a sprite.
pub(super) fn stretch(window: &Window, bounds: Bounds<Pixels>, by: f32) -> TransformationMatrix {
    let device = window.scale_factor();
    let (x, y) = (f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.0, f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0);
    stretch_about(x * device, y * device, by)
}

/// A scale of `by` about the device pixel `(x, y)`: a sprite's positions are in device pixels from the window's corner, and a point `p` goes to
/// `by * p + middle * (1 - by)`, so the middle stays where it is. A `by` of 1 is the unit matrix, which the window does not have to apply.
pub(super) fn stretch_about(x: f32, y: f32, by: f32) -> TransformationMatrix {
    if (by - 1.0).abs() < 1e-4 {
        return TransformationMatrix::unit();
    }
    TransformationMatrix { rotation_scale: [[by, 0.0], [0.0, by]], translation: [x * (1.0 - by), y * (1.0 - by)] }
}

/// How far (0 to 1 of the track's width) the characters reach with the handle at `place`: up to the air that is left before the handle's mark.
fn reach_of(place: f32, width: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    ((x_of(place, width) - MARK / 2.0 - FIELD_AIR) / width).clamp(0.0, 1.0)
}

/// How many columns of characters a track `width` points wide has.
pub fn field_cols(width: f32) -> usize {
    (width.max(0.0) / GLYPH_PITCH).floor() as usize
}

/// The characters of the field as this frame draws them for a track `width` points wide with the handle drawn at `place`: one still grid at rest, and while
/// a change of level plays the moment of it that `Wave::t` says. Nothing stands past the handle, or past the place where it was while a wave thins out the
/// field behind a handle that went down (the characters that the handle has left dissolve where they stood, they do not vanish with its passing).
pub fn field_grid(field: &Field, place: f32, width: f32) -> glyph_fill::Grid {
    let cols = field_cols(width);
    let rows = glyph_fill::ROWS;
    let mut grid = match field.wave {
        Some(wave) => glyph_fill::frame(cols, rows, reach_of(wave.from, width), reach_of(wave.to, width), wave.t, field.ramp, field.seed),
        None => glyph_fill::cells(cols, rows, reach_of(place, width), field.ramp, field.seed),
    };
    let held = reach_of(place, width).max(field.wave.map_or(0.0, |wave| reach_of(wave.from, width))) * cols as f32;
    for (row, line) in grid.iter_mut().enumerate() {
        for (col, ch) in line.iter_mut().enumerate() {
            if glyph_fill::middle(col, row) >= held {
                *ch = ' ';
            }
        }
    }
    grid
}

/// The field of characters in `bounds`, which is the whole track: two lines of text, each shaped as ONE line of the window's monospace font at a forced
/// column width and set on whole device pixels, a run for each character so that its ink is the one of its weight (`Colours::glyph`). A blank has no ink.
fn paint_field(field: &Field, c: &Colours, place: f32, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let grid = field_grid(field, place, width);
    let lines = glyph_fill::lines(&grid);
    #[cfg(test)]
    FIELD.with(|drawn| *drawn.borrow_mut() = Some(lines.clone()));
    let scale = window.scale_factor();
    let snap = |points: f32| (points * scale).round() / scale;
    let top = (height - GLYPH_ROW * glyph_fill::ROWS as f32) / 2.0;
    // A coding font joins some pairs of these characters into one sign (`==`, `::`, `..`); the cells of the field stay what they are.
    let mut face = font(field.family.clone());
    face.features = gpui_kit::FontFeatures::disable_ligatures();
    for (row, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let runs: Vec<TextRun> = grid[row]
            .iter()
            .map(|&ch| {
                let ink = if ch == ' ' { Hsla { a: 0.0, ..c.glyph_dim } } else { c.glyph(glyph_fill::weight_of(field.ramp, ch)) };
                TextRun { len: ch.len_utf8(), font: face.clone(), color: ink, background_color: None, underline: None, strikethrough: None }
            })
            .collect();
        // The second row stands half a column to the right of the first, so that the field is woven.
        let shift = if row % 2 == 1 { GLYPH_PITCH / 2.0 } else { 0.0 };
        let origin = point(px(snap(f32::from(bounds.origin.x) + shift)), px(snap(f32::from(bounds.origin.y) + top + row as f32 * GLYPH_ROW)));
        let shaped = window.text_system().shape_line(SharedString::from(line.clone()), px(GLYPH_SIZE), &runs, Some(px(GLYPH_PITCH)));
        let _ = shaped.paint(origin, px(GLYPH_ROW), TextAlign::Left, None, window, cx);
    }
}

fn paint(track: &Track, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    #[cfg(test)]
    DRAWN.with(|drawn| drawn.set(track.show));
    let origin = bounds.origin;
    let c = &track.colours;
    let radius = px(crate::design::Form::Control.corner().points());
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let middle = height / 2.0;
    let handle_x = x_of(track.place, width);
    // The handle is at the top stop whether the grid has come in yet or not (a sweep brings it in after the handle came, and takes it out after
    // the handle has gone): the light round the handle and the agent's mark on it are the top stop's, and the grid is as much of the track as it covers.
    let at_top = track.place >= TOP_FROM;
    let cover = track.show.map_or(0.0, |show| show.cover.clamp(0.0, 1.0));
    let ground = track.show.map_or(0.0, |show| show.ground.clamp(0.0, 1.0));
    let cells = track.show.map(|show| engine::frame(show.kind, show.seed, show.t, engine::columns_for(width, PITCH)));
    let front = front_at(cover, width);
    // Seconds since the handle landed, while the effects of a landing last.
    let landing = track.show.and_then(|show| show.arrival).filter(|_| at_top);
    let t = track.show.map_or(0.0, |show| show.t);

    // The well, over it the ground of the show (the dark, tinted well that the fill gives way to) and over that the fill up to the handle.
    window.paint_quad(fill(bounds, c.well).corner_radii(radius));
    if ground > 0.0 {
        window.paint_quad(fill(bounds, faded(c.show_ground, ground)).corner_radii(radius));
    }
    let fill_left = 1.0 - ground;
    if fill_left > 0.0 {
        if track.place > colours::FILLED_FROM {
            let reach = (handle_x + HANDLE / 2.0 + GAP / 2.0).min(width);
            // The fill is bright at the handle and has faded to its thin end `FADE_LEN` points back, whatever the length of the track (the video's
            // is: the bar that a landing leaves at the top stop is a faint gradient with a bright head and not a solid slab); what is further back
            // than that stays at the thin end.
            let blend = FADE_LEN.min(reach);
            let rest = reach - blend;
            let from = faded(c.strip_at(0.0), fill_left);
            if rest > 0.0 {
                let far_end = Corners { top_left: radius, top_right: px(0.0), bottom_right: px(0.0), bottom_left: radius };
                window.paint_quad(fill(boxed(origin, 0.0, 0.0, rest, height), from).corner_radii(far_end));
            }
            // The fade is concave, as the video's is (at the middle of the track it has 0.61 of the colour of its head and 0.12 at the left end, where a
            // straight fade has 0.43): it is drawn as three straight pieces whose ends are on the curve `along^FILL_CURVE`, the one that is at the handle
            // ending in a full round cap, the video's: the fill grows as a bar with a round head.
            let cap = px(height / 2.0);
            let far = if rest > 0.0 { px(0.0) } else { radius };
            let last = FILL_PIECES.len() - 2;
            for piece in 0..=last {
                let (a, b) = (FILL_PIECES[piece], FILL_PIECES[piece + 1]);
                let corners = Corners {
                    top_left: if piece == 0 { far } else { px(0.0) },
                    bottom_left: if piece == 0 { far } else { px(0.0) },
                    top_right: if piece == last { cap } else { px(0.0) },
                    bottom_right: if piece == last { cap } else { px(0.0) },
                };
                let gradient = linear_gradient(90.0, linear_color_stop(fill_at(c, a, fill_left), 0.0), linear_color_stop(fill_at(c, b, fill_left), 1.0));
                window.paint_quad(fill(boxed(origin, rest + a * blend, 0.0, (b - a) * blend, height), gradient).corner_radii(corners));
            }
        }
        // The stops: a dot for each, a tick for the agent's own default. The one under the handle is not drawn, nor one that the grid has reached.
        for index in 0..track.stops {
            let x = x_of(index as f32 / (track.stops - 1).max(1) as f32, width);
            let gone = reveal(x, front);
            if (x - handle_x).abs() < HANDLE / 2.0 + 2.0 || gone >= 1.0 {
                continue;
            }
            // A dot on the fill takes the ink that reads on the fill where it stands (nearly clear at the left end, bright near the handle: one ink does
            // not read all along it), and brightens as the fill reaches it: as firm as it takes to read before the handle is a little past it and full
            // after (a stop AHEAD is never dimmed: it reads 3 : 1 on the well, always).
            let ink = if x < handle_x {
                let reach = (handle_x + HANDLE / 2.0 + GAP / 2.0).min(width);
                let blend = FADE_LEN.min(reach);
                let along = ((x - (reach - blend)) / blend).clamp(0.0, 1.0).powf(FILL_CURVE);
                c.dot_over(c.strip_ground(along))
            } else {
                c.dot_on_well
            };
            let reached = if x < handle_x { ((handle_x - x) / 14.0).clamp(0.0, 1.0) } else { 0.0 };
            let ink = Hsla { a: ink.a * passed_ink(reached), ..ink };
            let (w, h) = if track.default == Some(index) { (2.0, height - 6.0) } else { (2.9, 2.9) };
            window.paint_quad(fill(boxed(origin, x - w / 2.0, middle - h / 2.0, w, h), faded(ink, fill_left * (1.0 - gone))).corner_radii(px(1.0)));
        }
    }

    // The characters that the fill is made of, over the strip and between the dots (the rows stand clear of the band that the dots are in), and over the dark
    // ground of the show at the top stop: the show plays over them, its dim cells letting them through (`through`).
    paint_field(&track.field, c, track.place, bounds, window, cx);

    // The grid: all of the track at rest, and from the front of a sweep to the handle's end while one runs.
    if let (Some(cells), true) = (&cells, cover > 0.0) {
        grid(cells, c, bounds, front, track.show.filter(|show| show.rainbow).map(|show| show.t), track.show.map_or(FALL_FAR, |show| fall_of(show.kind)), window);
        if cover < 1.0 {
            front_of_sweep(c, bounds, cover, window);
        }
    }

    // The handle: the agent's mark, with the light round it. At the top stop the light is three layers of the window's own blurred shadow of a
    // box (a tight one, a middle one and a wide one), so that it falls off as light does and is not a ring; a landing makes them stronger and wider
    // for a few tenths of a second (`swell`) and the mark itself white-hot for a tenth of one (`heat`). Under the mark there is a plate only where the
    // look has one (`Colours::plate`).
    let round = |across: f32| match track.shape {
        Handle::Disc => px(across / 2.0),
        Handle::Square => px(crate::design::Form::Chip.corner().points() + (across - HANDLE) / 2.0),
        Handle::Sprite(_) => px(0.0),
    };
    // The handle's size: smaller under a hand and back with a little overshoot, and at the top stop it breathes with the glow.
    let breath = if at_top && track.show.is_some_and(|show| show.alive) { drag::breath_scale(t) } else { 1.0 };
    let grown = track.press * breath;
    let body = boxed(origin, handle_x - HANDLE * grown / 2.0, middle - HANDLE * grown / 2.0, HANDLE * grown, HANDLE * grown);
    let heat = landing.map_or(0.0, arrival::heat);
    let swell = landing.map_or(0.0, arrival::swell);
    let gain = if at_top { 0.80 * arrival::breathe(t) * (1.0 + 1.0 * swell) } else { 0.18 };
    let grow = 1.0 + 0.30 * swell;
    // A picture of cells has no plate over the box that a drop shadow leaves out, so a thin ring of the disc's edge showed round the creature (the video has
    // none): its light is the shadow of a small box that hides under the figure and is spread out to the disc, the same light with no edge of the disc in it.
    let hidden = matches!(track.shape, Handle::Sprite(_));
    let more = if hidden { (HANDLE * grown - HIDDEN) / 2.0 } else { 0.0 };
    let lights = [
        cast(faded(c.bloom, 0.66 * gain), 0.0, 3.5 * grow, more),
        cast(faded(c.bloom, 0.44 * gain), 0.0, 9.4 * grow, 1.2 * grow + more),
        cast(faded(c.bloom, 0.24 * gain), 0.0, 19.9 * grow, 3.5 * grow + more),
    ];
    let used = if at_top { &lights[..] } else { &lights[..2] };
    // The light is a disc's, whatever the handle's shape: the shadow of a rounded square took its corners and read as a plate round the mark.
    let (lit, disc) = if hidden {
        (boxed(origin, handle_x - HIDDEN / 2.0, middle - HIDDEN / 2.0, HIDDEN, HIDDEN), Corners::all(px(HIDDEN / 2.0)))
    } else {
        (body, Corners::all(px(HANDLE * grown / 2.0)))
    };
    window.paint_drop_shadows(lit, disc, used);
    if heat > 0.0 {
        // The hot light is the white of the flash on a dark scheme, a small one (the video's creature is white on a small halo); on a light scheme
        // the look's soft coloured shadow, because the deep colour that its cells go hot to would be a dark blot there.
        // It is the shadow of a box smaller than the handle's and wide in its blur, so that it has no edge of its own: a tight one showed the box
        // of the handle as a plate for the first tenth of a second.
        let hot = if c.dark { faded(c.cell_hot, 0.30 * heat) } else { faded(c.bloom, heat) };
        window.paint_drop_shadows(lit, disc, &[cast(hot, 0.0, 9.0, -3.0 + more)]);
    }
    if let (Some(show), true) = (track.show, at_top) {
        let list = rays::rays(show.kind, show.seed, show.t, landing);
        if !list.is_empty() {
            paint_rays(window, at(origin, handle_x, middle), &list, theme::mix(c.cell_on, c.cell_hot, 0.6));
        }
    }
    if let Some(plate) = c.plate {
        window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(hsla(0.0, 0.0, 0.0, 0.30), 1.0, 3.0, 0.0)]);
        window.paint_quad(fill(body, plate).corner_radii(round(HANDLE)));
    }
    // The mark's tone is the one for what it stands on: the fill's, or the bare well's at the first stop, where no fill is drawn (`FILLED_FROM`).
    let ink = theme::mix(theme::mix(c.mark_at(track.place), c.mark_on_ground, ground), c.mark_hot, heat);
    // The mark is asked of the window at `MARK * scale` points whatever `grown` is and stretched by `grown` on the way to the screen (`paint_mark`).
    let mark_at = |x: f32, scale: f32| boxed(origin, x - MARK * scale / 2.0, middle - MARK * scale / 2.0, MARK * scale, MARK * scale);
    let mark_square = |x: f32, scale: f32| boxed(origin, x - MARK * scale * grown / 2.0, middle - MARK * scale * grown / 2.0, MARK * scale * grown, MARK * scale * grown);
    let carried = track.speed * (width - 2.0 * PAD).max(0.0);
    // A handle that is a picture of cells (Claude's creature) is the figure itself, on whole pixels, smeared behind itself while it is carried fast:
    // it has no mark to put on a box, no halo of the mark and no speed lines, and it does not grow or shrink under a hand (a cell stays a whole pixel).
    if let Handle::Sprite(figure) = track.shape {
        paint_creature(window, figure, at(origin, handle_x, middle), ink, c.eye, carried);
    } else {
        // A handle carried fast leaves a trail (fading copies of the mark behind it) and thin lines of speed on the side it comes from.
        if drag::trail_strength(carried) > 0.0 {
            let way = carried.signum();
            for copy in drag::trail(carried) {
                match track.logo {
                    Some(path) => {
                        paint_mark(window, mark_at(handle_x - way * copy.back, 1.0), grown, path, faded(ink, copy.alpha), cx);
                    }
                    None => window.paint_quad(fill(mark_square(handle_x - way * copy.back, 0.5), faded(ink, copy.alpha)).corner_radii(px(MARK / 4.0))),
                }
            }
            for line in drag::streaks(carried) {
                let (near, far) = (handle_x - way * line.from, handle_x - way * (line.from + line.length));
                let (left, right) = (near.min(far), near.max(far));
                let (from, to) = if way > 0.0 { (0.0, line.alpha) } else { (line.alpha, 0.0) };
                let fade = linear_gradient(90.0, linear_color_stop(faded(c.glow, from), 0.0), linear_color_stop(faded(c.glow, to), 1.0));
                window.paint_quad(fill(boxed(origin, left, middle + line.dy - 0.5, right - left, 1.0), fade));
            }
        }
        match track.logo {
            Some(path) => {
                // A soft halo of the mark itself: the mark again, bigger and faint, so that its own outline glows and not only the box it stands in.
                for (scale, alpha) in [(1.6_f32, 0.04_f32), (1.3, 0.08)] {
                    paint_mark(window, mark_at(handle_x, scale), grown, path, faded(ink, alpha * (0.6 + 0.4 * gain.min(1.5))), cx);
                }
                // A mark that cannot be drawn (an asset that is not there) leaves the light and the halo, which say nothing wrong.
                paint_mark(window, mark_at(handle_x, 1.0), grown, path, ink, cx);
            }
            None => {
                // An agent with no mark of its own: a bead of the look's colour.
                window.paint_quad(fill(mark_square(handle_x, 0.5), ink).corner_radii(px(MARK / 4.0)));
            }
        }
    }

    // What a landing throws, over everything: the one ring that leaves the handle (over the rows of the card too: the canvas is bigger than the
    // track) and the sparkles round it.
    if let Some(ring) = landing.and_then(arrival::ring) {
        let across = 2.0 * ring.radius;
        let edge = boxed(origin, handle_x - ring.radius, middle - ring.radius, across, across);
        window.paint_quad(quad(edge, px(ring.radius), Hsla { a: 0.0, ..c.glow }, ring.stroke, faded(c.cell_hot, ring.alpha), BorderStyle::Solid));
    }
    // The icons and the kind's own things stand round the handle while the show runs at the top stop. As the handle leaves it they FALL IN, the
    // reverse of what a landing throws (`build73_effort_signatures`, t4): the grid folds back, and they are drawn from the clock as it was, closer to
    // the handle and fainter the less of the grid is left (`pull`, 1 at the top stop and 0 when the grid is gone).
    let standing = match track.show {
        Some(show) if show.alive && at_top => Some((show, 1.0_f32)),
        Some(show) if !show.alive && !at_top && show.cover > 0.0 && show.cover < 1.0 => Some((show, show.cover)),
        _ => None,
    };
    if let Some((show, pull)) = standing {
        let (reach, strength) = (pull, pull * pull);
        let centre = at(origin, handle_x, middle);
        let grammar = sparkles::flavour(show.kind);
        // The icons are the handle's own colour, lightened on a dark scheme (the video's are its peach drawn paler), and cream as they are born.
        let tint = if c.dark { theme::mix(c.mark_on_ground, hsla(0.0, 0.0, 1.0, 1.0), 0.45) } else { c.mark_on_ground };
        let mut dotted = sparkles::dotted_rays(show.seed, show.landed.then_some(show.t), grammar);
        if show.kind == Show::Comet {
            dotted.extend(sparkles::comet_dots(show.seed, show.t));
        }
        for ray in &mut dotted {
            (ray.from, ray.alpha) = (ray.from * reach, ray.alpha * strength);
        }
        paint_dotted(window, centre, &dotted, tint);
        let icons = sparkles::twinklers(show.seed, show.t, show.landed, grammar).into_iter().chain(sparkles::specks(show.seed, show.t, show.landed, grammar));
        for icon in icons {
            let icon = Twinkler { dx: icon.dx * reach, dy: icon.dy * reach, alpha: icon.alpha * strength, ..icon };
            twinkler(window, centre, &icon, theme::mix(tint, c.cell_hot, 0.5 * icon.warm));
        }
        // The kind's own small things (`signatures`) are over the icons: the tint of the icons, the look's hot colour, or white on a dark scheme and
        // the look's hot colour on a light one (white would not be seen there).
        let white = if c.dark { hsla(0.0, 0.0, 1.0, 1.0) } else { c.cell_hot };
        for piece in signatures::things(show.kind, show.seed, show.t, show.landed, width, engine::columns_for(width, PITCH)) {
            let ink = match piece.tone {
                Tone::Tint => tint,
                Tone::Hot => c.cell_hot,
                Tone::White => white,
            };
            let piece = Thing { x: piece.x * reach, y: piece.y * reach, alpha: piece.alpha * strength, ..piece };
            let creature = match track.shape {
                Handle::Sprite(figure) => Some((figure, c.eye)),
                _ => None,
            };
            paint_thing(window, centre, &piece, ink, track.logo, creature, cx);
        }
    }
    if track.halo > 0.0 {
        // A hand is on the handle (or has just let go): a ring of the look's light stands round it, with a soft light inside the ring, so that it is
        // seen to be held; it comes in with the press and goes with the letting go.
        let across = HANDLE + 10.0;
        let halo = boxed(origin, handle_x - across / 2.0, middle - across / 2.0, across, across);
        window.paint_drop_shadows(body, disc, &[cast(faded(c.glow, 0.30 * track.halo), 0.0, 12.0, 3.0)]);
        window.paint_quad(quad(halo, px(across / 2.0), Hsla { a: 0.0, ..c.glow }, 1.5_f32, faded(c.glow, 0.35 * track.halo), BorderStyle::Solid));
    }
}

#[cfg(test)]
thread_local! {
    /// The show that the last frame of the track drew, for the tests that read what was drawn and not only what was asked for.
    static DRAWN: std::cell::Cell<Option<ShowFrame>> = const { std::cell::Cell::new(None) };
    /// The lines of characters that the last frame of the track drew (the test text system lays out no glyphs, so what was drawn is read from here).
    #[cfg(test)]
    static FIELD: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// The lines of characters that the last frame of the track drew, a text for each row: none before the first frame.
#[cfg(test)]
pub fn field_drawn() -> Option<Vec<String>> {
    FIELD.with(|drawn| drawn.borrow().clone())
}

/// The show that the last frame of the track drew: none when that frame drew no grid and no handle at the top stop.
#[cfg(test)]
pub fn drawn() -> Option<ShowFrame> {
    DRAWN.with(|drawn| drawn.get())
}
