//! The track of the card in ONE canvas: the well, the fill, the stops, the cells of the show, the light round the handle, the handle and the
//! agent's mark on it. It is a painter and nothing else: where the handle is, which moment of which show is drawn and the colours are handed
//! in, and the canvas takes no room in the layout, so it cannot push a row or hold one back. A cell is a quad of this canvas and never a view
//! of its own (the show has up to 144 of them: 48 columns of 3).
//!
//! The geometry is in points and is the card's. Every x is worked out from the width the canvas is PAINTED in, so that the stops, the handle and
//! the cells are where the kit's slider maps a press to (it maps over the same box less `PAD` at both ends), whatever width the card was given.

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
/// How high the track is, which is as high as the three rows of cells and the air round them make it.
pub const TRACK_H: f32 = 32.0;
/// The handle's size, and the air between it and the end of the track when it is at an end.
pub const HANDLE: f32 = 24.0;
pub const GAP: f32 = 4.0;
/// How far the first stop and the last are from the ends of the track: the handle's radius and the air, so that the handle at an end is as
/// far from the end as from the top of the track.
pub const PAD: f32 = HANDLE / 2.0 + GAP;
/// How much room each cell of the show takes, and how big the cell is in it.
pub const PITCH: f32 = 8.0;
pub const CELL: f32 = 6.0;

