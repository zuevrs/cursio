//! The Thread's last picture while a switch to the agent's own screen is on its way (build226, and design45 for what it is now).
//!
//! The wait used to be a card of `Opening NAME in Terminal...` over a pane with nothing in it: the Thread that the person was reading went at the press, and for the second
//! or two that the agent's screen takes to draw there was a card and a bare pane. The pane now keeps the view of the Thread (`Switching::old`) and goes on drawing it as it was
//! at the press: the last frame it had, in its own ink (nothing dims it and nothing covers it), with no timer running in it and no find strip. The pointer does not reach it, but the wheel
//! does, so that it can still be read and scrolled while the screen opens. The wait is said in the head of the pane (`switch_wait`). The screen comes in over the picture while the picture
//! goes out, and the Thread is let go of then; it is let go of at once when the start fails, when it is given up on, or when the switch is undone (the pane that was switched goes
//! with it). Where the Thread cannot be kept (it never drew, or the pane is not a Thread that is switched to a screen) there is no picture, and the body of the pane is bare until the
//! screen has drawn.
//!
//! What is kept is the Thread's own view and not a copy of what it drew, so what it shows is what it holds: the rows, the place the list was read at, the field with
//! what was typed in it. What it reads from the window about its pane (the chips of the branch, the roster of helpers, the git bar) is no longer there, as the pane is
//! gone, and those parts of the picture are left out; the rest stands where it stood.

use super::*;
use crate::chat_ui::ChatView;
use gpui_kit::AnyElement;

/// The room that the body of a pane keeps round the Thread's view (`pane_view::pane_body`), kept round the picture too so that it stands where the Thread stood.
const SIDE: f32 = 12.0;
const FOOT: f32 = 10.0;

/// An element that lays out and paints what it holds with motion off (`widgets::still`): what moves in it does not, and what asks for a frame does not ask.
struct Still {
    inner: AnyElement,
}

impl gpui_kit::IntoElement for Still {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl gpui_kit::Element for Still {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> (gpui_kit::LayoutId, ()) {
        (widgets::still(|| self.inner.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        _: gpui_kit::Bounds<gpui_kit::Pixels>,
        _: &mut (),
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) {
        widgets::still(|| self.inner.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        _: gpui_kit::Bounds<gpui_kit::Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) {
        widgets::still(|| self.inner.paint(window, cx));
    }
}

impl Workspace {
    /// The view of the Thread that a switch leaves behind, to be kept as the picture of the pane: the pane's own, where it is a Thread that is switched to the agent's screen and
    /// it has drawn at least once. A Thread that never drew has no picture to keep.
    pub(super) fn picture_to_keep(&self, id: PaneId, from: Form, cx: &gpui_kit::App) -> Option<Entity<ChatView>> {
        if from != Form::Chat {
            return None;
        }
        self.panes.get(&id)?.chat.clone().filter(|chat| chat.read(cx).has_drawn())
    }

    /// The picture of the pane `id`, if its switch kept one: the Thread, still, as it was, with a guard over it that takes the pointer and lets the wheel through. While the screen
    /// comes in (`going`) it goes out over `GOES_OUT`, so that it is one movement and the screen is not drawn over a picture that is still there.
    pub(super) fn picture_under(&self, id: PaneId, held: &super::switch_cover::Switching, going: bool) -> Option<AnyElement> {
        let view = held.old.clone()?;
        let thread = div().absolute().inset_0().px(px(SIDE)).pb(px(FOOT)).child(Still { inner: div().size_full().child(view).into_any_element() });
        // Nothing of the Thread is pressed, pointed at or selected while the screen opens (a click would put a cursor into a field that is going), but the wheel reaches it.
        let guard = div().absolute().inset_0().block_mouse_except_scroll();
        let picture = probe::named(div().absolute().inset_0().child(thread).child(guard), || "switch-picture".to_string());
        if going && widgets::moves() {
            Some(widgets::eased(true, picture, ("switch-picture-out", id), super::switch_cover::GOES_OUT, |picture, done| picture.opacity(1.0 - widgets::settle(done))))
        } else {
            Some(picture.into_any_element())
        }
    }
}
