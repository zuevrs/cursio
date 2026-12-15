//! A page held at the top of the list: from one row on, the rows stand at the top of the box and the box that they leave under their end is kept as clear room,
//! so that what the reader sent stands where he put his eyes and nothing under it moves while the answer grows into the room.
//!
//! How the room is worked out is the whole of it. The last row is given a least height, `last_row_min`: what the box has left after the padding and after the rows from the top of the
//! page up to it. Those rows are measured in the very pass that lays the list out (a row asks the layout for the height of each row before it, `Shared::above`), and so is the box
//! (`view_mark` reads it before the list is laid out); nothing is taken from a frame before, and so no row that changes its height between two frames (the work of a turn that folds
//! into a line, a long answer measured as a stub, a card that comes) can leave the room one frame wrong and slide the page. The list is not following its end while the page is held:
//! it lays the rows out forward from the top row, where a list that follows lays them out from the last row up, and the rows over the last would only be known from the frame before.
//!
//! The room runs out when the rows from the top of the page on fill the box: the page is given up (`Shared::full`, read by the window in the next frame) and the list follows its end from there, in
//! the place where the rows stand, so that the frame that follows shows what the frame before did, less the one line that the answer has grown.
//!
//! Nothing is wrapped unless a page is held, so a list without one lays out as it always did.

use gpui_kit::{AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Style, Styled as _, Window, canvas, div, px, relative};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How much more than the box the rows of a page are tall while there is room, in points. The list moves its top up where the rows from the top row on are short of the box by even a
/// hair, and the sums of the heights are not the list's to the last bit; half a point over is room that nobody sees and the list never slides for.
pub(in crate::chat_ui) const SLACK: f32 = 0.5;

/// How much shorter than the box the rows may be and still fill it: a height that the layout rounds is not a room.
const FIT: f32 = 0.25;

/// THE ARITHMETIC OF THE ROOM: how tall the last row of the list is to be at the least, so that the rows from the top of the page on fill a box `view` points tall whose padding is `pads`
/// (over the first row, under the last) and whose rows from the top of the page up to the last are `above` points tall. None where they fill the box or more: there is no room to keep.
pub(in crate::chat_ui) fn last_row_min(view: f32, pads: (f32, f32), above: f32) -> Option<f32> {
    let room = view - pads.0 - pads.1 - above;
    (room > 0.0).then_some(room + SLACK)
}

/// Whether the rows of a page, the last one counted at its own height and not at the one that the room gave it (`rows` points in all), fill the box: the room is used up.
pub(in crate::chat_ui) fn is_full(view: f32, pads: (f32, f32), rows: f32) -> bool {
    rows >= view - pads.0 - pads.1 - FIT
}

/// How a page is given up (`MessageScrollerState::end_page`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum PageEnd {
    /// The list follows its end from the latest row: the room is used up, and the reader was on the page.
    Follow,
    /// The list stays where it stands and does not follow its end: the reader had moved off the page.
    Stay,
    /// Nothing is done to the list: something else has taken it from the page already.
    Quiet,
}

/// The two boxes that a row of the page was laid out in this pass: the one that the list measures, and the row inside it.
#[derive(Clone, Copy)]
struct Node {
    outer: LayoutId,
    inner: LayoutId,
}

/// What the window and the rows of the list say to each other about the page, in each pass.
#[derive(Default)]
pub(in crate::chat_ui) struct Shared {
    /// How tall the box of the list is in this pass, as the mark before the list found it.
    view: Cell<f32>,
    /// The padding over the first row and under the last, as the frame built the list.
    pads: Cell<(f32, f32)>,
    /// The row at the top of the page: none where no page is held.
    row: Cell<Option<usize>>,
    /// The rows that this pass laid out, by their number.
    nodes: RefCell<BTreeMap<usize, Node>>,
    /// How tall each row was the last time a pass laid it out: a row that this pass leaves to the list's cache is as it was.
    known: RefCell<BTreeMap<usize, f32>>,
    /// The row that was given the room in this pass: the last of the list.
    last: Cell<Option<usize>>,
    /// How much of the last row's box is room in this pass (what the scrollbar leaves out), none outside a page.
    room: Cell<f32>,
    /// The same, as the last row itself says it when it is laid out (`Counted`): in the pass that lays the rows, and not after it, which is what a scrollbar that is measured in that pass asks.
    room_now: Cell<f32>,
    /// The rows of the page fill the box (`is_full`), as the last pass found them.
    full: Cell<bool>,
}