/// Where (from the left end of a track `width` wide, in points) the middle of the handle is at `place`, 0 to 1.
pub fn x_of(place: f32, width: f32) -> f32 {
    PAD + place.clamp(0.0, 1.0) * (width - 2.0 * PAD).max(0.0)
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
    /// The show of the top stop where it is drawn: which, the seed that makes it this pane's, and the time of its clock in seconds (a still
    /// picture of it is the frame of a time that is fixed, `engine::STILL_T`).
    pub show: Option<(Show, u64, f32)>,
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

fn paint(track: &Track, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let origin = bounds.origin;
    let c = &track.colours;
    let radius = px(design::R_CONTROL);
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let middle = height / 2.0;
    let handle_x = x_of(track.place, width);
    let cells = track.show.map(|(show, seed, t)| engine::frame_at(show, seed, t, engine::columns_for(width, PITCH)));

    // The well, and over it either the fill (up to the handle) or, at the top stop, the dark ground that the cells are lit on.
    window.paint_quad(fill(bounds, c.well).corner_radii(radius));
    if cells.is_some() {
        window.paint_quad(fill(bounds, c.show_ground).corner_radii(radius));
    } else if track.place > 0.001 {
        let reach = (handle_x + HANDLE / 2.0 + GAP / 2.0).min(width);
        let span = boxed(origin, 0.0, 0.0, reach, height);
        window.paint_quad(fill(span, linear_gradient(90.0, linear_color_stop(c.fill_from, 0.0), linear_color_stop(c.fill_to, 1.0))).corner_radii(radius));
    }

    if let Some(cells) = &cells {
        // The cells of the show: a grid centred in the track, its rows centred in the height.
        let top = middle - ROWS as f32 * PITCH / 2.0 + (PITCH - CELL) / 2.0;
        let left = (width - cells.cols as f32 * PITCH) / 2.0 + (PITCH - CELL) / 2.0;
        for col in 0..cells.cols {
            for row in 0..ROWS {
                let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
                window.paint_quad(fill(cell, c.cell(cells.at(col, row))).corner_radii(px(1.5)));
            }
        }
        // The light that the hot cells give to what is round them, over the cells and inside the track: the window's own blurred shadow of a
        // box, so that it falls off as light does, two layers of it (a tight one and a wide one) for each cell that glows.
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for col in 0..cells.cols {
                for row in 0..ROWS {
                    let heat = colours::heat(cells.at(col, row));
                    if heat <= 0.02 {
                        continue;
                    }
                    let cell = boxed(origin, left + col as f32 * PITCH, top + row as f32 * PITCH, CELL, CELL);
                    let lights = [
                        BoxShadow { color: faded(c.bloom, 0.46 * heat), offset: point(px(0.0), px(0.0)), blur_radius: px(5.0), spread_radius: px(0.5), inset: false },
                        BoxShadow { color: faded(c.bloom, 0.18 * heat), offset: point(px(0.0), px(0.0)), blur_radius: px(13.0), spread_radius: px(1.5), inset: false },
                    ];
                    window.paint_drop_shadows(cell, Corners::all(px(1.5)), &lights);
                }
            }
        });
    } else {
        // The stops: a dot for each, a tick for the agent's own default. The one under the handle is not drawn.
        for index in 0..track.stops {
            let x = x_of(index as f32 / (track.stops - 1).max(1) as f32, width);
            if (x - handle_x).abs() < HANDLE / 2.0 + 2.0 {
                continue;
            }
            let ink = if x < handle_x { c.dot_on_fill } else { c.dot_on_well };
            let (w, h) = if track.default == Some(index) { (2.0, 10.0) } else { (3.0, 3.0) };
            window.paint_quad(fill(boxed(origin, x - w / 2.0, middle - h / 2.0, w, h), ink).corner_radii(px(1.0)));
        }
    }

    // The handle: the light round it at the top stop (three layers of it, a tight one, a middle one and a wide one, that gain strength with the
    // head's glow), its two shadows, its body with the line round it, and the agent's mark on it. The light and the shadows are the window's own
    // blurred shadows of a box, so that they fall off as light does and are not rings.
    let glow_strength = cells.as_ref().map_or(0.0, |cells| 0.6 + 0.4 * cells.head);
    let round = |across: f32| match track.shape {
        Handle::Disc => px(across / 2.0),
        Handle::Square => px(design::R_SMALL + (across - HANDLE) / 2.0),
    };
    let body = boxed(origin, handle_x - HANDLE / 2.0, middle - HANDLE / 2.0, HANDLE, HANDLE);
    let cast = |color: Hsla, down: f32, blur: f32, spread: f32| BoxShadow { color, offset: point(px(0.0), px(down)), blur_radius: px(blur), spread_radius: px(spread), inset: false };
    if cells.is_some() {
        let lights = [
            cast(faded(c.bloom, 0.66 * glow_strength), 0.0, 6.0, 0.0),
            cast(faded(c.bloom, 0.44 * glow_strength), 0.0, 16.0, 2.0),
            cast(faded(c.bloom, 0.24 * glow_strength), 0.0, 34.0, 6.0),
        ];
        window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &lights);
    }
    window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(hsla(0.0, 0.0, 0.0, 0.34), 1.0, 2.0, 0.0), cast(hsla(0.0, 0.0, 0.0, 0.26), 2.0, 7.0, 0.0)]);
    if track.held {
        // A hand is on the handle: a ring of the look's light stands round it, with a soft light inside the ring, so that it is seen to be held.
        let across = HANDLE + 10.0;
        let halo = boxed(origin, handle_x - across / 2.0, middle - across / 2.0, across, across);
        window.paint_drop_shadows(body, Corners::all(round(HANDLE)), &[cast(faded(c.glow, 0.55), 0.0, 12.0, 3.0)]);
        window.paint_quad(quad(halo, round(across), Hsla { a: 0.0, ..c.glow }, 2.0_f32, faded(c.glow, 0.85), BorderStyle::Solid));
    }
    let line = if cells.is_some() { Hsla { a: 0.0, ..c.handle_ring } } else { c.handle_ring };
    window.paint_quad(quad(body, round(HANDLE), c.handle, 1.0_f32, line, BorderStyle::Solid));
    if let (Some(_), Some(path)) = (&cells, track.logo) {
        let mark = HANDLE * 0.58;
        let place = boxed(origin, handle_x - mark / 2.0, middle - mark / 2.0, mark, mark);
        // A mark that cannot be drawn (an asset that is not there) leaves the plain handle, which says nothing wrong.
        let _ = window.paint_svg(place, SharedString::from(path), None, TransformationMatrix::unit(), c.glyph, cx);
    }
}
