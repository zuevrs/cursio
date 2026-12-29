//! The ring of a pane whose agent ended out of sight (`build74_pane_motion`, item m2; his `finish_ring`: yes; Tern 0.4.4's "a ring of light closes
//! around its edge" when an agent finishes). When an agent's turn ends (it is done, it asks the person, it failed: the states the rail shows with
//! its dots, `mark::Status`) in a pane that is not in front, or in front but without the keyboard, the pane wears a ring round its own corners, two
//! points thick, in the colour of that dot (`done`, `waiting`, `danger`). It draws itself in from the top left corner round the pane over `DRAW`
//! (Tern's `tnDoneDraw`, .8 s `--out`) the first time it is seen, and then stands still. It goes at once, over `FADE`, when the pane gets the
//! keyboard and when the person comes to a pane that has it already and so sees the end: that is `Pane::attention` being cleared (`sync_focus`,
//! `see_focused`, an answer), the flag that the tab's unseen mark (`bar.rs`) is drawn from, which stays as it is. Tern 0.4.5 has no ring for the pane
//! that has the keyboard, and neither has this: a pane that is looked at never has the flag.
//!
//! It is a sibling that is drawn over the panes (`render_panes`), so the element of a pane is not touched; it is a canvas with no hit box, so it takes
//! no click, and it lies inside the pane's own rounded corners, over its one-point border and the point inside it, where no text is. It asks for a
//! frame only while it draws itself in or fades. Where motion is not wanted (`widgets::moves()`: reduced motion, a scripted run) it is whole when it
//! comes and gone when it goes. Its probe name is `pane-done-ring-ID`.

use super::*;
use crate::design::continuous::{self, Area, Radii};
use crate::design::motion::{Move, ms};
use crate::mark::Status;
use crate::rail;
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, canvas, point};

/// Tiles and the transient outline of an unseen finish use the same state colours.
fn attention_colour(status: Status, theme: Theme) -> Hsla {
    match status {
        Status::Working => theme.text,
        Status::Needs | Status::Limit => theme.waiting,
        Status::Unseen => theme.done,
        Status::Failed => theme.danger,
    }
}

/// Draw the mark above the tile's rim. Keep the ring hollow even when motion is off
/// or the Thread already has a moving live line.
#[allow(clippy::too_many_arguments)]
pub(super) fn tile(
    place: widgets::Place,
    tint: widgets::Tint,
    face: widgets::Face,
    status: Option<Status>,
    theme: Theme,
    colour: bool,
    live_line: bool,
    id: impl Into<ElementId>,
) -> gpui_kit::Div {
    let card = widgets::brand_card_in(place, tint, face, None, colour, theme);
    let Some(status) = status else { return card };
    let ink = attention_colour(status, theme);
    let mark = if status == Status::Working {
        let size = crate::work_motion::Size::of_tile(place.w.min(place.h));
        let id = id.into();
        let turns = widgets::moves() && !live_line;
        let ring = if turns && !widgets::step_mode() {
            widgets::spinner(size.across(), ink, id.clone())
        } else {
            widgets::ring(100.0, size.across(), ink).into_any_element()
        };
        let motion = if turns { "turning" } else { "still" };
        div().absolute().top(px(-size.out())).right(px(-size.out()))
            .child(probe::named(div().flex_none().child(ring), move || format!("work-{motion}-{id}")))
    } else {
        widgets::status_dot(ink)
    };
    div().relative().flex_none().w(px(place.w)).h(px(place.h)).child(card).child(mark)
}

/// How long the ring takes to draw itself in, from the top left corner clockwise, and how it goes: Tern's `tnDoneDraw`.
pub(super) const DRAW: Move = Move { time: ms(800), curve: glide::OUT };
/// How long it takes to go when the pane is seen: the library's short fade.
pub(super) const FADE: Duration = widgets::FADE;
/// How thick the line is, in points.
pub(super) const WIDTH: f32 = 2.0;
/// How far in from the pane's edge the middle of the line lies: the line covers the pane's own border and a point inside it.
pub(super) const INSET: f32 = 1.0;
/// The name of what the rings keep between two frames, in the window's keyed state.
const MEMORY: &str = "pane-ring-memory";

