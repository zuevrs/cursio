//! The layer of what stands on the rows of a pane (a picture, the chips and ticks of a block, the row that stands for a fold, the header of a TSP node) is drawn as far lower than it was laid
//! as the frame's own offset of the rows says (b4010). `render` lays the layer out before the element has worked out the offset of this frame (`element::prepaint`: the offset that the grid's
//! new size leaves while a divider is dragged, `resize_glide`), so it can only be laid at the offset of the frame before; the difference goes on in the prepaint pass, which runs after the
//! element's, as a draw offset (`with_element_offset`, as `widgets::tip_travel` does), so that what the layer holds and the box that a script is told of ride with the rows of the same frame.

use super::TerminalView;
use gpui_kit::{AnyElement, App, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window, point, px};

/// The layer, drawn at the offset of the frame. It makes no box of its own: the layout sees the child as if it stood in the tree itself.
pub(super) struct Lowered {
    view: Entity<TerminalView>,
    /// How far down the child was laid (the offset of the frame before).
    laid_at: f32,
    child: Option<AnyElement>,
}

impl Lowered {
    pub(super) fn new(view: Entity<TerminalView>, laid_at: f32, child: impl IntoElement) -> Lowered {
        Lowered { view, laid_at, child: Some(child.into_any_element()) }
    }
}

impl IntoElement for Lowered {
    type Element = Lowered;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Lowered {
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
        let mut child = self.child.take().expect("the layer is laid out once in a frame");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // The element of the pane came before this one in the same pass, and left the offset of this frame in the view.
        let frame = self.view.read(cx).geometry.shift;
        window.with_element_offset(point(px(0.0), px(frame - self.laid_at)), |window| child.prepaint(window, cx));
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