impl Shared {
    /// A page is held from the row `row` on (none: it is given up).
    pub(in crate::chat_ui) fn hold(&self, row: Option<usize>) {
        self.row.set(row);
        self.full.set(false);
        self.room.set(0.0);
        self.room_now.set(0.0);
        self.last.set(None);
        self.nodes.borrow_mut().clear();
        self.known.borrow_mut().clear();
    }

    /// The row at the top of the page, if one is held.
    pub(in crate::chat_ui) fn row(&self) -> Option<usize> {
        self.row.get()
    }

    /// Whether the rows of the page filled the box in the last pass.
    pub(in crate::chat_ui) fn full(&self) -> bool {
        self.full.get()
    }

    /// How much of the end of the list was room in the last pass.
    pub(in crate::chat_ui) fn room(&self) -> f32 {
        self.room.get()
    }

    /// How much of the end of the list was room in the pass that laid the rows out, as the last row said it (`Counted`).
    pub(in crate::chat_ui) fn room_now(&self) -> f32 {
        self.room_now.get()
    }

    /// The padding of the list over its first row and under its last, as this frame builds it.
    pub(in crate::chat_ui) fn pad(&self, top: f32, bottom: f32) {
        self.pads.set((top, bottom));
    }

    /// A pass of the list begins: the box is `view` points tall and no row has been laid out.
    fn begin(&self, view: f32) {
        self.view.set(view);
        self.nodes.borrow_mut().clear();
        self.last.set(None);
    }

    /// How tall the rows from `from` up to (not counting) `to` are: as this pass laid them out, as the last pass did for one that this pass left to the list, and nought for one that was never laid out.
    fn above(&self, from: usize, to: usize, window: &mut Window) -> f32 {
        let (nodes, known) = (self.nodes.borrow(), self.known.borrow());
        (from..to)
            .map(|row| match nodes.get(&row) {
                Some(node) => f32::from(window.layout_bounds(node.outer).size.height),
                None => known.get(&row).copied().unwrap_or(0.0),
            })
            .sum()
    }

    /// The least height of the row `at`, if it is the last of the list and the room has not run out.
    fn min_for(&self, at: usize, window: &mut Window) -> Option<f32> {
        let top = self.row.get().filter(|top| *top <= at)?;
        last_row_min(self.view.get(), self.pads.get(), self.above(top, at, window))
    }

    fn note(&self, at: usize, node: Node, room: bool) {
        self.nodes.borrow_mut().insert(at, node);
        if room {
            self.last.set(Some(at));
        }
    }

    /// Every row of this pass has been laid out: what each is tall, whether the rows of the page fill the box, and how much of the last is room. True when they
    /// began to fill it in this pass, which the window is to be told of at once (it gives the page up in its next frame).
    fn settle(&self, window: &mut Window) -> bool {
        let nodes = self.nodes.borrow();
        let mut known = self.known.borrow_mut();
        let high = |window: &mut Window, id: LayoutId| f32::from(window.layout_bounds(id).size.height);
        for (row, node) in nodes.iter() {
            known.insert(*row, high(window, node.outer));
        }
        let Some(top) = self.row.get() else {
            self.full.set(false);
            self.room.set(0.0);
            return false;
        };
        let last = self.last.get();
        let mut rows = 0.0;
        let mut room = 0.0;
        for (row, node) in nodes.range(top..) {
            if Some(*row) == last {
                let (outer, inner) = (high(window, node.outer), high(window, node.inner));
                rows += inner;
                room = (outer - inner).max(0.0);
            } else {
                rows += high(window, node.outer);
            }
        }
        self.room.set(room);
        // A message that stands alone, with nothing yet under it, is not an answer that has used the room up, however tall it is: the page is given up when the first row under it fills the box.
        let alone = last == Some(top);
        let full = !alone && is_full(self.view.get(), self.pads.get(), rows);
        let began = full && !self.full.replace(full);
        if !full {
            self.full.set(false);
        }
        began
    }
}

/// A mark before the list, with nothing to see, that says how tall the box of the list is before any row is laid out (the box is the mark's own: it covers the list).
pub(in crate::chat_ui) fn view_mark(shared: &Rc<Shared>) -> AnyElement {
    let shared = shared.clone();
    canvas(move |bounds, _, _| shared.begin(f32::from(bounds.size.height)), |_, (), _, _| {}).absolute().top_0().left_0().size_full().into_any_element()
}

