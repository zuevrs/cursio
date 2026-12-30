//! A pane that comes in and a pane that goes out, as Rex Beta's windows do. With motion wanted (`widgets::moves()`) a split does not put the
//! new pane in its place on the next frame: the new pane comes in at its own place, a little smaller than it will be and clear, and grows to
//! its size and comes clear on a spring, while the panes that were there glide to what is left of the room on the same spring. A pane that is
//! closed goes out where it stood, shrinking a little in a straight line and clearing, while the panes beside it glide into the room it leaves.
//!
//! GPUI cannot scale a card, and a program in a pane must be told its size once and not on every frame of the way, so it is done as the zoom
//! does it (`zoom.rs`): the pane inside a box is already the size it will be, and the box, which cuts what is outside it, is what changes. The box
//! of a new pane is its place scaled about its own centre, with the card standing in the middle of it, so the pane opens out from its middle and
//! never from an edge; it is the nearest that a box comes to a scale, since the card is cut at its edges and is not made smaller. A closed
//! pane's program has ended and its view is gone, so what goes out is its empty card.
//!
//! The memory is a few lines of arithmetic on what two frames drew (`SplitMemory::look`), kept in the window's keyed state so that the
//! workspace has no field for it. It looks at the SET of panes that are drawn: a pane that came with no pane gone is a split, a pane gone with
//! none come is a close, and both at once (a Terminal swapped for a Thread, or the other way) moves nothing. The same set again (a window that
//! is made larger, a divider that is dragged, a file read beside a Thread) is never a run: the layout moves those by itself, and what is on its
//! way goes on to the layout of the frame it is drawn in, so a window resized on the way ends right. A zoom that came or went is the zoom's, and
//! another tab in front drops the run (`ZoomMemory::look` does the same). Where a second split comes while the first is on, each pane that is on
//! its way is turned where it is, at the speed it has, and a pane that came in goes on coming in: each frame remembers where its panes were
//! SHOWN, not only where the layout put them.

use super::zoom::{quad, rect_of};
use super::*;
use crate::design::motion::Curve;
use crate::design::springs::{self, Glide};

/// How much of its size a pane has when it begins to come in and when it has gone out: its box is its place scaled about its own centre by this.
const POP_SCALE: f32 = 0.87;

/// How long a new pane takes to come clear, and how long a closed pane takes to clear and to shrink to `POP_SCALE` (straight, since it is on
/// its way out and a spring would only keep it).
const COME_CLEAR: Duration = Duration::from_millis(173);
const GO_CLEAR: Duration = Duration::from_millis(146);
const GO_SMALL: Duration = Duration::from_millis(149);

/// The curve of both fades: nearly straight and bending only over the last quarter of the way (a cubic Bezier of 0.5, 0.5, 0.75 and 1).
const CLEARING: Curve = Curve(0.5, 0.5, 0.75, 1.0);

type Panes = Vec<(PaneId, Rect)>;

/// How a box that is on its way is drawn, in the order that the boxes are drawn in: what went out first, under the panes that take its room,
/// and what came in last, over the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BoxKind {
    /// A pane that was closed: the box is all that is left of it, and it has no card.
    Out,
    /// A pane that was there and goes to where the layout puts it now: its card stands at the corner of the box.
    Glide,
    /// A pane that came in: its card stands in the middle of the box, which is its place scaled about its own centre.
    Pop,
}

/// A pane in a box on its way: the box now, the rectangle the pane is going to (the size its card is laid out at), and how clear the box is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slide {
    pub(super) pane: PaneId,
    pub(super) at: Rect,
    pub(super) to: Rect,
    pub(super) clear: f32,
    pub(super) kind: BoxKind,
}

/// What the last frame drew: the tab and its zoom, where the layout put each pane, where each was shown (the same, but for the panes that are
/// on their way), and the boxes that were drawn.
struct Frame {
    tab: u64,
    zoomed: Option<PaneId>,
    drawn: Panes,
    shown: Panes,
    slides: Vec<Slide>,
}

