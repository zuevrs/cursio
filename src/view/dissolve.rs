//! The picture of a pane's text that a re-wrap dissolves from (`resize_rewrap = "cross-fade"`).
//!
//! Each frame the element keeps what it drew of the cells: the fills behind them, the shaped lines, the underlines and the glyphs that are held
//! to their cells, in window points as the frame painted them, and the corner of the pane they were drawn from, so that a pane that moved while it was dragged still shows them where its text was.
//! The lists are shared with the frame that painted them (`Lists` behind an `Rc`), so keeping them for the next frame copies nothing.
//! When the grid takes a new width, the frame before it is what the new one is laid over: the old picture is painted again, as strong at first
//! and fainter by the frame, in an element of its own that GPUI gives the opacity to (the window's own layer opacity is not offered to
//! a view), so that the old lines go as the new ones stay. It is the fills behind the cells and the glyphs, as the grid paints them, and no
//! ground of its own: the pane's card is under the old lines and the new, and a solid ground in the pane's colour laid over a translucent card
//! lit the whole pane, for as long as each dissolve lasted, by the step between the two.
//!
//! The cursor, the selection and what the person points at are no part of it: they are drawn over the dissolve, in their new places.

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Hsla, IntoElement, ParentElement as _, Pixels, Point, ShapedLine, Size, Styled as _, TextAlign,
    Window, canvas, div, fill, point,
};
use std::rc::Rc;

/// What one frame drew of the cells of a pane, in window points: what the frame paints from, and what a picture keeps of it.
#[derive(Default)]
pub struct Lists {
    pub rects: Vec<(Bounds<Pixels>, Hsla)>,
    pub lines: Vec<(Point<Pixels>, ShapedLine)>,
    /// Segments of double, dotted, and dashed underlines drawn over cell backgrounds.
    pub underlines: Vec<(Bounds<Pixels>, Hsla)>,
    /// Glyphs drawn on their own, each held to the cells it was given.
    pub fitted: Vec<(Bounds<Pixels>, Point<Pixels>, ShapedLine)>,
    pub blocks: Vec<(Bounds<Pixels>, char, Hsla)>,
}

/// What one frame drew of the cells of a pane, and where the pane's corner was.
pub struct Picture {
    /// Where the pane's corner was in the window when the lists were drawn.
    corner: Point<Pixels>,
    lists: Rc<Lists>,
    cell_h: Pixels,
    text_dx: Pixels,
    strokes: Vec<Pixels>,
}

/// What the element has of a frame's cells to keep.
pub struct Cells<'a> {
    pub lists: &'a Rc<Lists>,
    pub cell_h: Pixels,
    pub text_dx: Pixels,
    pub strokes: &'a [Pixels],
}

/// Where a point that was drawn with the pane's corner at `corner` lies when the pane's corner is at `origin`: as far from it as it was from the old one.
fn moved(at: Point<Pixels>, corner: Point<Pixels>, origin: Point<Pixels>) -> Point<Pixels> {
    point(origin.x + (at.x - corner.x), origin.y + (at.y - corner.y))
}

impl Picture {
    /// The picture of a frame whose pane has its corner at `corner`.
    pub fn of(corner: Point<Pixels>, cells: Cells<'_>) -> Picture {
        Picture { corner, lists: Rc::clone(cells.lists), cell_h: cells.cell_h, text_dx: cells.text_dx, strokes: cells.strokes.to_vec() }
    }

    /// The picture as an element of `size` that is `opacity` opaque: laid out at the pane's corner by the caller (`prepaint_as_root`) and painted
    /// in the pane's mask. Where the lists hold nothing it paints nothing, so what lies under it shows as it is.
    pub fn layer(self: &Rc<Self>, size: Size<Pixels>, opacity: f32) -> AnyElement {
        let picture = Rc::clone(self);
        div()
            .w(size.width)
            .h(size.height)
            .opacity(opacity.clamp(0.0, 1.0))
            .child(canvas(|_, _, _| (), move |bounds, (), window, cx| picture.paint(bounds.origin, window, cx)).w(size.width).h(size.height))
            .into_any_element()
    }

    fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let at = |drawn: &Point<Pixels>| moved(*drawn, self.corner, origin);
        let area = |drawn: &Bounds<Pixels>| Bounds::new(at(&drawn.origin), drawn.size);
        let lists = &*self.lists;
        for (rect, colour) in &lists.rects {
            window.paint_quad(fill(area(rect), *colour));
        }
        for (drawn, line) in &lists.lines {
            let spot = point(at(drawn).x + self.text_dx, at(drawn).y);
            let _ = line.paint(spot, self.cell_h, TextAlign::Left, None, window, cx);
            for stroke in &self.strokes {
                let _ = line.paint(point(spot.x + *stroke, spot.y), self.cell_h, TextAlign::Left, None, window, cx);
            }
        }
        for (rect, colour) in &lists.underlines {
            window.paint_quad(fill(area(rect), *colour));
        }
        for (room, drawn, line) in &lists.fitted {
            let spot = at(drawn);
            window.with_content_mask(Some(ContentMask { bounds: area(room) }), |window| {
                let _ = line.paint(spot, self.cell_h, TextAlign::Left, None, window, cx);
                for stroke in &self.strokes {
                    let _ = line.paint(point(spot.x + *stroke, spot.y), self.cell_h, TextAlign::Left, None, window, cx);
                }
            });
        }
        for (cell, ch, colour) in &lists.blocks {
            crate::blocks::paint(window, area(cell), *ch, *colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{hsla, px, size};

    fn cells(lists: &Rc<Lists>) -> Cells<'_> {
        Cells { lists, cell_h: px(20.0), text_dx: px(0.0), strokes: &[] }
    }

    #[test]
    fn a_picture_keeps_the_lists_of_the_frame_that_drew_them_and_copies_none() {
        let lists = Rc::new(Lists { rects: vec![(Bounds::new(point(px(10.0), px(20.0)), size(px(8.0), px(16.0))), hsla(0.5, 0.5, 0.5, 1.0))], ..Lists::default() });
        let picture = Picture::of(point(px(5.0), px(6.0)), cells(&lists));
        assert!(Rc::ptr_eq(&picture.lists, &lists), "the picture holds the frame's own lists");
        assert_eq!(Rc::strong_count(&lists), 2, "the frame's and the picture's, and no third copy");
        assert_eq!(picture.corner, point(px(5.0), px(6.0)));
        drop(picture);
        assert_eq!(Rc::strong_count(&lists), 1, "the frame keeps them when the picture goes");
    }

    #[test]
    fn a_pane_that_moved_since_shows_what_it_drew_as_far_from_its_corner_as_it_was() {
        let (corner, drawn) = (point(px(100.0), px(60.0)), point(px(110.0), px(70.0)));
        assert_eq!(moved(drawn, corner, corner), drawn, "a pane that stayed paints where it drew");
        assert_eq!(moved(drawn, corner, point(px(130.0), px(72.0))), point(px(140.0), px(82.0)), "a pane that was dragged 30 right and 12 down takes its text with it");
        assert_eq!(moved(drawn, corner, point(px(90.0), px(0.0))), point(px(100.0), px(10.0)), "and one that went up and left too");
    }
}