/// What the ring of a pane says, if it has one: the mark of an agent whose turn ended and was not seen (it asks, it failed, it is done), and none
/// for what is at work or has said nothing, or for what was seen.
///
/// A pane that stopped at a limit wears the amber ring of waiting and not the red of a failure (`limit`, `rail::stopped_at_limit`): the person is
/// wanted to wait or to go on with another agent, and nothing is broken.
pub(super) fn ring_status(look: rail::Look, unseen: bool, limit: bool) -> Option<Status> {
    if !unseen {
        return None;
    }
    crate::notify::marks::status_of_stop(look, true, limit).filter(|status| *status != Status::Working)
}

/// The outline of a rectangle `w` by `h` with the continuous corners of `radii` that the card has (`design::continuous`; a corner that has none is sharp), as the points of
/// a line that goes clockwise from the end of its top left corner round to the same point: it is closed (the last point is the first). Sizes that are not finite or are not
/// room for a line give nothing, and a radius that does not fit is made to.
fn outline(w: f32, h: f32, radii: Radii) -> Vec<(f32, f32)> {
    if !(w.is_finite() && h.is_finite()) || w < 1.0 || h < 1.0 {
        return Vec::new();
    }
    let mut points = continuous::outline(Area::new(0.0, 0.0, w, h), radii);
    if let Some(&first) = points.first() {
        points.push(first);
    }
    points
}

/// `trace_round` for a card that is round at all four corners by `r`.
#[cfg(test)]
pub(super) fn trace(w: f32, h: f32, r: f32, drawn: f32) -> Vec<(f32, f32)> {
    trace_round(w, h, Radii::all(r), drawn)
}

/// The part of the ring that is drawn when `drawn` (0 to 1) of its way round is: the points of the outline from its start, the last of them where
/// the way ends. Nothing for 0 (and for what is not a number), the closed outline for 1 and for more.
pub(super) fn trace_round(w: f32, h: f32, radii: Radii, drawn: f32) -> Vec<(f32, f32)> {
    let all = outline(w, h, radii);
    let drawn = if drawn.is_nan() { 0.0 } else { drawn.clamp(0.0, 1.0) };
    if all.len() < 2 || drawn <= 0.0 {
        return Vec::new();
    }
    if drawn >= 1.0 {
        return all;
    }
    let length = |a: (f32, f32), b: (f32, f32)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f32 = all.windows(2).map(|pair| length(pair[0], pair[1])).sum();
    let mut left = total * drawn;
    let mut out = vec![all[0]];
    for pair in all.windows(2) {
        let piece = length(pair[0], pair[1]);
        if piece >= left {
            let t = if piece > 0.0 { left / piece } else { 0.0 };
            out.push((pair[0].0 + (pair[1].0 - pair[0].0) * t, pair[0].1 + (pair[1].1 - pair[0].1) * t));
            return out;
        }
        left -= piece;
        out.push(pair[1]);
    }
    out
}

/// A ring as it is to be drawn on a frame: whose it is, the mark it says, how far round it is drawn (0 to 1) and how clear (1, then 0 as it goes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    pub(super) pane: PaneId,
    pub(super) status: Status,
    pub(super) drawn: f32,
    pub(super) clear: f32,
}

struct Ring {
    pane: PaneId,
    status: Status,
    /// The first frame it was in view: the drawing in goes from here, so a ring that came while its tab was behind another is drawn in when it is seen.
    began: Option<Instant>,
    /// The frame it was no longer wanted at: the fade goes from here, with the ring as far round as it was.
    ending: Option<Instant>,
}

/// What the rings keep between two frames: in the window's keyed state, so that the workspace has no field for it.
#[derive(Default)]
pub(super) struct RingMemory {
    rings: Vec<Ring>,
}