/// A pane that is on its way to the place the layout gives it: a spring over its four numbers, and for a pane that came in the moment it began
/// to (its scale and its fade are read from it, and go on while the pane is turned to another place).
struct Mover {
    pane: PaneId,
    glide: Glide<4>,
    came: Option<Instant>,
}

/// A pane that was closed: its box when it went and how clear that was (a pane closed while it was coming in goes on from there), and when.
struct Ghost {
    pane: PaneId,
    at: Rect,
    clear: f32,
    began: Instant,
}

/// What the move of a split or a close keeps between two frames.
#[derive(Default)]
pub(super) struct SplitMemory {
    last: Option<Frame>,
    movers: Vec<Mover>,
    ghosts: Vec<Ghost>,
    runs: u64,
}

fn secs_since(then: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

/// How long a new pane takes to be whole: the spring that it grows on, or its fade, whichever is the longer.
fn coming_time() -> Duration {
    springs::PANE.ease_run().max(COME_CLEAR)
}

/// `rect` scaled by `by` about its own centre.
fn scaled(rect: Rect, by: f32) -> Rect {
    let (w, h) = (rect.w * by, rect.h * by);
    Rect::new(rect.x + (rect.w - w) / 2.0, rect.y + (rect.h - h) / 2.0, w, h)
}

/// The box that holds all of `panes`, if there are any.
fn bounds_of(panes: &[(PaneId, Rect)]) -> Option<Rect> {
    let mut rects = panes.iter().map(|(_, rect)| *rect);
    let first = rects.next()?;
    Some(rects.fold(first, |all, rect| {
        let (x, y) = (all.x.min(rect.x), all.y.min(rect.y));
        Rect::new(x, y, all.right().max(rect.right()) - x, all.bottom().max(rect.bottom()) - y)
    }))
}

/// `rect` cut to `bounds`: a spring that runs a little past its end must not push a pane over the edge of the tab.
fn kept_in(bounds: Option<Rect>, rect: Rect) -> Rect {
    let Some(bounds) = bounds else {
        return rect;
    };
    let (left, top) = (rect.x.max(bounds.x), rect.y.max(bounds.y));
    let (right, bottom) = (rect.right().min(bounds.right()), rect.bottom().min(bounds.bottom()));
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

impl Mover {
    /// How far a new pane has grown, from 0 to 1 and a hair over on the way: the pane spring from the moment it came.
    fn grown(&self, now: Instant) -> f32 {
        let Some(came) = self.came else {
            return 1.0;
        };
        springs::PANE.ease((secs_since(came, now) / springs::PANE.ease_run().as_secs_f32()).min(1.0))
    }

    /// How clear the pane is: a pane that came in comes clear over `COME_CLEAR`, any other is whole.
    fn clear(&self, now: Instant) -> f32 {
        self.came.map_or(1.0, |came| CLEARING.at(secs_since(came, now) / COME_CLEAR.as_secs_f32()))
    }

    /// The box of the pane at `now`.
    fn boxed(&self, now: Instant, bounds: Option<Rect>) -> Rect {
        let place = rect_of(self.glide.at(now));
        kept_in(bounds, if self.came.is_some() { scaled(place, POP_SCALE + (1.0 - POP_SCALE) * self.grown(now)) } else { place })
    }

    fn slide(&self, now: Instant, bounds: Option<Rect>) -> Slide {
        Slide {
            pane: self.pane,
            at: self.boxed(now, bounds),
            to: rect_of(self.glide.target()),
            clear: self.clear(now),
            kind: if self.came.is_some() { BoxKind::Pop } else { BoxKind::Glide },
        }
    }

    /// Whether the pane is where it goes and whole.
    fn over(&self, now: Instant) -> bool {
        self.glide.settled(now) && self.came.is_none_or(|came| now.saturating_duration_since(came) >= coming_time())
    }
}

impl Ghost {
    fn slide(&self, now: Instant) -> Slide {
        let gone = secs_since(self.began, now);
        Slide {
            pane: self.pane,
            at: scaled(self.at, 1.0 - (1.0 - POP_SCALE) * (gone / GO_SMALL.as_secs_f32()).min(1.0)),
            to: self.at,
            clear: self.clear * (1.0 - CLEARING.at(gone / GO_CLEAR.as_secs_f32())),
            kind: BoxKind::Out,
        }
    }

    fn over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.began) >= GO_SMALL.max(GO_CLEAR)
    }
}

