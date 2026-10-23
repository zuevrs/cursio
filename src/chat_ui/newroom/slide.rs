//! The glide of the field: where it stands changes between the middle of the pane and the foot (`Stand`) with the first message, with a
//! list of offers or a menu that would reach over the head, and when that list is gone. In one frame the field was in one place and in the
//! next it was in the other, and a person who looked at it saw it jump (a new Thread began with the field in the middle and it went down
//! with no warning, as the owner reported on 2026-10-23).
//!
//! The layout is the new one at once; only the drawing goes from where the field was drawn to where it is laid out. The card, with what
//! stands on it and under it, is drawn `offset` points from its place, and the offset goes to nothing over `TEMPO`. Nothing else is laid
//! out for the move: the list of messages has its new box from the first frame (nothing of it is shifted), the field takes what is typed
//! in the frame it is typed in, and a message that is sent is sent, not held for the move. The offset is put on in the prepaint pass
//! (`with_element_offset`), so that everything that is placed from there rides with the card: its hitboxes, the boxes a script is told
//! of, the menus anchored to a chip, the list of offers on its top edge. The field is drawn once in each frame, at one place.
//!
//! A move that is changed on its way goes on from where the card was drawn last and not from an end: a second change of stand begins a
//! move from there. A layout change that is no change of stand (the window is dragged, a line is added to what is typed) is passed on at
//! once, as it always was, and the part of the way that is left goes on beside it.
//!
//! A list of offers that is open stands over the card and must not reach over the head of the pane, in the middle of a move as it must
//! at rest: the card is not drawn higher than the list allows (`State::place`, `floor`), so that a list that brought the field down
//! begins its move from the highest place that it can stand in.
//!
//! Where motion is not wanted (`widgets::moves()`: reduced motion, a scripted run) none of this is made: no element, no state, and the
//! field is where it is laid out in the frame that changes the stand.

use super::*;
use gpui_kit::{Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels};
use std::cell::RefCell;
use widgets::Tempo;

/// How the field moves between its two stands: what comes and goes over the conversation, 200 ms and `outStrong`, a curve that goes
/// from its start to its end and does not pass it (the field does not overshoot its place).
pub(in crate::chat_ui) const TEMPO: Tempo = Tempo::LEAVE;

/// A card that is this near to its place is there: the layout is not measured to the last bit, and less than this is no way to go.
const NEAR: f32 = 0.5;

/// The move of the card from where it was drawn to where it is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Glide {
    /// How far from its place the card was drawn when the move began, in real points (under zero: above its place).
    from: f32,
    began: Instant,
}

impl Glide {
    pub(in crate::chat_ui) fn new(from: f32, began: Instant) -> Self {
        Self { from, began }
    }

    /// How far from its place the card is when `now` has come: all of `from` at the start and nothing, to the last bit, when the time of
    /// the move is gone (a card must come to rest in its place).
    pub(in crate::chat_ui) fn at(&self, now: Instant) -> f32 {
        let time = TEMPO.time.as_secs_f32();
        let done = if time > 0.0 { now.saturating_duration_since(self.began).as_secs_f32() / time } else { 1.0 };
        if done >= 1.0 { 0.0 } else { self.from * (1.0 - TEMPO.curve.at(done)) }
    }

    /// Whether the time of the move is gone at `now`.
    pub(in crate::chat_ui) fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.began) >= TEMPO.time
    }
}

/// Where the card was in the last frame that placed it.
#[derive(Clone, Copy, Debug)]
struct Last {
    stand: Stand,
    /// The top of the card as it was drawn, in real points from the top of the window: where it is laid out and how far from there.
    shown: f32,
}

/// What the view keeps of the glide between frames.
#[derive(Default)]
pub(in crate::chat_ui) struct State {
    /// The stand and the place of the card in the last frame; none before the first frame and while motion is not wanted.
    last: Option<Last>,
    /// The move that is on its way, when one is.
    glide: Option<Glide>,
    /// How many frames have placed the card: a window test holds it to one for each frame that is drawn.
    #[cfg(test)]
    placed: u64,
}