/// A mark after the list, with nothing to see: when it is reached every row has been laid out, so it is where the page says whether its rows fill the box. `ask` is told, in the
/// pass in which they began to, to draw the window once more.
pub(in crate::chat_ui) fn settle_mark(shared: &Rc<Shared>, ask: impl Fn(&mut App) + 'static) -> AnyElement {
    let shared = shared.clone();
    canvas(
        move |_, window, cx| {
            if shared.settle(window) {
                ask(cx);
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The row at `at` of the list, which is the last when `last` is: it is told to the page, and the last is given the room.
pub(in crate::chat_ui) fn counted(row: AnyElement, at: usize, last: bool, shared: &Rc<Shared>) -> AnyElement {
    Counted { shared: shared.clone(), at, last, child: Some(row) }.into_any_element()
}

/// A row that says how tall it is to the page, and is as tall as the room wants it to be where it is the last. It puts no id on GPUI's element stack, so what is inside keeps the
/// ids it had when the box comes and goes (as `reflow`'s box does).
struct Counted {
    shared: Rc<Shared>,
    at: usize,
    last: bool,
    child: Option<AnyElement>,
}

impl IntoElement for Counted {
    type Element = Counted;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Counted {
    type RequestLayoutState = (AnyElement, LayoutId);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        // A row is laid out once; one that is asked again has nothing left to lay out, and is an empty box for that frame and not a panic of the window.
        let mut child = self.child.take().unwrap_or_else(|| div().into_any_element());
        let inside = child.request_layout(window, cx);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let min = if self.last { self.shared.min_for(self.at, window) } else { None };
        if let Some(min) = min {
            style.min_size.height = px(min).into();
        }
        let outer = window.request_layout(style, [inside], cx);
        self.shared.note(self.at, Node { outer, inner: inside }, self.last);
        (outer, (child, inside))
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, (child, inside): &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        if self.last {
            // The room of the page is what the box is taller than its row: said now, in the pass that lays the rows, for the scrollbar that is measured after them.
            let row = f32::from(window.layout_bounds(*inside).size.height);
            self.shared.room_now.set((f32::from(bounds.size.height) - row).max(0.0));
        }
        child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (child, _): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The room is what the box has left after its padding and the rows over the last, and it is none once they fill it. Every case is a pass of a list 800 points tall with 16 over
    /// the first row and 40 under the last.
    #[test]
    fn the_last_row_keeps_what_the_box_has_left_and_none_once_the_rows_fill_it() {
        let pads = (16.0, 40.0);
        // (the rows over the last, the least height of the last row)
        let table = [
            (0.0, Some(744.0 + SLACK)),
            (60.0, Some(684.0 + SLACK)),
            (300.0, Some(444.0 + SLACK)),
            (743.0, Some(1.0 + SLACK)),
            (744.0, None),
            (900.0, None),
        ];
        for (above, want) in table {
            assert_eq!(last_row_min(800.0, pads, above), want, "rows over the last: {above}");
        }
    }

    /// A box that is shorter than its padding has no room to give however little is in it, and the room is the same for the same numbers: nothing of an earlier pass is in it.
    #[test]
    fn a_box_shorter_than_its_padding_has_no_room_and_the_same_numbers_give_the_same_room() {
        assert_eq!(last_row_min(40.0, (16.0, 40.0), 0.0), None);
        let once = last_row_min(640.0, (24.0, 40.0), 120.0);
        assert_eq!(once, last_row_min(640.0, (24.0, 40.0), 120.0));
        assert_eq!(once, Some(456.0 + SLACK));
    }

    /// The rows fill the box when they reach what is left of it after the padding, to within a quarter of a point; the room that the last row was given is not counted
    /// in them (the caller sums the row's own height), so a page whose room is whole is never full.
    #[test]
    fn the_rows_fill_the_box_at_what_is_left_of_it_after_the_padding() {
        let pads = (16.0, 40.0);
        assert!(!is_full(800.0, pads, 0.0));
        assert!(!is_full(800.0, pads, 700.0));
        assert!(!is_full(800.0, pads, 743.5));
        assert!(is_full(800.0, pads, 743.75));
        assert!(is_full(800.0, pads, 744.0));
        assert!(is_full(800.0, pads, 2_000.0));
    }

    /// What the last row is given is never so little that the list slides its top up: the rows of a page are taller than the box by `SLACK` while there is room.
    #[test]
    fn a_page_with_room_is_a_little_taller_than_the_box_and_never_shorter() {
        for view in [320.0, 641.5, 800.0, 1_203.25] {
            for above in [0.0, 17.0, 119.75, 300.0] {
                let pads = (16.0, 40.0);
                let Some(min) = last_row_min(view, pads, above) else { continue };
                let total = pads.0 + above + min + pads.1;
                assert!(total >= view + SLACK - 0.001 && total <= view + SLACK + 0.001, "view {view}, above {above}: {total}");
            }
        }
    }
}
