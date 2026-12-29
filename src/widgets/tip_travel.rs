//! A tooltip that follows another is the same card, moved: one label glides along the bar from the control the pointer left to the one it is on and takes the size
//! of what it says there, where a new card used to fade in beside the place of the old one (design42, item 4, his way A). The pattern is the glide of the field in
//! `chat_ui/newroom/slide.rs`: the layout is the new one at once, and only the drawing goes from where the card was drawn last to where it is laid out.
//!
//! What carries the card from one tooltip to the next is where the last one was drawn, in window points, with the window it was in and when (`Ghost`; the thread keeps
//! one, since one window at a time has the pointer). A tooltip that was built while the run is warm (`Tip::follows`: the same `TIP_WARM` that makes it show at once) and is
//! drawn in the window of the ghost takes the ghost for its beginning and goes from there to its own place and size on the Soft spring (`design::springs::SOFT`, 90 per
//! cent of the way in 120 ms and no overshoot: a label that went past its control would stand over the next one). Nothing is laid out for the move but the size: the card
//! is given the width and height that the glide has reached and clips what does not fit, so the words are the new ones from the first frame and the card is the old one's
//! size, then the new one's. The place is a draw offset put on in the prepaint pass (`with_element_offset`), so the box that a script is told of rides with the card.
//!
//! Where motion is not wanted (`widgets::moves()`: reduced motion, a scripted run) none of this is made. A card that follows another is not painted in the one frame in which
//! its own place and size are first known (the glide ends at them), and a card whose place is the ghost's (the pointer went back to the same control) has nothing to travel
//! and comes as it always did.

use super::*;
use crate::design::springs::{self, Glide};
use gpui_kit::{Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels};

/// Where a card is and how big, in window points: the x and y of its top left corner, then its width and height.
pub(super) type Rect = [f32; 4];

/// A card that is nearer than this to where the last was drawn, in each of the four numbers, has nothing to travel: the layout is not measured to the last bit.
const NEAR: f32 = 0.5;

/// Where the last card was drawn: in which window (`WindowId::as_u64`), where, and when.
#[derive(Clone, Copy, Debug)]
struct Ghost {
    window: u64,
    rect: Rect,
    at: Instant,
}

thread_local! {
    /// The card that was drawn last. One thread is one window's pointer, so the one place is the window's.
    static GHOST: Cell<Option<Ghost>> = const { Cell::new(None) };
}

/// The card that is drawn now is where the next one will begin from.
pub(super) fn leave(window: u64, rect: Rect, at: Instant) {
    GHOST.with(|slot| slot.set(Some(Ghost { window, rect, at })));
}

/// Where the last card was, taken (the next card after this one begins from where this one is, and not from there), when it was drawn in `window` and went less than
/// `TIP_WARM` ago: a card that was drawn a moment ago is the one the pointer has just left, and one that was drawn long ago is not.
fn take(window: u64, now: Instant) -> Option<Rect> {
    let ghost = GHOST.with(Cell::take)?;
    (ghost.window == window && now.saturating_duration_since(ghost.at) < TIP_WARM).then_some(ghost.rect)
}

/// Forgets where the last card was (a test begins with none).
#[cfg(test)]
pub(super) fn forget() {
    GHOST.with(|slot| slot.set(None));
}

/// Whether a card has been left for the next one to take.
#[cfg(test)]
pub(super) fn leave_is_there() -> bool {
    GHOST.with(|slot| {
        let ghost = slot.take();
        slot.set(ghost);
        ghost.is_some()
    })
}

/// Whether two places are one to the eye.
fn near(a: Rect, b: Rect) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < NEAR)
}

/// What one frame of a card that may be on a voyage is: where it is drawn (its place, and the size it was laid out at), whether it is painted at all, and whether more
/// frames are wanted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub drawn: Rect,
    pub shown: bool,
    pub moving: bool,
}

/// What a card keeps of its voyage from the place of the card before it. It is made with the card, and is the same for as long as the card lives.
#[derive(Default)]
pub(super) struct Voyage {
    /// The place and size of the card that went just before, taken when this one was first drawn after it was built; none while the voyage is over or was never begun.
    from: Option<Rect>,
    /// Whether the ghost has been asked for (once: the second frame of a card does not take what the first card left).
    asked: bool,
    /// The glide from `from` to the card's own place and size, begun in the first frame that knew them.
    glide: Option<Glide<4>>,
}