/// Whether another frame is to be asked for after `slides` were drawn: while a box is on its way, and never in a run that moves the clock by hand
/// (it draws the frames it wants). A tab at rest, and a run that is over, ask for none.
pub(super) fn asks_for_frame(slides: &[Slide], stepped: bool) -> bool {
    !slides.is_empty() && !stepped
}

impl SplitMemory {
    /// Looks at a frame of the tab in front. A run begins when the set of panes that are drawn is not the one of the frame before, and what is
    /// on its way is dropped when it is over, when another tab is in front, and when a zoom came or went (the zoom moves the panes then).
    pub(super) fn look(&mut self, tab: u64, zoomed: Option<PaneId>, panes: &[(PaneId, Rect)], now: Instant) {
        self.movers.retain(|mover| !mover.over(now));
        self.ghosts.retain(|ghost| !ghost.over(now));
        match self.last.take() {
            Some(was) if was.tab == tab && was.zoomed == zoomed => self.follow(&was, panes, now),
            _ => {
                self.movers.clear();
                self.ghosts.clear();
            }
        }
        let bounds = bounds_of(panes);
        let mover = |id: PaneId| self.movers.iter().find(|mover| mover.pane == id);
        let shown = panes.iter().map(|(id, rect)| (*id, mover(*id).map_or(*rect, |mover| mover.boxed(now, bounds)))).collect();
        let mut slides: Vec<Slide> = self
            .ghosts
            .iter()
            .map(|ghost| ghost.slide(now))
            .chain(panes.iter().filter_map(|(id, _)| mover(*id).map(|mover| mover.slide(now, bounds))))
            .collect();
        slides.sort_by_key(|slide| slide.kind);
        self.last = Some(Frame { tab, zoomed, drawn: panes.to_vec(), shown, slides });
    }

    /// What the frame after `was` does to what is on its way, and a run that begins when the set of panes is not the same.
    fn follow(&mut self, was: &Frame, panes: &[(PaneId, Rect)], now: Instant) {
        let place_of = |id: PaneId| panes.iter().find(|(drawn, _)| *drawn == id).map(|(_, rect)| *rect);
        // A pane that was on its way goes on to where the layout puts it now (a window made smaller, a second split), from where it is and at the
        // speed it has; one that is no longer drawn is no longer on its way.
        self.movers.retain(|mover| place_of(mover.pane).is_some());
        for mover in &mut self.movers {
            if let Some(place) = place_of(mover.pane) {
                mover.glide.retarget(quad(place), now);
            }
        }
        let known = |id: PaneId| was.drawn.iter().any(|(drawn, _)| *drawn == id);
        let appeared: Vec<&(PaneId, Rect)> = panes.iter().filter(|(id, _)| !known(*id)).collect();
        let gone: Vec<PaneId> = was.drawn.iter().map(|(id, _)| *id).filter(|id| place_of(*id).is_none()).collect();
        // Neither a pane that came nor one that went is the same set drawn again; both at once is one swapped for another.
        if appeared.is_empty() == gone.is_empty() {
            return;
        }
        self.runs += 1;
        let shown_of = |id: PaneId| was.shown.iter().find(|(shown, _)| *shown == id).map(|(_, rect)| *rect);
        // The panes that stood there before go from where they were shown to where they are to be (the neighbour of a closed pane grows, the
        // old pane of a split shrinks).
        for (id, rect) in panes {
            if known(*id)
                && !self.movers.iter().any(|mover| mover.pane == *id)
                && let Some(shown) = shown_of(*id).filter(|shown| shown != rect)
            {
                self.movers.push(Mover { pane: *id, glide: Glide::between(springs::PANE, quad(shown), quad(*rect), now), came: None });
            }
        }
        for (id, rect) in appeared {
            self.movers.push(Mover { pane: *id, glide: Glide::resting(springs::PANE, quad(*rect), now), came: Some(now) });
        }
        // A pane that goes out begins from the box that its last frame showed, and as clear as that was.
        for id in gone {
            let last = was.slides.iter().find(|slide| slide.pane == id).map(|slide| (slide.at, slide.clear));
            if let Some((at, clear)) = last.or_else(|| shown_of(id).map(|at| (at, 1.0))) {
                self.ghosts.push(Ghost { pane: id, at, clear, began: now });
            }
        }
    }

