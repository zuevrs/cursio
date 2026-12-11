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

/// The name that a script knows an edge by while it is drawn: `chat-code-fade-ID-before` and `chat-code-fade-ID-after` for a block of code, `chat-table-fade-ID-after` for a table.
fn edge_name_of(kind: &str, id: impl std::fmt::Display, after: bool) -> String {
    format!("chat-{kind}-fade-{id}-{}", if after { "after" } else { "before" })
}

/// The soft edges of one block, painted over its lines from the scroll that moves them: from the ground to nothing at the left, from nothing to the ground at
/// the right. It paints over the whole box of the lines and takes no press (a canvas has no hit of its own). A table has a head row on a ground of its own: `head` is its
/// height and ground, and the edge is laid in two pieces that meet where the two grounds do.
fn edges(kind: &'static str, id: usize, scroll: ScrollHandle, ground: Hsla, head: Option<(f32, Hsla)>) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint_edges(kind, id, &scroll, bounds, ground, head.map(|(height, ground)| (px(height), ground)), window),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The soft edges that `scroll` asks for, painted over `bounds`, the box of the lines: the edge of each side where there is more of the lines, in one piece or, where `head` is the height
/// and ground of a head row, in two that meet where the two grounds do. A side that has none leaves no probe.
fn paint_edges(kind: &str, id: impl std::fmt::Display, scroll: &ScrollHandle, bounds: gpui_kit::Bounds<gpui_kit::Pixels>, ground: Hsla, head: Option<(gpui_kit::Pixels, Hsla)>, window: &mut Window) {
    let (before, after) = edges_of(f32::from(scroll.offset().x), f32::from(scroll.max_offset().x));
    let band = gpui_kit::size(px(BAND).min(bounds.size.width), bounds.size.height);
    let fade = |from: Hsla, to: Hsla| gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0));
    let head_height = head.map_or(px(0.0), |(height, _)| height.max(px(0.0)).min(band.height));
    for (side, drawn) in [(false, before), (true, after)] {
        let name = edge_name_of(kind, &id, side);
        if !drawn {
            crate::probe::forget_exact(&name);
            continue;
        }
        let origin = if side { gpui_kit::point(bounds.right() - band.width, bounds.origin.y) } else { bounds.origin };
        for (top, height, ground) in [(px(0.0), head_height, head.map_or(ground, |(_, ground)| ground)), (head_height, band.height - head_height, ground)] {
            if height <= px(0.0) {
                continue;
            }
            let clear = Hsla { a: 0.0, ..ground };
            let piece = gpui_kit::Bounds::new(gpui_kit::point(origin.x, origin.y + top), gpui_kit::size(band.width, height));
            window.paint_quad(gpui_kit::fill(piece, if side { fade(clear, ground) } else { fade(ground, clear) }));
        }
        crate::probe::note(&name, gpui_kit::Bounds::new(origin, band));
    }
}

/// The room that the soft edge of a table of the library leaves at the top and the bottom of its frame: a frame may have rounded corners, and what is painted over one would show as a
/// notch of the table's ground in it. The words of a row begin about this far from its top (a row has 4 points of room and a line of 24 round a line of 15), so none is left unfaded.
const FRAME_CORNER: f32 = 8.0;

/// The soft edges of a table that the library sets and scrolls (a table of an answer in Markdown), for the hook that the library runs beside each table (`table_actions`). The library keeps the
/// scroll of a table under the key `table-scroll` and the place of the table in its words, in the state of the window as the element ids stand where it sets the table, and the hook is run in the same place,
/// so asking for that key gives the very handle that moves the table, which a host cannot be given otherwise. The edges are painted over the frame as the frame stands in this frame (the handle's
/// `bounds` are set when the library lays the table out, before this is painted), inside its hairline, and the head row of the table is a line of the prose and the room round it. Where the table
/// does not go sideways, or the key is not the library's any more, the handle is one that was never moved and nothing is painted. `ix` and `at` name the edges for a script, as they name the signs
/// under the table.
pub(super) fn over_library_table(ix: usize, at: usize, span_start: usize, ground: Hsla, head_ground: Hsla, window: &mut Window, cx: &mut App) -> AnyElement {
    let scroll = window.use_keyed_state(ElementId::from(("table-scroll", span_start)), cx, |_, _| ScrollHandle::new()).read(cx).clone();
    let name = format!("{ix}-{at}");
    // The head row is a line and the room above and under it (`table_cell`: 4 points each, in the window's rems), with the hairline of the frame above them.
    let head = |window: &Window| px(super::PROSE_LINE_DRAWN) + window.rem_size() * 0.5 + px(1.0);
    gpui_kit::canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let frame = scroll.bounds();
            let (side, corner) = (px(1.0), px(FRAME_CORNER));
            let inside = gpui_kit::Bounds::new(
                gpui_kit::point(frame.origin.x + side, frame.origin.y + corner),
                gpui_kit::size((frame.size.width - side * 2.0).max(px(0.0)), (frame.size.height - corner * 2.0).max(px(0.0))),
            );
            paint_edges("prose-table", &name, &scroll, inside, ground, Some((head(window) - corner, head_ground)), window);
        },
    )
    .absolute()
    .size_0()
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
        div().relative().w_full().child(scroller).child(edges("code", id, scroll, self.ground, None))
    }
}

/// A box that goes sideways under the wheel and the fingers where what is in it is wider than the room (a picture that an agent drew, a table of its own), and
/// says so (`sideways`), so that the swipe of the tab list is not begun over it: the fingers are the box's then, as they are over a block of code. The scroll is kept
/// under `key` for as long as the box is drawn; `scroller` is the box as its maker built it (its id, its width, what is in it). A table also says it with the soft
/// edges of a block of code (`with_edges`); a picture does not.
#[derive(IntoElement)]
pub(super) struct Aside {
    key: (&'static str, usize),
    scroller: gpui_kit::Stateful<gpui_kit::Div>,
    edges: Option<(Hsla, f32, Hsla)>,
}

impl Aside {
    pub(super) fn new(key: (&'static str, usize), scroller: gpui_kit::Stateful<gpui_kit::Div>) -> Self {
        Self { key, scroller, edges: None }
    }

    /// The soft edges over the box where it goes on: the ground of its rows, and the height and the ground of the head row above them.
    pub(super) fn with_edges(mut self, ground: Hsla, head_height: f32, head_ground: Hsla) -> Self {
        self.edges = Some((ground, head_height, head_ground));
        self
    }
}

impl RenderOnce for Aside {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window.use_keyed_state(ElementId::from(self.key), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        crate::sideways::offer(window, &scroll);
        let scroller = self.scroller.track_scroll(&scroll);
        match self.edges {
            Some((ground, height, head)) => div().relative().w_full().child(scroller).child(edges("table", self.key.1, scroll, ground, Some((height, head)))).into_any_element(),
            None => scroller.into_any_element(),
        }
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
        assert_eq!(edge_name_of("code", 7, false), "chat-code-fade-7-before");
        assert_eq!(edge_name_of("code", 7, true), "chat-code-fade-7-after");
        assert_eq!(edge_name_of("table", 7, true), "chat-table-fade-7-after");
    }
}
