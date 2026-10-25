//! The track of the card in ONE canvas: the well, the fill, the stops, the cells of the show, the light round the handle, the handle and the
//! agent's mark on it. It is a painter and nothing else: where the handle is, which moment of which show is drawn and the colours are handed
//! in, and the canvas takes no room in the layout, so it cannot push a row or hold one back. A cell is a quad of this canvas and never a view
//! of its own (the show has up to 192 of them: 48 columns of 4).
//!
//! The geometry is in points and is the card's. Every x is worked out from the width the canvas is PAINTED in, so that the stops, the handle and
//! the cells are where the kit's slider maps a press to (it maps over the same box less `PAD` at both ends), whatever width the card was given.

use super::arrival;
use super::colours::{self, Colours};
use super::engine::{self, ROWS};
use crate::design;
use crate::vendors::effort_look::{Handle, Show};
use gpui_kit::{
    App, Bounds, BorderStyle, BoxShadow, ContentMask, Corners, Hsla, IntoElement, Pixels, Point, SharedString, Styled, TransformationMatrix, Window, canvas,
    fill, hsla, linear_color_stop, linear_gradient, point, px, quad, size,
};

/// How wide the card is, and the room it keeps round what is in it.
pub const CARD_W: f32 = 288.0;
pub const CARD_PAD: f32 = 12.0;
/// How high the track is, which is as high as the four rows of cells and the air round them make it.
pub const TRACK_H: f32 = 32.0;
/// The handle's size, and the air between it and the end of the track when it is at an end.
pub const HANDLE: f32 = 24.0;
pub const GAP: f32 = 4.0;
/// How far the first stop and the last are from the ends of the track: the handle's radius and the air, so that the handle at an end is as
/// far from the end as from the top of the track.
pub const PAD: f32 = HANDLE / 2.0 + GAP;
/// How much room each cell of the show takes, and how big the cell is in it.
pub const PITCH: f32 = 6.0;
pub const CELL: f32 = 4.0;
/// How round the corner of a cell is, in points.
const CELL_RADIUS: f32 = 1.2;
/// The handle is at the top stop from this place on (0 the first stop, 1 the last): the light round it, the agent's mark on it and the grid are the
/// top stop's.
pub const TOP_FROM: f32 = 0.999;
/// How far behind the front of a sweep the glow of it trails over the grid.
const TRAIL: f32 = 22.0;
/// How far above and below the track, and to the sides of it, what an arrival throws (the ring, the sparks) is drawn: the room of the card round the track.
const ARRIVAL_ROOM: f32 = 18.0;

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
    /// Seconds since the handle came to the top stop by a move that was seen, while the burst, the ring and the sparks of an arrival last.
    pub arrival: Option<f32>,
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
    /// The asset path of the agent's mark, which stands on the handle at the top stop.
    pub logo: Option<&'static str>,
    /// Whether a hand is on the handle: a thin ring of light stands round it.
    pub held: bool,
}

/// The canvas that paints `track`, as big as the box it is put in.
pub fn track(track: Track) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, cx| paint(&track, bounds, window, cx)).absolute().top_0().left_0().size_full()
}

/// `c` with its alpha taken to `alpha` of what it was.
fn faded(c: Hsla, alpha: f32) -> Hsla {
    Hsla { a: c.a * alpha, ..c }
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

/// The grid of the show in `bounds`, which is the whole track: the ground the cells are lit on, a cell for each light of `cells`, and over them
/// the light that the hot cells give to what is round them (the window's own blurred shadow of a box, two layers of it for each cell that
/// glows, kept inside the track). A sweep that has brought in only some of the grid clips this with a content mask.
fn grid(cells: &engine::Cells, c: &Colours, bounds: Bounds<Pixels>, window: &mut Window) {
    let origin = bounds.origin;
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    window.paint_quad(fill(bounds, c.show_ground).corner_radii(px(design::R_CONTROL)));
    // The cells: a grid centred in the track, its rows centred in the height.
    let top = height / 2.0 - ROWS as f32 * PITCH / 2.0 + (PITCH - CELL) / 2.0;
    let left = (width - cells.cols as f32 * PITCH) / 2.0 + (PITCH - CELL) / 2.0;
    for col in 0..cells.cols {
        for row in 0..ROWS {
            let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
            window.paint_quad(fill(cell, c.cell(cells.at(col, row))).corner_radii(px(CELL_RADIUS)));
        }
    }
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for col in 0..cells.cols {
            for row in 0..ROWS {
                let heat = colours::heat(cells.at(col, row));
                if heat <= 0.02 {
                    continue;
                }
                let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
                let lights = [cast(faded(c.bloom, 0.46 * heat), 0.0, 4.0, 0.5), cast(faded(c.bloom, 0.18 * heat), 0.0, 11.0, 1.5)];
                window.paint_drop_shadows(cell, Corners::all(px(CELL_RADIUS)), &lights);
            }
        }
    });
}

