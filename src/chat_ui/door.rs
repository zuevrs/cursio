//! A door of a wait in a box one line high that wraps (`live_line::ways_out`, the pill of a start): where the wrap sent it to the line that the box has no height for, it is left out whole, and not
//! only out of sight. It is not drawn, it is not under a click and it takes no key, as a part that `narrow::one_line` leaves out is not there at all: a door that cannot be seen is not to be pressed
//! with the keyboard either (a button is a tab stop, and a press of Return on it does what its words say).

use gpui_kit::{AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window};
use std::cell::Cell;
use std::rc::Rc;

/// Where the first line of a box of doors stands (its top, in the window's points): said by the first door of the box as it is placed, and read by the doors after it.
pub(super) type FirstLine = Rc<Cell<Option<f32>>>;

pub(super) struct Door {
    line: FirstLine,
    child: Option<AnyElement>,
}

impl Door {
    pub(super) fn new(line: &FirstLine, child: impl IntoElement) -> Door {
        Door { line: line.clone(), child: Some(child.into_any_element()) }
    }
}

impl IntoElement for Door {
    type Element = Door;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Door {
    type RequestLayoutState = AnyElement;
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("a door is laid out once in a frame");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) -> bool {
        let top = f32::from(bounds.origin.y);
        let first = self.line.get().unwrap_or_else(|| {
            self.line.set(Some(top));
            top
        });
        // A door on a later line is lower by the height of a door at least; half of one is as far from a door that stands beside the first as from one that stands under it.
        let on_first_line = top < first + f32::from(bounds.size.height) / 2.0;
        if on_first_line {
            child.prepaint(window, cx);
        }
        on_first_line
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, _bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, on_first_line: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        if *on_first_line {
            child.paint(window, cx);
        }
    }
}
