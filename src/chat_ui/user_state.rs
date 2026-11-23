//! What the card of a sent message shows of the Thread around it. Dimmed (b3261; Cursor's `.human-dimmed .composer-human-message`, half the ink, whole again where the pointer is): the
//! messages that the box which edits another one, or the question about going back to one, leaves out of what is being done.

use super::*;
use gpui_kit::RenderOnce;

/// How much of its ink a dimmed message keeps.
pub(super) const DIMMED: f32 = 0.5;

/// Whether the message at `ix` is dimmed. `editing` is the message whose box is open, and `going_back_to` the one that the question about going back is asked under: every message
/// but the one that is edited is out of what is being done, and going back takes out what comes after the message it goes back to.
pub(super) fn dimmed(ix: usize, editing: Option<usize>, going_back_to: Option<usize>) -> bool {
    editing.is_some_and(|open| open != ix) || going_back_to.is_some_and(|back| ix > back)
}

/// The row of a dimmed message: it keeps `DIMMED` of its ink, and all of it where the pointer is on the message (`lit`, which the Thread tells as it does for the buttons of a message,
/// `ChatView::strip_hover`). A change between the two is a fade over `COME`, as the buttons of a message fade (`cards::pointed_fade`), and none where motion is not wanted.
#[derive(IntoElement)]
pub(super) struct Dim {
    ix: usize,
    lit: bool,
    row: AnyElement,
}

impl Dim {
    pub(super) fn new(ix: usize, lit: bool, row: AnyElement) -> Self {
        Dim { ix, lit, row }
    }
}

impl RenderOnce for Dim {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The kit's transition runs on the wall clock, which a run that steps its motion by hand cannot step: there the ink is what it ends up as, at once.
        let time = if widgets::moves() && !widgets::step_mode() { widgets::Tempo::COME.time } else { Duration::ZERO };
        let id: gpui_kit::ElementId = ("msg-dim", self.ix).into();
        let kept = gpui_kit::base::motion::transition(id, if self.lit { 1.0_f32 } else { DIMMED }, gpui_kit::base::motion::Transition::new(time), window, cx);
        crate::probe::with_opacity(kept, (0.0, 0.0), div().w_full().opacity(kept).child(self.row))
    }
}

/// The last place of the corner of the message that the turn which runs answers (b3262; Cursor's `.generating-spinner`, which its Stop takes the place of on the hover of the message):
/// an arc that turns, there at rest, and `stop` in the same box where the pointer is on the message (`on`, as the Thread holds it). One fade over `COME` takes the one out and the other
/// in, and none where motion is not wanted. The arc is `msg-busy-N`, the button is `msg-stop-N` (named by whoever made it), and both stand in a box of the size of a button of the corner,
/// so that nothing moves when they change. A turn that is over leaves the box, and the corner is what it was.
pub(super) fn running_slot(ix: usize, on: bool, stop: AnyElement, theme: Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let time = if widgets::moves() && !widgets::step_mode() { widgets::Tempo::COME.time } else { Duration::ZERO };
    let id: gpui_kit::ElementId = ("msg-stop-fade", ix).into();
    let shown = gpui_kit::base::motion::transition(id, if on { 1.0_f32 } else { 0.0 }, gpui_kit::base::motion::Transition::new(time), window, cx);
    // The picture of a button of the corner is the small one of the three (`ICON_SMALL`), and so is the arc.
    let arc = named(
        div().absolute().inset_0().flex().items_center().justify_center().opacity(1.0 - shown).child(widgets::spinner(crate::controls::ICON_SMALL, dim(theme), ("msg-busy-arc", ix))),
        move || format!("msg-busy-{ix}"),
    );
    let button = div().absolute().inset_0().flex().items_center().justify_center().opacity(shown).child(stop);
    div()
        .relative()
        .flex_none()
        .size(px(STRIP))
        .child(crate::probe::with_opacity(1.0 - shown, (0.0, 0.0), arc))
        .child(crate::probe::with_opacity(shown, (0.0, 0.0), button))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_dimmed_while_another_is_edited_and_while_going_back_to_one_before_it() {
        // Nothing is open: nothing is dimmed.
        assert!(!dimmed(0, None, None) && !dimmed(5, None, None));
        // The box that edits message 3 is open: every other message is dimmed, and that one is the box.
        assert!(dimmed(0, Some(3), None) && dimmed(6, Some(3), None));
        assert!(!dimmed(3, Some(3), None));
        // The question about going back to message 3: what comes after it is dimmed (going back takes it out of the Thread), it and what is before it are not.
        assert!(dimmed(4, None, Some(3)) && dimmed(6, None, Some(3)));
        assert!(!dimmed(3, None, Some(3)) && !dimmed(0, None, Some(3)));
    }
}