impl State {
    /// How far from its laid-out place the card is drawn in the frame of `now`, where the field `stand`s and the top of its card is laid out
    /// at `top` (real points from the top of the window). The first frame that has a stand other than the last one begins a move from where
    /// the card was drawn last, whatever it was doing (none where that is no way to speak of, or more than a window: `reach`, the height
    /// of the window, is what a stand that was left long ago and a window that was made smaller since are cut at). `floor` is the least
    /// `top` that a card drawn above its place may have for the list of offers over it to be under the head, where one is open.
    pub(in crate::chat_ui) fn place(&mut self, stand: Stand, top: f32, floor: Option<f32>, reach: f32, now: Instant) -> f32 {
        #[cfg(test)]
        {
            self.placed += 1;
        }
        if let Some(last) = self.last.filter(|last| last.stand != stand) {
            let from = last.shown - top;
            self.glide = (from.abs() > NEAR && from.abs() <= reach).then(|| Glide::new(from, now));
        }
        if self.glide.is_some_and(|glide| glide.is_over(now)) {
            self.glide = None;
        }
        let mut offset = self.glide.map_or(0.0, |glide| glide.at(now));
        // A card that is drawn above its place is the one that a list can reach over the head from: the list stands over the card, and
        // the card is held where the list is under the head. Where the list does not fit at the place either, the card is in its place.
        if let Some(floor) = floor.filter(|_| offset < 0.0) {
            offset = offset.max((floor - top).min(0.0));
        }
        self.last = Some(Last { stand, shown: top + offset });
        offset
    }

    /// Whether a move is on its way as of the last frame, and another frame is wanted.
    pub(in crate::chat_ui) fn moving(&self) -> bool {
        self.glide.is_some()
    }

    /// Where the card was drawn in the last frame, in real points from the top of the window.
    #[cfg(test)]
    pub(in crate::chat_ui) fn shown(&self) -> Option<f32> {
        self.last.map(|last| last.shown)
    }

    /// How many frames have placed the card.
    #[cfg(test)]
    pub(in crate::chat_ui) fn placed(&self) -> u64 {
        self.placed
    }

    /// Motion is not wanted: nothing is kept of where the card was, so that a move is not begun from a frame of long ago when it is.
    pub(in crate::chat_ui) fn forget(&mut self) {
        self.last = None;
        self.glide = None;
    }
}

/// The field, put where it stands in this frame, drawn `State::place` points from there. It makes no box of its own: the layout sees what
/// it holds, as if it were put in the tree itself, and the field is laid out exactly as it is when nothing glides.
struct Slide {
    state: Rc<RefCell<State>>,
    marks: Rc<Marks>,
    card: Rc<Cell<Option<LayoutId>>>,
    stand: Stand,
    /// How far under the top of the pane the card is to be drawn for a list of offers or a menu that is open over it to be under the
    /// head, in real points; none where nothing is open.
    keep: Option<f32>,
    child: Option<AnyElement>,
}

impl IntoElement for Slide {
    type Element = Slide;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Slide {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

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
        // The card says where it is laid out as the field's layout is asked for (`seen`); what it said in the frame before is not it.
        self.card.set(None);
        let mut child = self.child.take().expect("the field is placed once in a frame");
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
    ) {
        // Where the card is laid out in this frame, from its own box, or from the box of what holds it where it was not made known.
        let top = f32::from(self.card.get().map_or(bounds.origin.y, |card| window.layout_bounds(card).origin.y));
        let floor = self.keep.zip(self.marks.top.get()).map(|(keep, pane)| pane + keep);
        let reach = f32::from(window.viewport_size().height);
        let (offset, moving) = {
            let mut state = self.state.borrow_mut();
            let offset = state.place(self.stand, top, floor, reach, widgets::now());
            (offset, state.moving())
        };
        // What measures itself in the card (where the list of offers stands, where the door opens from) is told the place and not the move.
        self.marks.slid.set(offset);
        if moving && !widgets::step_mode() {
            window.request_animation_frame();
        }
        window.with_element_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(offset)), |window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

/// What the card says of itself as the layout of the field is asked for: which box in the layout is its own. The element that moves the
/// field reads that box in the same frame, after the whole tree has been laid out, and takes the place of the card from it, whichever
/// of the two stands the field is in.
struct Seen {
    card: Rc<Cell<Option<LayoutId>>>,
    child: Option<AnyElement>,
}

impl IntoElement for Seen {
    type Element = Seen;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Seen {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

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
        let layout = child.request_layout(window, cx);
        self.card.set(Some(layout));
        (layout, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

/// `field` (the block of the room, or the composer alone) as it is drawn where the field `stand`s in this frame: gliding from where it was
/// drawn last, where motion is wanted (the caller asks). `keep` is how far under the top of the pane the card has to be for what is open
/// over it to be under the head (see `Slide`).
pub(in crate::chat_ui) fn wrap(field: AnyElement, stand: Stand, keep: Option<f32>, placing: &Placing) -> AnyElement {
    Slide {
        state: placing.slide.clone(),
        marks: placing.marks.clone(),
        card: placing.card.clone(),
        stand,
        keep,
        child: Some(field),
    }
    .into_any_element()
}

/// `card` known to the move of the field by its box in the layout (see `Seen`).
pub(in crate::chat_ui) fn seen(card: impl IntoElement, placing: &Placing) -> AnyElement {
    Seen { card: placing.card.clone(), child: Some(card.into_any_element()) }.into_any_element()
}