/// The front of a sweep, `cover` of the way across the track: a bright line with a light on both sides of it and a glow that trails behind it
/// over the grid. It is strongest in the middle of a sweep and gone at both ends of it, so that nothing is left standing where the sweep is done.
fn front_of_sweep(c: &Colours, bounds: Bounds<Pixels>, cover: f32, window: &mut Window) {
    let origin = bounds.origin;
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let front = width * (1.0 - cover);
    let strength = (cover.min(1.0 - cover) * 6.0).min(1.0);
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let trail = boxed(origin, front, 0.0, TRAIL.min(width - front), height);
        let glow = linear_gradient(90.0, linear_color_stop(faded(c.bloom, 0.45 * strength), 0.0), linear_color_stop(faded(c.bloom, 0.0), 1.0));
        window.paint_quad(fill(trail, glow));
        let line = boxed(origin, front - 0.75, 3.0, 1.5, height - 6.0);
        window.paint_drop_shadows(line, Corners::all(px(0.75)), &[cast(faded(c.bloom, 0.7 * strength), 0.0, 10.0, 1.0)]);
        window.paint_quad(fill(line, faded(c.cell_hot, 0.95 * strength)).corner_radii(px(0.75)));
    });
}

fn paint(track: &Track, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    #[cfg(test)]
    DRAWN.with(|drawn| drawn.set(track.show));
    let origin = bounds.origin;
    let c = &track.colours;
    let radius = px(design::R_CONTROL);
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let middle = height / 2.0;
    let handle_x = x_of(track.place, width);
    // The handle is at the top stop whether the grid has come in yet or not (a sweep brings it in after the handle came, and takes it out after
    // the handle has gone): the light round the handle and the agent's mark on it are the top stop's, and the grid is as much of the track as it covers.
    let at_top = track.place >= TOP_FROM;
    let cover = track.show.map_or(0.0, |show| show.cover.clamp(0.0, 1.0));
    let cells = track.show.map(|show| engine::frame(show.kind, show.seed, show.t, engine::columns_for(width, PITCH)));
    let front = width * (1.0 - cover);

    // The well, and over it the fill (up to the handle) where the grid does not cover it.
    window.paint_quad(fill(bounds, c.well).corner_radii(radius));
    if cover < 1.0 {
        if track.place > 0.001 {
            let reach = (handle_x + HANDLE / 2.0 + GAP / 2.0).min(width);
            let span = boxed(origin, 0.0, 0.0, reach, height);
            window.paint_quad(fill(span, linear_gradient(90.0, linear_color_stop(c.fill_from, 0.0), linear_color_stop(c.fill_to, 1.0))).corner_radii(radius));
        }
        // The stops: a dot for each, a tick for the agent's own default. The one under the handle is not drawn, nor one that the grid has reached.
        for index in 0..track.stops {
            let x = x_of(index as f32 / (track.stops - 1).max(1) as f32, width);
            if (x - handle_x).abs() < HANDLE / 2.0 + 2.0 || x > front {
                continue;
            }
            let ink = if x < handle_x { c.dot_on_fill } else { c.dot_on_well };
            let (w, h) = if track.default == Some(index) { (2.0, 10.0) } else { (3.0, 3.0) };
            window.paint_quad(fill(boxed(origin, x - w / 2.0, middle - h / 2.0, w, h), ink).corner_radii(px(1.0)));
        }
    }

    // The grid: all of the track at rest, and from the front of a sweep to the handle's end while one runs.
    if let (Some(cells), true) = (&cells, cover > 0.0) {
        if cover >= 1.0 {
            grid(cells, c, bounds, window);
        } else {
            window.with_content_mask(Some(ContentMask { bounds: boxed(origin, front, 0.0, width - front, height) }), |window| grid(cells, c, bounds, window));
            front_of_sweep(c, bounds, cover, window);
        }
    }

    // The handle: the light round it at the top stop (three layers of it, a tight one, a middle one and a wide one, that gain strength with the
    // head's glow), its two shadows, its body with the line round it, and the agent's mark on it. The light and the shadows are the window's own
    // blurred shadows of a box, so that they fall off as light does and are not rings.
    let round = |across: f32| match track.shape {
        Handle::Disc => px(across / 2.0),
        Handle::Square => px(design::R_SMALL + (across - HANDLE) / 2.0),
    };
    let body = boxed(origin, handle_x - HANDLE / 2.0, middle - HANDLE / 2.0, HANDLE, HANDLE);
    let arrived = track.show.and_then(|show| show.arrival).filter(|_| at_top);
    if at_top {
        let strength = cells.as_ref().map_or(0.0, |cells| 0.6 + 0.4 * cells.head);
        let lights = [cast(faded(c.bloom, 0.66 * strength), 0.0, 6.0, 0.0), cast(faded(c.bloom, 0.44 * strength), 0.0, 16.0, 2.0), cast(faded(c.bloom, 0.24 * strength), 0.0, 34.0, 6.0)];
        window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &lights);
        // The burst of an arrival: more light of the same kind, a white-hot core and a wide halo, that dies away in a few tenths of a second.
        let burst = arrived.map_or(0.0, arrival::flash);
        if burst > 0.0 {
            window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(faded(c.cell_hot, 0.5 * burst), 0.0, 8.0, 2.0), cast(faded(c.bloom, 0.8 * burst), 0.0, 24.0, 8.0)]);
        }
    }
    window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(hsla(0.0, 0.0, 0.0, 0.34), 1.0, 2.0, 0.0), cast(hsla(0.0, 0.0, 0.0, 0.26), 2.0, 7.0, 0.0)]);
    if let (Some(since), Some(show)) = (arrived, track.show) {
        // The ring that leaves the handle and thins as it goes, and the sparks that fly off to the track's side: the room of the card round the
        // track is theirs, and nothing is drawn beyond it.
        let room = Bounds::new(at(origin, -ARRIVAL_ROOM, -ARRIVAL_ROOM), size(px(width + 2.0 * ARRIVAL_ROOM), px(height + 2.0 * ARRIVAL_ROOM)));
        window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
            if let Some(ring) = arrival::ring(since) {
                let across = HANDLE + 2.0 * ring.reach;
                let edge = boxed(origin, handle_x - across / 2.0, middle - across / 2.0, across, across);
                window.paint_quad(quad(edge, round(across), Hsla { a: 0.0, ..c.glow }, 1.5_f32, faded(c.cell_hot, 0.6 * ring.alpha), BorderStyle::Solid));
            }
            for spark in arrival::sparks(show.seed, since) {
                let one = boxed(origin, handle_x + spark.dx - spark.size / 2.0, middle + spark.dy - spark.size / 2.0, spark.size, spark.size);
                window.paint_quad(fill(one, faded(c.cell_hot, spark.alpha)).corner_radii(px(spark.size / 2.0)));
            }
        });
    }
    if track.held {
        // A hand is on the handle: a ring of the look's light stands round it, with a soft light inside the ring, so that it is seen to be held.
        let across = HANDLE + 10.0;
        let halo = boxed(origin, handle_x - across / 2.0, middle - across / 2.0, across, across);
        window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(faded(c.glow, 0.55), 0.0, 12.0, 3.0)]);
        window.paint_quad(quad(halo, round(across), Hsla { a: 0.0, ..c.glow }, 2.0_f32, faded(c.glow, 0.85), BorderStyle::Solid));
    }
    let line = if at_top { Hsla { a: 0.0, ..c.handle_ring } } else { c.handle_ring };
    window.paint_quad(quad(body, round(HANDLE), c.handle, 1.0_f32, line, BorderStyle::Solid));
    if let (true, Some(path)) = (at_top, track.logo) {
        let mark = HANDLE * 0.58;
        let place = boxed(origin, handle_x - mark / 2.0, middle - mark / 2.0, mark, mark);
        // A mark that cannot be drawn (an asset that is not there) leaves the plain handle, which says nothing wrong.
        let _ = window.paint_svg(place, SharedString::from(path), None, TransformationMatrix::unit(), c.glyph, cx);
    }
}

#[cfg(test)]
thread_local! {
    /// The show that the last frame of the track drew, for the tests that read what was drawn and not only what was asked for.
    static DRAWN: std::cell::Cell<Option<ShowFrame>> = const { std::cell::Cell::new(None) };
}

/// The show that the last frame of the track drew: none when that frame drew no grid and no handle at the top stop.
#[cfg(test)]
pub fn drawn() -> Option<ShowFrame> {
    DRAWN.with(|drawn| drawn.get())
}
