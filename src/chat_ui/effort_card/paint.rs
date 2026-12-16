//! The track of the card in ONE canvas: the rail, the tint that is the filled part of it, the cells of the levels that are on, the stops, the handle (the agent's
//! mark on a plate of the accent) and the light of a held handle. It is a painter and nothing else: where the handle is, which moment of which show is drawn and
//! the colours are handed in, and the canvas takes no room in the layout, so it cannot push a row or hold one back. A cell is a quad of this canvas and never a
//! view of its own (the track has up to 208 of them: 52 columns of 4).
//!
//! The stop that turns thinking off has the rail, the stops and the handle and nothing else: no tint, no cells, so there is nothing at all to move there. Every
//! other level has the tint under the handle and the cells of the agent's own show (`engine`) over it, brighter and faster the higher the level (`CellsFrame`:
//! the brightness is the level's strength and the pace is the clock's, `rhythm`), and a faint copy of them ahead of the handle. No cell stands under the mark or
//! within the air that the handle keeps round it (`plan`), and none leaves the rail: the canvas is `ROOM` points bigger than the track only for the light of a
//! held handle and is never drawn in outside it by anything else.
//!
//! The geometry is in points and is the card's. Every x is worked out from the width the track is PAINTED in, so that the stops, the handle and the cells
//! are where the kit's slider maps a press to (it maps over the same box less `PAD` at both ends), whatever width the card was given.

use super::colours::Colours;
use super::drag;
use super::engine::{self, LEAST_COLS, MOST_COLS, ROWS};
use super::sprite::{self, Cells};
use crate::vendors::effort_look::{Handle, Show, Sprite};
use gpui_kit::{
    App, BorderStyle, Bounds, BoxShadow, Corners, Hsla, IntoElement, Pixels, Point, SharedString, Styled, TransformationMatrix, Window, canvas, fill, hsla, linear_color_stop, linear_gradient,
    point, px, quad, size,
};

/// How wide the card is, and the room it keeps round what is in it.
pub const CARD_W: f32 = 288.0;
pub const CARD_PAD: f32 = 12.0;
/// How high the track is, which is as high as the four rows of cells and the air round them make it (a thin strip, not the 32 that it was).
pub const TRACK_H: f32 = 24.0;
/// The handle's size, and the air between it and the end of the track when it is at an end, which is the air above and under it too (the track is as high as the handle and
/// twice the air) and the air that the rows of cells keep from the track's edges.
pub const HANDLE: f32 = 20.0;
pub const GAP: f32 = 2.0;
/// How far the first stop and the last are from the ends of the track: the handle's radius and the air, so that the handle at an end is as
/// far from the end as from the top of the track.
pub const PAD: f32 = HANDLE / 2.0 + GAP;
/// How much room each cell takes, and how big the cell is in it: a column each 5.5 points and a cell 3.5 points wide, four rows.
pub const PITCH: f32 = 5.5;
pub const CELL: f32 = 3.5;
/// How round the corner of a cell is, in points.
const CELL_RADIUS: f32 = 1.0;
/// How far round the track the canvas reaches on every side: the light of a held handle is cast 12 points out of a ring of 30, which is the most that anything is drawn
/// outside the track.
pub const ROOM: f32 = 16.0;
/// How big the agent's mark is on the plate, in points: the marks are drawn in a box of their own that has some air round the figure, so the plate of 20 points has
/// a good deal of its own round the mark.
pub const MARK: f32 = 13.0;
/// How near to the middle of the handle a cell may stand, as the handle's radius and a point of air: no cell is drawn under the mark or touches the plate.
pub const CLEAR: f32 = HANDLE / 2.0 + 1.0;
/// How much further than the handle's own edge the tint goes, so that the plate stands on it with no gap of rail between.
const TINT_PAST: f32 = 2.0;
/// How wide the dots of the stops are, and how tall and wide the tick that marks the agent's own default is.
const DOT: f32 = 2.8;
const TICK: (f32, f32) = (1.6, TRACK_H - 10.0);

/// Where (from the left end of a track `width` wide, in points) the middle of the handle is at `place`, 0 to 1.
pub fn x_of(place: f32, width: f32) -> f32 {
    PAD + place.clamp(0.0, 1.0) * (width - 2.0 * PAD).max(0.0)
}