impl Voyage {
    /// The card is being made for a frame. The first time, a card that `follows` another takes the place of the one before it, when that is there to take.
    pub(super) fn begin(&mut self, follows: bool, window: u64, now: Instant) {
        if !std::mem::replace(&mut self.asked, true) && follows {
            self.from = take(window, now);
        }
    }

    /// Whether the card is on a voyage: it does not fade in, for it is not new, it is the card that was there.
    pub(super) fn travelling(&self) -> bool {
        self.from.is_some()
    }

    /// The width and height to lay the card out at in a frame of `now`, while it is on its way from one size to the other; none when it is as big as what it says.
    pub(super) fn size(&self, now: Instant) -> Option<(f32, f32)> {
        let glide = self.glide.as_ref().filter(|glide| !glide.settled(now))?;
        let at = glide.drawn(now);
        Some((at[2].max(1.0), at[3].max(1.0)))
    }

    /// The frame of `now`, for a card that is laid out at `here`. The first frame of a voyage has the card's own place and size, which the glide ends at, and has the card
    /// at the place it began from, not painted (its size is not the glide's yet). The frames after it have the place of the glide and the size the card was laid out at.
    pub(super) fn frame(&mut self, here: Rect, now: Instant) -> Frame {
        let Some(from) = self.from else {
            return Frame { drawn: here, shown: true, moving: false };
        };
        let Some(glide) = self.glide.as_mut() else {
            if near(from, here) {
                // The pointer came back to the control it left: there is nothing to travel.
                self.from = None;
                return Frame { drawn: here, shown: true, moving: false };
            }
            self.glide = Some(Glide::between(springs::SOFT, from, here, now));
            return Frame { drawn: from, shown: false, moving: true };
        };
        if glide.settled(now) {
            self.from = None;
            self.glide = None;
            return Frame { drawn: here, shown: true, moving: false };
        }
        let at = glide.drawn(now);
        Frame { drawn: [at[0], at[1], here[2], here[3]], shown: true, moving: true }
    }
}

/// The card, drawn where its voyage has it (`Voyage::frame`). It makes no box of its own: the layout sees the card as if it were put in the tree itself, so the card is
/// laid out exactly as it is when nothing glides. It leaves its place for the card after it (`leave`).
pub(super) struct Travelling {
    voyage: Option<Rc<RefCell<Voyage>>>,
    top: f32,
    window: u64,
    child: Option<AnyElement>,
}

impl Travelling {
    pub(super) fn new(voyage: Option<Rc<RefCell<Voyage>>>, window: u64, top: f32, child: impl IntoElement) -> Self {
        Travelling { voyage, window, top, child: Some(child.into_any_element()) }
    }
}

impl IntoElement for Travelling {
    type Element = Travelling;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Travelling {
    type RequestLayoutState = AnyElement;
    /// Whether the card is painted in this frame.
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("the card is laid out once in a frame");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let here = [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)];
        let at = now();
        let size = window.viewport_size();
        let fit = |rect| bounded_tip(rect, (f32::from(size.width), f32::from(size.height)), self.top, lens(TIP_MARGIN));
        let Some(target) = fit(here) else { return false };
        let Some(voyage) = &self.voyage else {
            let offset = point(raw(target[0] - here[0]), raw(target[1] - here[1]));
            window.with_element_offset(offset, |window| child.prepaint(window, cx));
            return true;
        };
        let frame = voyage.borrow_mut().frame(target, at);
        if frame.moving && !step_mode() {
            window.request_animation_frame();
        }
        // A resize can leave the first, hidden frame wider than the new window.
        let Some(drawn) = fit(frame.drawn) else { return false };
        leave(self.window, drawn, at);
        let offset = gpui_kit::point(raw(drawn[0] - here[0]), raw(drawn[1] - here[1]));
        window.with_element_offset(offset, |window| child.prepaint(window, cx));
        frame.shown
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        shown: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *shown {
            child.paint(window, cx);
        }
    }
}
