//! The split that moves and the room that a closed pane leaves (`build74_pane_motion`, item m1; his `split_motion`: yes; Tern's "a new card buds
//! out of the old one and the two pull apart, a closed card melts into its neighbour"). With motion wanted (`widgets::moves()`) a split does
//! not put the new pane in its place on the next frame: the new pane is a box that grows out of the old one's far edge (a strip with no
//! width, or no height, at the edge that its place is at) while the old pane's box shrinks to what is left of it, and when a pane is closed
//! its neighbour's box grows into the room that was freed. Both take `SPLIT_TIME`, the zoom's own time, and are the same kind of box as the
//! zoom's (`zoom.rs`: the pane inside it is already the size it will be, at the box's top left corner, so its program is told its size once and
//! not on every frame). The closed pane's program ends at once; only the room moves.
//!
//! The memory is a few lines of arithmetic on what two frames drew (`SplitMemory::look`), kept in the window's keyed state so that the
//! workspace has no field for it. It looks at the SET of panes that are drawn: a pane that came with no pane gone is a split, a pane gone with
//! none come is a close, and both at once (a Terminal swapped for a Thread, or the other way) moves nothing. The same set again (a window that
//! is made larger, a divider that is dragged, a file read beside a Thread) is never a run: the layout moves those by itself, and a run that is on
//! ends in the layout of the frame it is drawn in, so a window resized on the way ends right. A zoom that came or went is the zoom's, and another
//! tab in front drops the run (`ZoomMemory::look` does the same). Where a second split comes while the first is on, the second begins from where
//! the first has got to: each frame remembers where its panes were SHOWN, not only where the layout put them.

use super::zoom::{ZOOM_TIME, eased_rect};
use super::*;

/// How long a split or a close takes. The zoom's time and not a number of its own: a split, a close and a zoom are one kind of move of the
/// same cards, and Tern's is a fifth of a second for all of them, so a change of the zoom's time is a change of this one.
pub(super) const SPLIT_TIME: Duration = ZOOM_TIME;

/// How far two edges may be apart (in points) and still be one edge: the sums of the layout's floats are not exact.
const EDGE: f32 = 0.5;

type Panes = Vec<(PaneId, Rect)>;

/// What the last frame drew: the tab and its zoom, where the layout put each pane, and where each was shown (the same, but for the panes of a
/// run that is on).
struct Frame {
    tab: u64,
    zoomed: Option<PaneId>,
    drawn: Panes,
    shown: Panes,
}

/// A run that is on: when it began on the motion clock, and where each pane that moves was shown before it.
struct Run {
    began: Instant,
    from: Panes,
}

/// A pane that is in a box on its way: the box now, and the rectangle the pane is going to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slide {
    pub(super) pane: PaneId,
    pub(super) at: Rect,
    pub(super) to: Rect,
}

/// What the move of a split or a close keeps between two frames.
#[derive(Default)]
pub(super) struct SplitMemory {
    last: Option<Frame>,
    run: Option<Run>,
    runs: u64,
}

/// Whether `inner` lies in `outer`, to the edge.
fn holds(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x - EDGE
        && inner.y >= outer.y - EDGE
        && inner.x + inner.w <= outer.x + outer.w + EDGE
        && inner.y + inner.h <= outer.y + outer.h + EDGE
}

/// Where a new pane at `new` comes from: a strip with no width (or no height) at the edge of the pane that it was cut out of, on the side that
/// its place is on. `parent` is the old pane's rectangle as it was SHOWN, and `kept` what the old pane has left now. A pane that stands in
/// neither of the two ways (a place that is not beside the old pane, a tree that was dealt out again) has no edge to come out of and comes whole.
fn bud(parent: Rect, kept: Rect, new: Rect) -> Option<Rect> {
    let beside = (new.y - kept.y).abs() < EDGE && (new.h - kept.h).abs() < EDGE;
    let below = (new.x - kept.x).abs() < EDGE && (new.w - kept.w).abs() < EDGE;
    if beside && new.x > kept.x {
        Some(Rect::new(parent.x + parent.w, parent.y, 0.0, parent.h))
    } else if beside {
        Some(Rect::new(parent.x, parent.y, 0.0, parent.h))
    } else if below && new.y > kept.y {
        Some(Rect::new(parent.x, parent.y + parent.h, parent.w, 0.0))
    } else if below {
        Some(Rect::new(parent.x, parent.y, parent.w, 0.0))
    } else {
        None
    }
}

/// The panes that move when `panes` is drawn after `was`, each with where it comes from: None when the same panes are drawn (or one was
/// swapped for another), and so no run.
fn begin(was: &Frame, panes: &[(PaneId, Rect)]) -> Option<Panes> {
    let known = |id: PaneId| was.drawn.iter().any(|(drawn, _)| *drawn == id);
    let appeared: Vec<&(PaneId, Rect)> = panes.iter().filter(|(id, _)| !known(*id)).collect();
    let gone = was.drawn.iter().any(|(id, _)| panes.iter().all(|(now, _)| now != id));
    // Neither a pane that came nor one that went is the same set drawn again; both at once is one swapped for another.
    if appeared.is_empty() != gone {
        return None;
    }
    let shown_of = |id: PaneId| was.shown.iter().find(|(shown, _)| *shown == id).map(|(_, rect)| *rect);
    let mut from = Panes::new();
    // The panes that stood there before go from where they were shown to where they are to be (the neighbour of a closed pane grows, the old
    // pane of a split shrinks).
    for (id, rect) in panes {
        if let Some(shown) = shown_of(*id).filter(|shown| shown != rect) {
            from.push((*id, shown));
        }
    }
    for (id, rect) in appeared {
        let parent = was.drawn.iter().find(|(_, drawn)| holds(*drawn, *rect));
        let edge = parent.and_then(|(parent, _)| {
            let kept = panes.iter().find(|(now, _)| now == parent)?.1;
            bud(shown_of(*parent)?, kept, *rect)
        });
        if let Some(edge) = edge {
            from.push((*id, edge));
        }
    }
    (!from.is_empty()).then_some(from)
}

