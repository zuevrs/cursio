//! The lines of a block of code that go on past the edge of the block, and the soft edge that says so. A wheel or a swipe moves them along (`code_inside`);
//! where there is more of them before the left edge or after the right one, they give way to the block's own ground over the last points on that side, so that
//! a line that the edge cuts is seen to go on and not to end there. The edges are painted after the lines are laid out, in the frame that laid them out: what a
//! view reads of a scroll when it is built is the last frame's, and a block that has just come in would show no edge until something else moved. Nothing here
//! asks for a frame.

use super::*;
use gpui_kit::{ElementId, Hsla, RenderOnce, ScrollHandle};

/// How wide the soft edge is, in points: wide enough to be seen at the end of a line, narrow enough to leave the letters beside it alone.
pub(super) const BAND: f32 = 24.0;

/// Whether there is more of the lines before the left edge and after the right one, from where they stand: how far they were taken along (an offset is never
/// above 0) and how far they can go. A point of play is not more.
pub(super) fn edges_of(offset: f32, most: f32) -> (bool, bool) {
    let at = -offset;
    (at > 1.0, most - at > 1.0)
}

/// The name that a script knows an edge by while it is drawn: `chat-code-fade-ID-before` and `chat-code-fade-ID-after`.
fn edge_name(id: usize, after: bool) -> String {
    format!("chat-code-fade-{id}-{}", if after { "after" } else { "before" })
}

/// The soft edges of one block, painted over its lines from the scroll that moves them: from the ground to nothing at the left, from nothing to the ground at
/// the right. It paints over the whole box of the lines and takes no press (a canvas has no hit of its own).
fn edges(id: usize, scroll: ScrollHandle, ground: Hsla) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (before, after) = edges_of(f32::from(scroll.offset().x), f32::from(scroll.max_offset().x));
            let clear = Hsla { a: 0.0, ..ground };
            let band = gpui_kit::size(px(BAND).min(bounds.size.width), bounds.size.height);
            let fade = |from: Hsla, to: Hsla| gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0));
            for (side, drawn) in [(false, before), (true, after)] {
                let name = edge_name(id, side);
                if !drawn {
                    crate::probe::forget_exact(&name);
                    continue;
                }
                let origin = if side { gpui_kit::point(bounds.right() - band.width, bounds.origin.y) } else { bounds.origin };
                let place = gpui_kit::Bounds::new(origin, band);
                window.paint_quad(gpui_kit::fill(place, if side { fade(clear, ground) } else { fade(ground, clear) }));
                crate::probe::note(&name, place);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The lines of a block in a box that the wheel and a swipe move along, with the soft edges over it where the lines go on. The scroll is kept under the
/// block's number for as long as the block is drawn.
#[derive(IntoElement)]
pub(super) struct SideScroll {
    id: usize,
    lines: AnyElement,
    ground: Hsla,
}

impl SideScroll {
    pub(super) fn new(id: usize, lines: AnyElement, ground: Hsla) -> Self {
        Self { id, lines, ground }
    }
}

impl RenderOnce for SideScroll {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let scroll = window.use_keyed_state(ElementId::from(("code-scroll", id)), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        // The swipe of the tab list is not begun over a block that goes sideways: the fingers are the block's (`sideways`).
        crate::sideways::offer(window, &scroll);
        // The scroller is a flex row: a box that is not one gives its child the width of the pane, so a line that is longer was cut at the edge and nothing could
        // be moved. The lines are one box that is as wide as the longest of them and at least as wide as the pane, and the wheel and the swipe move it.
        let scroller = div().id(("code-lines", id)).w_full().flex().overflow_x_scroll().track_scroll(&scroll).child(self.lines);
        div().relative().w_full().child(scroller).child(edges(id, scroll, self.ground))
    }
}

/// A box that goes sideways under the wheel and the fingers where what is in it is wider than the room (a picture that an agent drew, a table of its own), and
/// says so (`sideways`), so that the swipe of the tab list is not begun over it: the fingers are the box's then, as they are over a block of code. The scroll is kept
/// under `key` for as long as the box is drawn; `scroller` is the box as its maker built it (its id, its width, what is in it).
#[derive(IntoElement)]
pub(super) struct Aside {
    key: (&'static str, usize),
    scroller: gpui_kit::Stateful<gpui_kit::Div>,
}

impl Aside {
    pub(super) fn new(key: (&'static str, usize), scroller: gpui_kit::Stateful<gpui_kit::Div>) -> Self {
        Self { key, scroller }
    }
}

impl RenderOnce for Aside {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window.use_keyed_state(ElementId::from(self.key), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        crate::sideways::offer(window, &scroll);
        self.scroller.track_scroll(&scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_say_where_there_is_more_of_the_lines_from_where_they_stand() {
        // At rest there is more after the right edge only; in the middle on both sides; at the far end before the left only; and where all fit, none.
        assert_eq!(edges_of(0.0, 300.0), (false, true));
        assert_eq!(edges_of(-120.0, 300.0), (true, true));
        assert_eq!(edges_of(-300.0, 300.0), (true, false));
        assert_eq!(edges_of(0.0, 0.0), (false, false));
        // A point of play at either end is not more (a rounding of the layout would show an edge that leads nowhere), and two points are.
        assert_eq!(edges_of(-0.4, 300.4), (false, true));
        assert_eq!(edges_of(-299.4, 300.0), (true, false));
        assert_eq!(edges_of(-2.0, 302.0), (true, true));
        // A line of five thousand letters, a long way along it.
        assert_eq!(edges_of(-31_000.0, 40_000.0), (true, true));
    }

    #[test]
    fn the_name_of_an_edge_says_the_block_and_the_side() {
        assert_eq!(edge_name(7, false), "chat-code-fade-7-before");
        assert_eq!(edge_name(7, true), "chat-code-fade-7-after");
    }
}
