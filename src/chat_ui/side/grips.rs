//! The person's hand on the card of a side (`build279_side_card_moves_and_resizes`, his A818: "can the Ask on the side window be moved somehow, or made
//! another size?"): the head carries the card (the open hand over it), the left edge makes it wider, the bottom edge makes it taller and the corner between
//! them does both, each with a strip of six points that is not drawn at rest and a quiet line under the pointer. A double press on the head puts the card
//! back to the place and the size it comes with. A sheet (a pane under 480 points) has none of it: a sheet is not carried.
//!
//! What a press holds and where a drag goes is arithmetic and lives in `layout` (`Held`, `dragged`); here is what the card draws for it and what it does
//! with the pointer. The drag is GPUI's: the root of the card listens to it (`drag_to`), so the pointer is followed wherever it goes, over the Thread, the
//! rail or out of the window, and not only while it is over the strip. Nothing is animated: the card is where the pointer puts it, as a window is. A press
//! on the head or an edge never takes the keyboard from the card's field and never begins a selection of the words round it.

use super::*;
use crate::config::SideCardState;
use crate::scale;
use gpui_kit::{Div, Stateful};

/// How wide the strip of an edge is. It lies inside the card, over the padding that the card keeps at its sides and its foot, so that it covers no letter and
/// no button.
const EDGE: f32 = 6.0;
/// How far from the corner of the card both edges are taken at once: the side of the square in the corner. (Not called `CORNER`: the look's grep for the
/// corners reads a constant by its name, and a second `CORNER` would make `anatomy::CORNER` ambiguous to it.)
const SQUARE: f32 = 14.0;
/// The quiet line under the pointer: how thick it is (a hairline with square ends: two points have no corner to round), and how far from the card's rounded
/// corners it begins.
const LINE: f32 = 2.0;
const LINE_INSET: f32 = 10.0;

/// What is carried while the hand has the card. Nothing is drawn for it (the card itself moves); it is the payload that makes GPUI follow the pointer for the
/// drag wherever it goes, which a listener that waits for the pointer to be over the head would not.
#[derive(Clone, Copy)]
pub(super) struct Taken;

/// What follows the pointer while the card is taken: nothing.
struct Unseen;

impl Render for Unseen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl SideCard {
    /// The head of the card as a hold: the open hand over it, a press holds the card, a double press puts it back, and a drag from it carries it.
    pub(super) fn carry_by(&self, head: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        head.cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseDownEvent, window, cx| this.grab(layout::Grip::Head, event, window, cx)))
            .on_drag(Taken, |_, _, _, cx| cx.new(|_| Unseen))
    }

    /// The root of the card listens to the drag of the head and of the edges, once for all of them, wherever the pointer is.
    pub(super) fn listen_to_the_hand(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_drag_move::<Taken>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<Taken>, _, cx| this.drag_to(&event.event, cx)))
    }

    /// The three strips that size the card, over its left edge, its bottom edge and the corner between them, each with the line that is drawn under the
    /// pointer and the cursor that says what it does. They come last in the card, so that they are over what the card holds at its edge.
    pub(super) fn grips(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let line = |group: &SharedString| {
            div().absolute().bg(gpui_kit::transparent_black()).group_hover(group.clone(), move |style| style.bg(theme.text_faint))
        };
        let hold = |name: &'static str, grip: layout::Grip, strip: Stateful<Div>, cx: &mut Context<Self>| -> AnyElement {
            let strip = match grip {
                layout::Grip::Left => strip.cursor_col_resize(),
                layout::Grip::Bottom => strip.cursor_row_resize(),
                _ => strip.cursor_nesw_resize(),
            };
            named(
                strip
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| this.grab(grip, event, window, cx)))
                    .on_drag(Taken, |_, _, _, cx| cx.new(|_| Unseen)),
                move || name.to_string(),
            )
            .into_any_element()
        };
        let (at_left, at_foot, at_corner) = (SharedString::from("chat-side-grip-left-hit"), SharedString::from("chat-side-grip-bottom-hit"), SharedString::from("chat-side-grip-corner-hit"));
        let left = div()
            .id("chat-side-grip-left")
            .group(at_left.clone())
            .absolute()
            .left_0()
            .top_0()
            .bottom(px(SQUARE))
            .w(px(EDGE))
            .child(line(&at_left).left(px(1.0)).top(px(LINE_INSET)).bottom(px(LINE_INSET)).w(px(LINE)));
        let foot = div()
            .id("chat-side-grip-bottom")
            .group(at_foot.clone())
            .absolute()
            .left(px(SQUARE))
            .right_0()
            .bottom_0()
            .h(px(EDGE))
            .child(line(&at_foot).bottom(px(1.0)).left(px(LINE_INSET)).right(px(LINE_INSET)).h(px(LINE)));
        // The corner shows the two edges it takes, short: an L in the corner of the card.
        let corner = div()
            .id("chat-side-grip-corner")
            .group(at_corner.clone())
            .absolute()
            .left_0()
            .bottom_0()
            .size(px(SQUARE))
            .child(line(&at_corner).left(px(4.0)).bottom(px(4.0)).w(px(LINE)).h(px(8.0)))
            .child(line(&at_corner).left(px(4.0)).bottom(px(4.0)).w(px(8.0)).h(px(LINE)));
        vec![
            hold("chat-side-grip-left", layout::Grip::Left, left, cx),
            hold("chat-side-grip-bottom", layout::Grip::Bottom, foot, cx),
            hold("chat-side-grip-corner", layout::Grip::Corner, corner, cx),
        ]
    }

    /// A press on the head or an edge: what it holds is taken as it is drawn now. A press on the field's keyboard is not a press on the field: it stays where
    /// it is, and the words round the head are not selected. A double press on the head puts the card back (an edge has no second meaning: it holds again).
    fn grab(&mut self, grip: layout::Grip, event: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.prevent_default();
        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
        // An edge lies over the head's own height at the top of the card, and the head is under it: the press is the edge's alone, and goes no further to the head
        // (which would hold the card to carry it instead of sizing it).
        if grip != layout::Grip::Head {
            cx.stop_propagation();
        }
        if grip == layout::Grip::Head && event.click_count >= 2 {
            self.held = None;
            self.keep(None, cx);
            return;
        }
        let size = self.shown.get();
        let carried = layout::carried(self.room.get(), self.made.as_ref(), size);
        let from = (scale::design(f32::from(event.position.x)), scale::design(f32::from(event.position.y)));
        self.held = Some(layout::Held { grip, from, size, carried, before: self.made });
    }

    /// The pointer moved while the card is taken: the card is where the pointer puts it. A move with the button no longer down lets go (the drag ended where
    /// no event of the button's was seen, as a press outside the window does).
    fn drag_to(&mut self, event: &gpui_kit::MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(held) = self.held else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.held = None;
            return;
        }
        let to = (scale::design(f32::from(event.position.x)), scale::design(f32::from(event.position.y)));
        self.keep(layout::dragged(self.room.get(), &held, to), cx);
    }

    /// What the hand made of the card is `made` now: the window is given it for the next card and for the layout file, and the card is drawn again.
    fn keep(&mut self, made: Option<SideCardState>, cx: &mut Context<Self>) {
        if made == self.made {
            return;
        }
        self.made = made;
        self.memory.set(made);
        cx.emit(Kept);
        cx.notify();
    }

    /// What the hand has made of the card, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn made_by_hand(&self) -> Option<SideCardState> {
        self.made
    }
}