/// What the cells of one frame are made of: the agent's show at a moment of its own clock, how strong the level is and how much of the cells there is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellsFrame {
    pub kind: Show,
    /// The number that makes the show this pane's own.
    pub seed: u64,
    /// The moment of the show's clock, in seconds (`engine::STILL_T` where it stands still).
    pub t: f32,
    /// How strong the level is, 0 to 1 (`Stops::strength_at`): the cells are the brighter for it.
    pub strength: f32,
    /// How much of the cells there is, 0 to 1 (`Stops::presence_at`): they come in as the handle leaves the stop that turns thinking off.
    pub presence: f32,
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
    /// The cells where there are any: none at the stop that turns thinking off, and none where the cells are not wanted.
    pub cells: Option<CellsFrame>,
    pub shape: Handle,
    /// The asset path of the agent's mark, which stands on the plate of the handle.
    pub logo: Option<&'static str>,
    /// How fast the handle moves, in places of the track a second (either way): a fast one leaves a trail (`drag`).
    pub speed: f32,
    /// How big the handle is next to its size at rest (smaller while a hand holds it), and how strong the light of a held handle is, 0 to 1.
    pub press: f32,
    pub halo: f32,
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

/// One column of cells: where its middle is (points from the track's left end) and which column of the engine's picture it shows, and whether it stands ahead of the
/// handle (a faint copy of the picture, turned the other way so that its end that is brightest is at the handle too).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub col: usize,
    pub ahead: bool,
}

/// Where the cells of a track `width` points wide stand with the middle of the handle at `handle_x` and `clear` points of air kept round it: the columns that fit
/// the track on a grid centred in it, those behind the handle showing the engine's picture from its far end towards the handle and those ahead of it showing it
/// the other way round, and how many columns the engine's picture is asked for (the room behind the handle and two more under it, so that the head of a show
/// stands at the handle's edge and a track that is narrow keeps a picture of the show).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub cols: usize,
    pub slots: Vec<Slot>,
}

pub fn plan(width: f32, handle_x: f32, clear: f32) -> Plan {
    let count = (width / PITCH).floor().max(0.0) as usize;
    let first = (width - count as f32 * PITCH) / 2.0 + PITCH / 2.0;
    let middle = |index: usize| first + index as f32 * PITCH;
    let behind = (0..count).take_while(|&index| middle(index) < handle_x - clear).count();
    let from = (behind..count).find(|&index| middle(index) > handle_x + clear).unwrap_or(count);
    let cols = (behind + 2).clamp(LEAST_COLS, MOST_COLS);
    let mut slots: Vec<Slot> = (0..behind).map(|index| Slot { x: middle(index), col: index.min(cols - 1), ahead: false }).collect();
    let more = count - from;
    slots.extend((from..count).map(|index| {
        let along = if more > 1 { (index - from) as f32 / (more - 1) as f32 } else { 0.0 };
        Slot { x: middle(index), col: (((1.0 - along) * (cols - 1) as f32).round() as usize).min(cols - 1), ahead: true }
    }));
    Plan { cols, slots }
}

/// Whether a cell whose box is `left`, `top`, `right`, `bottom` (points) stands inside a rail `width` by `height` whose ends are round with `radius`.
fn inside_the_rail(left: f32, top: f32, right: f32, bottom: f32, width: f32, height: f32, radius: f32) -> bool {
    let r = radius.min(height / 2.0);
    // A corner of the cell that is in a round corner of the rail must be in its circle.
    [(left, top), (right, top), (left, bottom), (right, bottom)].into_iter().all(|(x, y)| {
        let (dx, dy) = (if x < r { r - x } else if x > width - r { x - (width - r) } else { 0.0 }, if y < r { r - y } else if y > height - r { y - (height - r) } else { 0.0 });
        dx * dx + dy * dy <= r * r + 1e-3
    })
}

/// How much of the accent a cell has where the light of the show is `light` (0 to 1): behind the handle a little of it where the show is dark and more the higher the
/// level and the brighter the light, and ahead of the handle a faint copy.
pub fn alpha_of(light: f32, strength: f32, ahead: bool) -> f32 {
    let (light, strength) = (light.clamp(0.0, 1.0), strength.clamp(0.0, 1.0));
    if ahead { 0.023 + 0.07 * light } else { ((0.06 + 0.055 * strength) + (0.45 + 0.53 * strength) * light).min(1.0) }
}