impl RingMemory {
    /// Looks at a frame. `wanted` is each pane that is to wear a ring now, with its mark, and `in_view` the panes that are drawn. A pane that is no
    /// longer wanted begins to fade (or is gone at once where motion is not wanted), and one that is wanted again while it fades has a new ring.
    pub(super) fn look(&mut self, wanted: &[(PaneId, Status)], in_view: &[PaneId], now: Instant, moves: bool) {
        for ring in &mut self.rings {
            match wanted.iter().find(|(pane, _)| *pane == ring.pane) {
                Some((_, status)) if ring.ending.is_none() => ring.status = *status,
                Some(_) => {}
                None if ring.ending.is_none() => ring.ending = Some(now),
                None => {}
            }
        }
        self.rings.retain(|ring| ring.ending.is_none() || wanted.iter().all(|(pane, _)| *pane != ring.pane));
        for (pane, status) in wanted {
            if self.rings.iter().all(|ring| ring.pane != *pane) {
                self.rings.push(Ring { pane: *pane, status: *status, began: None, ending: None });
            }
        }
        for ring in &mut self.rings {
            if ring.began.is_none() && in_view.contains(&ring.pane) {
                ring.began = Some(now);
            }
        }
        self.rings.retain(|ring| match ring.ending {
            None => true,
            Some(since) => moves && now.saturating_duration_since(since) < FADE,
        });
    }

    /// The rings of the panes that are in view, as they are drawn at `now`.
    pub(super) fn shapes(&self, now: Instant, moves: bool, in_view: &[PaneId]) -> Vec<Shape> {
        self.rings
            .iter()
            .filter(|ring| in_view.contains(&ring.pane))
            .filter_map(|ring| {
                let began = ring.began?;
                let (drawn, clear) = if !moves {
                    (1.0, 1.0)
                } else {
                    // A ring that is going stays as far round as it had got.
                    let at = ring.ending.unwrap_or(now).saturating_duration_since(began).min(DRAW.time);
                    let clear = ring.ending.map_or(1.0, |since| 1.0 - (now.saturating_duration_since(since).as_secs_f32() / FADE.as_secs_f32()).min(1.0));
                    (glide::along(DRAW, at), clear)
                };
                // A ring that is going and was not drawn at all has nothing to fade.
                let worth = clear > 0.0 && (drawn > 0.0 || ring.ending.is_none());
                worth.then_some(Shape { pane: ring.pane, status: ring.status, drawn: drawn.clamp(0.0, 1.0), clear })
            })
            .collect()
    }

    /// Whether a frame is to be asked for after the frame at `now`: while a ring in view draws itself in or fades, and never where motion is not
    /// wanted or the clock is stepped by hand (it draws the frames it wants).
    pub(super) fn animating(&self, now: Instant, moves: bool, stepped: bool, in_view: &[PaneId]) -> bool {
        moves
            && !stepped
            && self
                .rings
                .iter()
                .filter(|ring| in_view.contains(&ring.pane))
                .any(|ring| ring.ending.is_some() || ring.began.is_some_and(|began| now.saturating_duration_since(began) < DRAW.time))
    }

    /// How many rings are kept, in view or not: what a test reads to know that none is left behind.
    #[cfg(test)]
    pub(super) fn kept(&self) -> usize {
        self.rings.len()
    }
}

#[cfg(test)]
thread_local! {
    /// The rings of the last frame that was drawn on this thread. What a window keeps for its frames is out of a test's reach (a test is never
    /// inside a frame), and a window is one thread, so there is one list for each app.
    static LAST_FRAME: std::cell::RefCell<Vec<Shape>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the last frame drew: each ring, how far round it is and how clear. What a test reads after it has drawn a frame.
#[cfg(test)]
pub(super) fn last_frame() -> Vec<Shape> {
    LAST_FRAME.with(|last| last.borrow().clone())
}

/// The line of a ring that is `drawn` (0 to 1) of its way round the pane whose rectangle is `bounds`, round at the corners `radii`: the points that `paint` takes the path through,
/// in the real points of the window.
///
/// `bounds` is in real points (the canvas is given the box of a div that `scale::px` made real) and `radii` are in design points, as the card's are, so the outline is traced in design points,
/// where its sides and its corners are one unit, and each point is made real once, when it is put in the pane. That is not `scale::px`, which keeps a length of a point and a half or less as it is
/// and rounds the rest to the half point: right for the edge of a box, and a kink in a corner that is traced a point at a time. The middle of the line lies `INSET` real points in from every
/// edge: where the top and the left of it always were, and the right side and the foot are put as far in.
pub(super) fn line(bounds: Bounds<Pixels>, drawn: f32, radii: Radii) -> Vec<(f32, f32)> {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width) - 2.0 * INSET, f32::from(bounds.size.height) - 2.0 * INSET);
    let factor = crate::scale::factor();
    trace_round(crate::scale::design(w), crate::scale::design(h), radii, drawn)
        .into_iter()
        .map(|(x, y)| (left + (INSET + x * factor), top + (INSET + y * factor)))
        .collect()
}