/// Whether another frame is to be asked for after `slides` were drawn: while a box is on its way, and never in a run that moves the clock by hand
/// (it draws the frames it wants). A tab at rest, and a run that is over, ask for none.
pub(super) fn asks_for_frame(slides: &[Slide], stepped: bool) -> bool {
    !slides.is_empty() && !stepped
}

impl SplitMemory {
    /// Looks at a frame of the tab in front. A run begins when the set of panes that are drawn is not the one of the frame before (`begin`),
    /// and a run is dropped when it is over, when another tab is in front, and when a zoom came or went (the zoom moves the panes then).
    pub(super) fn look(&mut self, tab: u64, zoomed: Option<PaneId>, panes: &[(PaneId, Rect)], now: Instant) {
        if self.run.as_ref().is_some_and(|run| now.saturating_duration_since(run.began) >= SPLIT_TIME) {
            self.run = None;
        }
        match self.last.take() {
            Some(was) if was.tab == tab && was.zoomed == zoomed => {
                if let Some(from) = begin(&was, panes) {
                    self.runs += 1;
                    self.run = Some(Run { began: now, from });
                }
            }
            _ => self.run = None,
        }
        let shown = panes.iter().map(|(id, rect)| (*id, self.at(*id, *rect, now))).collect();
        self.last = Some(Frame { tab, zoomed, drawn: panes.to_vec(), shown });
    }

    /// Where `pane` is shown at `now` when the layout puts it at `to`: on its way from where it was shown before the run, or at `to`.
    fn at(&self, pane: PaneId, to: Rect, now: Instant) -> Rect {
        let Some(run) = &self.run else {
            return to;
        };
        let Some((_, from)) = run.from.iter().find(|(id, _)| *id == pane) else {
            return to;
        };
        eased_rect(*from, to, now.saturating_duration_since(run.began).as_secs_f32() / SPLIT_TIME.as_secs_f32())
    }

    /// The panes of the last frame that are in a box on their way: not where the layout puts them.
    pub(super) fn slides(&self) -> Vec<Slide> {
        let (Some(last), Some(_)) = (&self.last, &self.run) else {
            return Vec::new();
        };
        last.drawn.iter().zip(&last.shown).filter(|((_, to), (_, at))| to != at).map(|((pane, to), (_, at))| Slide { pane: *pane, at: *at, to: *to }).collect()
    }

    /// How many runs have begun: what a test reads to tell one run from two.
    #[cfg(test)]
    pub(super) fn runs(&self) -> u64 {
        self.runs
    }
}

impl Workspace {
    /// Looks at the frame for a split or a close that moves, and says which panes are in a box on their way. Nothing where motion is not
    /// wanted: the panes are their cards on the frame after the key. While a box is on its way a frame is asked for, and when the last one is
    /// drawn no more (the motion clock stands still in a stepped run, which is moved by hand).
    pub(super) fn split_slides(&self, panes: &[(PaneId, Rect)], window: &mut Window, cx: &mut Context<Self>) -> Vec<Slide> {
        probe::forget_named("pane-motion-");
        if !crate::design::springs::chrome_moves() {
            return Vec::new();
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        let zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
        // A window has more than one workspace (one for each computer), and the tab numbers of two of them may be the same.
        let memory = window.use_keyed_state(("pane-split-memory", cx.entity_id()), cx, |_, _| SplitMemory::default());
        memory.update(cx, |memory, _| memory.look(tab.id, zoomed, panes, widgets::now()));
        let slides = memory.read(cx).slides();
        if asks_for_frame(&slides, widgets::step_mode()) {
            window.request_animation_frame();
        }
        slides
    }

    /// A pane that is in a box on its way: the card is laid out at the size it will have, at the corner of the box, and the box (which hides
    /// what is outside it, and is the colour of a card where it is larger than the card) is what grows or shrinks. It has no element id: the pane
    /// inside it keeps the one it has when it stands still, so its state does not begin again for the length of a move.
    pub(super) fn slide_card(&self, slide: &Slide, focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Slide { pane, at, to } = *slide;
        let card = self.render_pane_card(pane, Rect::new(0.0, 0.0, to.w, to.h), focused, window, cx);
        // The box is as round as the card will be where it ends: every card is round at all four corners (`one_surface.rs`), and a pane of a sheet at the corners that are the sheet's (`sheet_look`).
        let shape = self.card_shape(pane);
        probe::named(
            sheet_look::rounded_by(div().absolute().left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h)).overflow_hidden(), shape.radii)
                .child(shape.skin().fill(self.theme.card_on_ground()).element())
                .child(card),
            move || format!("pane-motion-{pane}"),
        )
        .into_any_element()
    }
}