/// The tint under the handle, as the alphas of the accent at its far end and under the handle: the rail takes the accent towards the handle and the more of it the
/// higher the level.
pub fn tint_alphas(strength: f32) -> (f32, f32) {
    (0.055, 0.15 + 0.12 * strength.clamp(0.0, 1.0))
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

/// How far from the middle of the handle the air round a creature reaches, in points: half of its width on this display, and the air.
fn creature_clear(figure: &Sprite, scale: f32) -> f32 {
    f32::from(figure.cols) * sprite::cell_pixels(1.0, scale) / scale / 2.0 + 2.0
}

/// The agent's mark (an svg) in `bounds`, stretched by `grown` about its middle. The window makes a picture of an svg for each size it is asked for in whole
/// device pixels, and for a mark with many curves (Codex's) that is a millisecond or more; the handle is pressed and let go, so every frame of that asked for a
/// size that had not been made. Here the window is always asked for the same size, which it keeps, and the stretch is a scale of the picture on its way to the
/// screen, so there is one picture of the mark in all and no frame makes one after the menu has opened.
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

/// What the cells of a frame came to: how many columns of them stood behind the handle and how many ahead of it, the strongest alpha that one of them was drawn
/// with, the least distance of the middle of a cell from the middle of the handle (points; infinite where there was none) and how many quads they were.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Laid {
    pub behind: usize,
    pub ahead: usize,
    pub brightest: f32,
    pub nearest: f32,
    pub quads: usize,
}

impl Default for Laid {
    fn default() -> Self {
        Laid { behind: 0, ahead: 0, brightest: 0.0, nearest: f32::INFINITY, quads: 0 }
    }
}

/// What a frame drew, for the tests that read what was drawn and not only what was asked for.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub cells: Option<CellsFrame>,
    pub laid: Laid,
    pub handle_x: f32,
}

#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::Cell<Option<Drawn>> = const { std::cell::Cell::new(None) };
}

/// What the last frame of the track drew: none before the first one.
#[cfg(test)]
pub fn drawn() -> Option<Drawn> {
    DRAWN.with(std::cell::Cell::get)
}

/// The cells: the tint under the handle and, over it, a cell for each place of the plan, in the accent. They stand inside the rail, never within `clear` of the handle.
fn paint_cells(frame: &CellsFrame, c: &Colours, bounds: Bounds<Pixels>, handle_x: f32, clear: f32, radius: f32, window: &mut Window) -> Laid {
    let origin = bounds.origin;
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let presence = frame.presence.clamp(0.0, 1.0);
    let (strength, places) = (frame.strength, plan(width, handle_x, clear));
    // The tint: from the left end to a little past the handle, the accent a little at the thin end and more at the handle.
    let (thin, thick) = tint_alphas(strength);
    let past = handle_x + (clear + 1.0).max(HANDLE / 2.0 + TINT_PAST);
    let reach = past.min(width);
    let round = px(height / 2.0);
    let corners = Corners { top_left: px(radius), bottom_left: px(radius), top_right: round, bottom_right: round };
    let tint = linear_gradient(90.0, linear_color_stop(faded(c.accent, thin * presence), 0.0), linear_color_stop(faded(c.accent, thick * presence), 1.0));
    window.paint_quad(fill(boxed(origin, 0.0, 0.0, reach, height), tint).corner_radii(corners));
    // The cells: a grid of four rows centred in the height.
    let engine = engine::frame(frame.kind, frame.seed, frame.t, places.cols);
    let top = height / 2.0 - ROWS as f32 * PITCH / 2.0 + (PITCH - CELL) / 2.0;
    let mut laid = Laid::default();
    for slot in &places.slots {
        let left = slot.x - CELL / 2.0;
        let mut any = false;
        for row in 0..ROWS {
            let y = top + row as f32 * PITCH;
            let alpha = alpha_of(engine.at(slot.col, row), strength, slot.ahead) * presence;
            if alpha < 0.012 || !inside_the_rail(left, y, left + CELL, y + CELL, width, height, radius) {
                continue;
            }
            window.paint_quad(fill(boxed(origin, left, y, CELL, CELL), faded(c.accent, alpha)).corner_radii(px(CELL_RADIUS)));
            (any, laid.quads, laid.brightest, laid.nearest) = (true, laid.quads + 1, laid.brightest.max(alpha), laid.nearest.min((slot.x - handle_x).abs()));
        }
        match (any, slot.ahead) {
            (true, true) => laid.ahead += 1,
            (true, false) => laid.behind += 1,
            (false, _) => {}
        }
    }
    laid
}

