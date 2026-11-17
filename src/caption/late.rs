//! A place in the tree that is asked what it draws only when the layout of the frame reaches it, which is after everything before it in the tree has been made.
//!
//! The window's three buttons are drawn by the shell, which renders before the workspace in the same frame, and whether they are drawn at all is the workspace's to say
//! (`pill::tell`: a window that hides them at rest, under its pointer). The layout of a frame goes through the tree in its order, and the workspace is made when it is reached, so
//! a child put after the content asks `pill::taken` then, and is told what the workspace said in THIS frame. What it said in the frame before is not the answer: a page of the
//! shell that stands where the workspace stood does not say anything, and the buttons are there to be drawn.

use gpui_kit::{AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window};

/// The child, made by `make` when its layout is asked for; none draws nothing and takes no room.
pub(super) struct Late<F> {
    make: Option<F>,
}

impl<F> Late<F> {
    pub(super) fn new(make: F) -> Self {
        Late { make: Some(make) }
    }
}

impl<F: FnOnce(&Window) -> Option<AnyElement> + 'static> IntoElement for Late<F> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<F: FnOnce(&Window) -> Option<AnyElement> + 'static> Element for Late<F> {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Option<AnyElement>) {
        match self.make.take().and_then(|make| make(window)) {
            // The child's own box is this one's: it stands in the tree as if it were put there itself.
            Some(mut child) => (child.request_layout(window, cx), Some(child)),
            None => (window.request_layout(Style { display: Display::None, ..Style::default() }, [], cx), None),
        }
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, child: &mut Option<AnyElement>, window: &mut Window, cx: &mut App) {
        if let Some(child) = child {
            child.prepaint(window, cx);
        }
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, child: &mut Option<AnyElement>, _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
    }
}