    /// The boxes of the last frame that are on their way: not where the layout puts the panes, or not whole.
    pub(super) fn slides(&self) -> Vec<Slide> {
        self.last.as_ref().map(|last| last.slides.clone()).unwrap_or_default()
    }

    /// How many runs have begun: what a test reads to tell one run from two.
    #[cfg(test)]
    pub(super) fn runs(&self) -> u64 {
        self.runs
    }
}

impl Workspace {
    /// Looks at the frame for a split or a close that moves, and says which boxes are on their way. Nothing where motion is not wanted: the
    /// panes are their cards on the frame after the key. While a box is on its way a frame is asked for, and when the last one is drawn no more
    /// (the motion clock stands still in a stepped run, which is moved by hand).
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

    /// A pane that is in a box on its way: the card is laid out at the size it will have, at the corner of the box (in the middle of it for a pane that
    /// came in), and the box (which hides what is outside it, and is the colour of a card where it is larger than the card) is what grows, shrinks or
    /// clears. It has no element id: the pane inside it keeps the one it has when it stands still, so its state does not begin again for the
    /// length of a move. A pane that went out has no card, only the box.
    pub(super) fn slide_card(
        &self, slide: &Slide, focused: bool, heads: &mut Vec<gpui_kit::AnyElement>, window: &Window, cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let Slide { pane, at, to, clear, kind } = *slide;
        // The box is as round as the card will be where it ends: every card is round at all four corners (`one_surface.rs`), and a pane of a sheet at the corners that are the sheet's (`sheet_look`).
        let shape = self.card_shape(pane);
        // The box of a pane that came in is smaller than its card and the card cuts it all round, so there is no ground to show and it is left
        // out, since under a fade it would only be seen through the card.
        let bare = kind == BoxKind::Pop && at.w <= to.w && at.h <= to.h;
        let mut boxed = sheet_look::rounded_by(div().absolute().left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h)).overflow_hidden(), shape.radii)
            .when(clear < 1.0, |boxed| boxed.opacity(clear))
            .when(!bare, |boxed| boxed.child(shape.skin().fill(self.theme.card_on_ground()).element()));
        if kind != BoxKind::Out {
            let (x, y) = if kind == BoxKind::Pop { ((at.w - to.w) / 2.0, (at.h - to.h) / 2.0) } else { (0.0, 0.0) };
            boxed = boxed.child(self.render_pane_card(pane, Rect::new(x, y, to.w, to.h), focused, Some((to, heads)), window, cx));
        }
        let boxed = probe::named(boxed, move || if kind == BoxKind::Out { format!("pane-motion-gone-{pane}") } else { format!("pane-motion-{pane}") });
        // The box has the opacity of its own drawing; the probe is told it as well, so that a script can follow the fade.
        probe::with_opacity(clear, (0.0, 0.0), boxed)
    }
}