/// Paints the ring of `shape` inside `bounds`, the pane's rectangle, round at the corners `radii` (those of the ring, `Workspace::ring_radii`).
fn paint(bounds: Bounds<Pixels>, shape: Shape, colour: Hsla, radii: Radii, window: &mut Window) {
    let mut points = line(bounds, shape.drawn, radii);
    let whole = shape.drawn >= 1.0;
    if whole {
        // The closed outline ends where it begins, and the path is closed by saying so, so that the line has no loose end there.
        points.pop();
    }
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(px(WIDTH));
    for (ix, &(x, y)) in points.iter().enumerate() {
        let at = point(crate::scale::raw(x), crate::scale::raw(y));
        if ix == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if whole {
        path.close();
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

impl Workspace {
    /// The corners of the ring of the pane `id`: those of its card (`card_radii`: round at all four, or on a sheet only at the corners that are the sheet's), each less by the point
    /// that the line lies inside the card's edge, so that the ring is on the card's own edge and bends where the card does.
    pub(super) fn ring_radii(&self, id: PaneId) -> Radii {
        self.card_radii(id).less(INSET)
    }

    /// The panes that are to wear a ring: an agent's, with its turn ended and not looked at (`Pane::attention`), in the mark that the rail gives it.
    /// A shell that rang is not an agent that finished, and has none. The panes of every tab are looked at, so that a ring that comes while its tab
    /// is behind another is there, whole, when the tab comes to the front.
    pub(super) fn ring_wants(&self, cx: &mut Context<Self>) -> Vec<(PaneId, Status)> {
        if self.panes.values().all(|pane| !pane.attention) {
            return Vec::new();
        }
        let agents = self.agents(cx);
        let mut wanted: Vec<(PaneId, Status)> = self
            .panes
            .iter()
            .filter(|(id, pane)| pane.attention && agents.iter().any(|agent| agent.key == (self.machine.clone(), **id)))
            .filter_map(|(id, _)| {
                let badge = self.badges(&[*id], &agents).into_iter().next()?;
                ring_status(badge.look, badge.unseen, badge.limit).map(|status| (*id, status))
            })
            .collect();
        wanted.sort_unstable_by_key(|(id, _)| *id);
        wanted
    }

    /// The rings of the panes that are drawn, as elements for the layer that holds the panes, over them. `panes` is each pane that is drawn with
    /// the rectangle it is in now (a pane that is in a box on its way has the box's).
    pub(super) fn render_rings(&self, panes: &[(PaneId, Rect)], window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        probe::forget_named("pane-done-ring-");
        let wanted = self.ring_wants(cx);
        let memory = window.use_keyed_state((MEMORY, cx.entity_id()), cx, |_, _| RingMemory::default());
        let (now, moves) = (widgets::now(), widgets::moves());
        let in_view: Vec<PaneId> = panes.iter().map(|(id, _)| *id).collect();
        memory.update(cx, |memory, _| memory.look(&wanted, &in_view, now, moves));
        let memory = memory.read(cx);
        let shapes = memory.shapes(now, moves, &in_view);
        if memory.animating(now, moves, widgets::step_mode(), &in_view) {
            window.request_animation_frame();
        }
        #[cfg(test)]
        LAST_FRAME.with(|last| *last.borrow_mut() = shapes.clone());
        let theme = self.theme;
        // The memory above goes on while the Board is in front; the rings are not drawn, for one round a card would stand alone in the row over the Board.
        let covered = self.overview.is_some();
        shapes
            .into_iter()
            .filter_map(|shape| {
                if covered {
                    return None;
                }
                let rect = panes.iter().find(|(id, _)| *id == shape.pane)?.1;
                let colour = attention_colour(shape.status, theme).opacity(shape.clear);
                let pane = shape.pane;
                let radii = self.ring_radii(pane);
                // No id and no listener: the ring has no hit box, and a press on it is a press on the pane.
                let ring = div()
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .child(canvas(|_, _, _| {}, move |bounds, (), window, _| paint(bounds, shape, colour, radii, window)).absolute().size_full());
                Some(probe::named(ring, move || format!("pane-done-ring-{pane}")).into_any_element())
            })
            .collect()
    }
}
