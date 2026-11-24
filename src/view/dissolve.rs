//! The picture of a pane's text that a re-wrap dissolves from (`resize_rewrap = "cross-fade"`).
//!
//! Each frame the element keeps what it drew of the cells: the fills behind them, the shaped lines, the underlines and the glyphs that are held
//! to their cells, all in points from the pane's own corner, so that a pane that moved while it was dragged still shows them where its text was.
//! When the grid takes a new width, the frame before it is what the new one is laid over: the old picture is painted again, opaque at first
//! and fainter by the frame, in an element of its own that GPUI gives the opacity to (the window's own layer opacity is not offered to
//! a view), so that the text of the new lines shows through as the old goes.
//!
//! The cursor, the selection and what the person points at are no part of it: they are drawn over the dissolve, in their new places.

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Hsla, IntoElement, ParentElement as _, Pixels, Point, ShapedLine, Size, Styled as _, TextAlign,
    Window, canvas, div, fill, point,
};
use std::rc::Rc;

/// What one frame drew of the cells of a pane, from the pane's corner.
pub struct Picture {
    /// The colour of the pane's ground, which the dissolve has to cover what is under it with.
    ground: Hsla,
    rects: Vec<(Bounds<Pixels>, Hsla)>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    underlines: Vec<(Bounds<Pixels>, Hsla)>,
    fitted: Vec<(Bounds<Pixels>, Point<Pixels>, ShapedLine)>,
    blocks: Vec<(Bounds<Pixels>, char, Hsla)>,
    cell_h: Pixels,
    text_dx: Pixels,
    strokes: Vec<Pixels>,
}

/// What the element has of a frame's cells, in window points, to be kept.
pub struct Cells<'a> {
    pub ground: Hsla,
    pub rects: &'a [(Bounds<Pixels>, Hsla)],
    pub lines: &'a [(Point<Pixels>, ShapedLine)],
    pub underlines: &'a [(Bounds<Pixels>, Hsla)],
    pub fitted: &'a [(Bounds<Pixels>, Point<Pixels>, ShapedLine)],
    pub blocks: &'a [(Bounds<Pixels>, char, Hsla)],
    pub cell_h: Pixels,
    pub text_dx: Pixels,
    pub strokes: &'a [Pixels],
}

impl Picture {
    /// The picture of a frame whose pane has its corner at `origin`.
    pub fn of(origin: Point<Pixels>, cells: Cells<'_>) -> Picture {
        let bounds = |area: &Bounds<Pixels>| Bounds::new(area.origin - origin, area.size);
        let place = |at: &Point<Pixels>| *at - origin;
        Picture {
            ground: cells.ground,
            rects: cells.rects.iter().map(|(area, colour)| (bounds(area), *colour)).collect(),
            lines: cells.lines.iter().map(|(at, line)| (place(at), line.clone())).collect(),
            underlines: cells.underlines.iter().map(|(area, colour)| (bounds(area), *colour)).collect(),
            fitted: cells.fitted.iter().map(|(room, at, line)| (bounds(room), place(at), line.clone())).collect(),
            blocks: cells.blocks.iter().map(|(cell, ch, colour)| (bounds(cell), *ch, *colour)).collect(),
            cell_h: cells.cell_h,
            text_dx: cells.text_dx,
            strokes: cells.strokes.to_vec(),
        }
    }

    /// The picture as an element of `size` that is `opacity` opaque: laid out at the pane's corner by the caller (`prepaint_as_root`) and painted
    /// in the pane's mask.
    pub fn layer(self: &Rc<Self>, size: Size<Pixels>, opacity: f32) -> AnyElement {
        let picture = Rc::clone(self);
        div()
            .w(size.width)
            .h(size.height)
            .opacity(opacity.clamp(0.0, 1.0))
            .child(canvas(|_, _, _| (), move |bounds, (), window, cx| picture.paint(bounds.origin, bounds, window, cx)).w(size.width).h(size.height))
            .into_any_element()
    }

    fn paint(&self, origin: Point<Pixels>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let at = |rel: &Point<Pixels>| point(origin.x + rel.x, origin.y + rel.y);
        let area = |rel: &Bounds<Pixels>| Bounds::new(at(&rel.origin), rel.size);
        window.paint_quad(fill(bounds, self.ground));
        for (rect, colour) in &self.rects {
            window.paint_quad(fill(area(rect), *colour));
        }
        for (rel, line) in &self.lines {
            let spot = point(at(rel).x + self.text_dx, at(rel).y);
            let _ = line.paint(spot, self.cell_h, TextAlign::Left, None, window, cx);
            for stroke in &self.strokes {
                let _ = line.paint(point(spot.x + *stroke, spot.y), self.cell_h, TextAlign::Left, None, window, cx);
            }
        }
        for (rect, colour) in &self.underlines {
            window.paint_quad(fill(area(rect), *colour));
        }
        for (room, rel, line) in &self.fitted {
            let spot = at(rel);
            window.with_content_mask(Some(ContentMask { bounds: area(room) }), |window| {
                let _ = line.paint(spot, self.cell_h, TextAlign::Left, None, window, cx);
                for stroke in &self.strokes {
                    let _ = line.paint(point(spot.x + *stroke, spot.y), self.cell_h, TextAlign::Left, None, window, cx);
                }
            });
        }
        for (cell, ch, colour) in &self.blocks {
            crate::blocks::paint(window, area(cell), *ch, *colour);
        }
    }
}