fn paint(track: &Track, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let origin = bounds.origin;
    let c = &track.colours;
    let radius = crate::design::Form::Control.corner().points();
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let middle = height / 2.0;
    let handle_x = x_of(track.place, width);
    // The air that the handle keeps round it: a creature is wider than a plate.
    let clear = match track.shape {
        Handle::Sprite(figure) => creature_clear(figure, window.scale_factor()).max(CLEAR),
        _ => CLEAR,
    };

    // The rail, and over it the tint and the cells where there are any (the stop that turns thinking off has none).
    window.paint_quad(fill(bounds, c.rail).corner_radii(px(radius)));
    let laid = track.cells.filter(|frame| frame.presence > 0.0).map(|frame| paint_cells(&frame, c, bounds, handle_x, clear, radius, window)).unwrap_or_default();
    #[cfg(test)]
    DRAWN.with(|drawn| drawn.set(Some(Drawn { cells: track.cells, laid, handle_x })));
    #[cfg(not(test))]
    let _ = laid;

    // The stops that are ahead of the handle: a dot for each, a tick for the agent's own default. The ones the handle has passed are under the tint and the cells.
    for index in 0..track.stops {
        let x = x_of(index as f32 / (track.stops - 1).max(1) as f32, width);
        if x < handle_x + clear {
            continue;
        }
        let (w, h) = if track.default == Some(index) { TICK } else { (DOT, DOT) };
        window.paint_quad(fill(boxed(origin, x - w / 2.0, middle - h / 2.0, w, h), c.stop).corner_radii(px(w.min(h) / 2.0)));
    }

    // The handle. A plate of the accent with the agent's mark on it in what reads on the accent, or, for an agent whose mark is a picture of cells, the picture itself in
    // the accent with its eyes in what reads on it. A hand on it makes it smaller (`press`), a carried one leaves a trail (`drag`).
    let grown = track.press;
    let round = |across: f32| match track.shape {
        Handle::Disc => px(across / 2.0),
        Handle::Square => px(crate::design::Form::Chip.corner().points() + (across - HANDLE) / 2.0),
        Handle::Sprite(_) => px(0.0),
    };
    let body = boxed(origin, handle_x - HANDLE * grown / 2.0, middle - HANDLE * grown / 2.0, HANDLE * grown, HANDLE * grown);
    let carried = track.speed * (width - 2.0 * PAD).max(0.0);
    let way = carried.signum();
    if let Handle::Sprite(figure) = track.shape {
        paint_creature(window, figure, at(origin, handle_x, middle), c.accent, c.on_accent, carried);
    } else {
        // A handle carried fast leaves a trail (fading copies of its plate behind it) and thin lines of speed on the side it comes from.
        if drag::trail_strength(carried) > 0.0 {
            for copy in drag::trail(carried) {
                let ghost = boxed(origin, handle_x - way * copy.back - HANDLE * grown / 2.0, middle - HANDLE * grown / 2.0, HANDLE * grown, HANDLE * grown);
                window.paint_quad(fill(ghost, faded(c.accent, copy.alpha)).corner_radii(round(HANDLE * grown)));
            }
            for line in drag::streaks(carried) {
                let (near, far) = (handle_x - way * line.from, handle_x - way * (line.from + line.length));
                let (left, right) = (near.min(far), near.max(far));
                let (from, to) = if way > 0.0 { (0.0, line.alpha) } else { (line.alpha, 0.0) };
                let fade = linear_gradient(90.0, linear_color_stop(faded(c.accent, from), 0.0), linear_color_stop(faded(c.accent, to), 1.0));
                window.paint_quad(fill(boxed(origin, left, middle + line.dy - 0.5, right - left, 1.0), fade));
            }
        }
        window.paint_drop_shadows(body, Corners::all(round(HANDLE * grown)), &[cast(hsla(0.6, 0.4, 0.15, 0.26), 1.0, 3.0, 0.0)]);
        window.paint_quad(fill(body, c.accent).corner_radii(round(HANDLE * grown)));
        window.paint_quad(quad(body, round(HANDLE * grown), Hsla { a: 0.0, ..c.ring }, 0.5_f32, c.ring, BorderStyle::Solid));
        let mark_at = |scale: f32| boxed(origin, handle_x - MARK * scale / 2.0, middle - MARK * scale / 2.0, MARK * scale, MARK * scale);
        match track.logo {
            // A mark that cannot be drawn (an asset that is not there) leaves the plate, which says nothing wrong.
            Some(path) => paint_mark(window, mark_at(1.0), grown, path, c.on_accent, cx),
            // An agent with no mark of its own: a bead on its plate.
            None => window.paint_quad(fill(boxed(origin, handle_x - MARK * grown * 0.3, middle - MARK * grown * 0.3, MARK * grown * 0.6, MARK * grown * 0.6), c.on_accent).corner_radii(px(MARK * 0.15))),
        }
    }
    if track.halo > 0.0 {
        // A hand is on the handle (or has just let go): a ring of the accent stands round it, with a soft light inside the ring, so that it is seen to be held;
        // it comes in with the press and goes with the letting go.
        let across = HANDLE + 10.0;
        let halo = boxed(origin, handle_x - across / 2.0, middle - across / 2.0, across, across);
        window.paint_drop_shadows(body, Corners::all(px(HANDLE * grown / 2.0)), &[cast(faded(c.accent, 0.30 * track.halo), 0.0, 12.0, 3.0)]);
        window.paint_quad(quad(halo, px(across / 2.0), Hsla { a: 0.0, ..c.accent }, 1.5_f32, faded(c.accent, 0.35 * track.halo), BorderStyle::Solid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 264.0;

    #[test]
    fn no_cell_stands_within_the_air_of_the_handle_wherever_the_handle_is_and_none_leaves_the_track() {
        for step in 0..=60 {
            let handle_x = x_of(step as f32 / 60.0, WIDTH);
            let plan = plan(WIDTH, handle_x, CLEAR);
            for slot in &plan.slots {
                assert!((slot.x - handle_x).abs() >= CLEAR, "a cell at {} is within {CLEAR} of a handle at {handle_x}", slot.x);
                assert!(slot.x - CELL / 2.0 >= 0.0 && slot.x + CELL / 2.0 <= WIDTH, "a cell at {} leaves the track", slot.x);
                assert!(slot.col < plan.cols && (LEAST_COLS..=MOST_COLS).contains(&plan.cols), "a column of the picture that there is: {slot:?} of {}", plan.cols);
            }
        }
    }

    #[test]
    fn the_cells_behind_the_handle_show_the_picture_from_its_far_end_and_those_ahead_show_it_turned_so_that_its_bright_end_is_at_the_handle_on_both_sides() {
        let handle_x = x_of(0.6, WIDTH);
        let plan = plan(WIDTH, handle_x, CLEAR);
        let behind: Vec<&Slot> = plan.slots.iter().filter(|slot| !slot.ahead).collect();
        let ahead: Vec<&Slot> = plan.slots.iter().filter(|slot| slot.ahead).collect();
        assert!(behind.len() > 10 && ahead.len() > 10, "{} behind and {} ahead", behind.len(), ahead.len());
        assert!(behind.windows(2).all(|pair| pair[1].col == pair[0].col + 1 && pair[1].x > pair[0].x), "behind: one column of the picture each, from the left");
        assert_eq!(behind[0].col, 0, "the far end of the picture is at the left end of the track");
        assert!(behind.iter().all(|slot| slot.col + 2 <= plan.cols), "the two last columns of the picture are under the handle's air");
        assert!(ahead.windows(2).all(|pair| pair[1].col <= pair[0].col && pair[1].x > pair[0].x), "ahead: the picture is turned, its end that is at the handle is the nearest one");
        assert_eq!(ahead[0].col, plan.cols - 1, "the nearest cell ahead shows the head of the show");
        assert_eq!(ahead[ahead.len() - 1].col, 0, "and the farthest shows the far end");
    }

    #[test]
    fn the_picture_is_asked_for_as_many_columns_as_stand_behind_the_handle_and_two_more_and_never_fewer_than_a_show_needs() {
        let mut last = 0;
        for step in 0..=60 {
            let handle_x = x_of(step as f32 / 60.0, WIDTH);
            let plan = plan(WIDTH, handle_x, CLEAR);
            assert!(plan.cols >= last, "a handle that goes on makes the picture no narrower: {} after {last}", plan.cols);
            last = plan.cols;
            let behind = plan.slots.iter().filter(|slot| !slot.ahead).count();
            assert!(plan.cols == (behind + 2).clamp(LEAST_COLS, MOST_COLS), "{} columns for {behind} behind", plan.cols);
        }
        assert!(last > LEAST_COLS && last <= MOST_COLS, "a handle at the last stop has nearly the whole of the track behind it: {last} columns");
        assert_eq!(plan(WIDTH, x_of(0.0, WIDTH), CLEAR).cols, LEAST_COLS, "a handle at the first stop has the least that makes a picture");
    }

    #[test]
    fn a_creature_that_is_wider_than_a_plate_keeps_more_air_and_the_columns_it_covers_have_no_cell() {
        let handle_x = x_of(0.5, WIDTH);
        let (plate, creature) = (plan(WIDTH, handle_x, CLEAR), plan(WIDTH, handle_x, 18.0));
        assert!(creature.slots.len() < plate.slots.len(), "a wider clearing leaves fewer cells: {} against {}", creature.slots.len(), plate.slots.len());
        assert!(creature.slots.iter().all(|slot| (slot.x - handle_x).abs() >= 18.0));
    }

    #[test]
    fn a_track_that_is_hardly_a_track_has_no_cells_and_no_trouble() {
        for width in [0.0, 10.0, 30.0, 44.0] {
            let plan = plan(width, x_of(0.5, width), CLEAR);
            assert!(plan.slots.iter().all(|slot| slot.x >= 0.0 && slot.x <= width), "{width}: {plan:?}");
        }
    }

    #[test]
    fn a_cell_that_would_leave_the_round_end_of_the_rail_is_not_drawn_and_one_in_its_middle_always_is() {
        let (width, height, radius) = (264.0, TRACK_H, 10.0);
        let top = height / 2.0 - ROWS as f32 * PITCH / 2.0 + (PITCH - CELL) / 2.0;
        assert!(!inside_the_rail(1.0, top, 1.0 + CELL, top + CELL, width, height, radius), "the corner cell of the first column pokes out of the round end");
        assert!(inside_the_rail(1.0, top + PITCH, 1.0 + CELL, top + PITCH + CELL, width, height, radius), "the cell under it does not");
        assert!(inside_the_rail(100.0, top, 100.0 + CELL, top + CELL, width, height, radius), "a cell in the middle of the track is inside");
    }

    #[test]
    fn a_cell_is_brighter_the_higher_the_level_and_the_brighter_the_light_and_ahead_of_the_handle_it_is_faint() {
        for light in [0.0, 0.3, 0.7, 1.0] {
            let mut last = 0.0;
            for step in 1..=10 {
                let now = alpha_of(light, step as f32 / 10.0, false);
                // MENDED to the real fact: at the crest of the light the top levels are all whole (the alpha is held at 1), so a level is brighter than the one under it until it is whole.
                assert!(now >= last && now <= 1.0 && (now > last || now == 1.0), "light {light}: the alpha rises with the level until it is whole: {now} after {last}");
                last = now;
            }
        }
        for strength in [0.2, 0.6, 1.0] {
            let (mut last, mut ahead_last) = (-1.0, -1.0);
            for step in 0..=10 {
                let light = step as f32 / 10.0;
                let (now, ahead) = (alpha_of(light, strength, false), alpha_of(light, strength, true));
                assert!(now > last && ahead > ahead_last, "the alpha rises with the light at level {strength}");
                assert!(ahead < now, "ahead of the handle the copy is fainter than the cell behind it: {ahead} against {now}");
                (last, ahead_last) = (now, ahead);
            }
        }
        let (thin, thick) = tint_alphas(0.5);
        assert!(thin < thick && tint_alphas(1.0).1 > tint_alphas(0.2).1, "the tint is thicker at the handle and with the level");
    }

    #[test]
    fn the_ends_of_the_track_are_the_handles_radius_and_air_from_it() {
        assert_eq!(x_of(0.0, WIDTH), PAD);
        assert_eq!(x_of(1.0, WIDTH), WIDTH - PAD);
        assert_eq!(x_of(-1.0, WIDTH), PAD);
        assert_eq!(x_of(2.0, WIDTH), WIDTH - PAD);
        assert_eq!(x_of(0.5, 10.0), PAD, "a track that is narrower than its pads has the pad");
    }
}
