//! The skin of a surface: its fill and its ring, drawn as outlines whose corners are continuous (`continuous.rs`).
//!
//! GPUI draws a box as one quad whose corners are circles and has no way to say another corner, so a surface that is to bend as the surfaces of
//! Rex Beta do keeps its box for what a box is for (its place, its size, its room, its clip and its lift) and gives its fill and its ring to skins:
//! a canvas laid over the box's own edge that fills one path for the fill, and one more for the ring (what lies between the outline and the
//! outline of the box a ring's width inside it, `continuous::plan`).
//!
//! A box paints its fill under what it holds and its border over it, so a surface lays two skins: the one that has the fill is the box's first
//! child and the one that has the ring is its last. The box says its border width (`border_1()`, so that what it holds is laid out inside the
//! ring as it was) and no colour for it, and no fill (`bg`), or those would be drawn again with circular corners round the skin's. A box with no
//! colour on its border clips what it holds at its outer edge and not at its padding box, a point more on each side, which the ring covers.
//!
//! A path is drawn with four samples to the pixel where a quad has an exact edge, so a skin's curves are a little coarser than a box's. Its
//! straight sides are put on the pixels of the display first (`Area::snapped`) and are as sharp as a quad's.
//!
//! GPUI keeps no view of the paths of a frame, and the tests of a window read what was painted as quads (`Window::painted_quads`), so under test a
//! skin also lays the quads that its box would have drawn, with a circular corner of the same radius: the tests of the ground, the glass and
//! the rims read the colour of a card and where its sides are there, and they go on reading it. The display never has those quads.

use super::continuous::{Area, Radii, plan};
#[cfg(test)]
use gpui_kit::{BorderStyle, Edges, quad};
use gpui_kit::{Bounds, FillOptions, Hsla, IntoElement, PathBuilder, PathStyle, Pixels, Point, Styled, Window, canvas, point, px};
#[cfg(test)]
use gpui_kit::Corners;

/// What a surface lays over its box: a fill, a ring, or both.
#[derive(Clone, Copy, Debug)]
pub struct Skin {
    radii: Radii,
    grow: Pixels,
    fill: Option<Hsla>,
    ring: Option<(Hsla, Pixels)>,
}

impl Skin {
    /// A skin whose corners have `radius` (the same at all four).
    pub fn new(radius: Pixels) -> Skin {
        Skin::with_radii(Radii::all(f32::from(radius)))
    }

    /// A skin whose corners have these radii, each its own (a pane of a sheet is round at the corners that are the sheet's and square at the rest): in pixels as `new` takes
    /// its one, so a radius that is a number of points of the window is taken through `scale::px` first.
    pub fn with_radii(radii: Radii) -> Skin {
        Skin { radii, grow: px(0.0), fill: None, ring: None }
    }

    /// The skin is to cover the box's border as well as the room inside it: it is laid in the box's padding box, so it is made bigger by the width
    /// of the border that the box has (`border_1()` is one point).
    pub fn over_the_border(mut self, width: Pixels) -> Skin {
        self.grow = width;
        self
    }

    /// Fills the whole outline with `colour`.
    pub fn fill(mut self, colour: Hsla) -> Skin {
        self.fill = Some(colour);
        self
    }

    /// Draws the ring `width` wide just inside the outline, in `colour`.
    pub fn ring(mut self, colour: Hsla, width: Pixels) -> Skin {
        self.ring = Some((colour, width));
        self
    }

    /// The element to put in the box: it has no hit box, so a press goes through it to what is under it.
    pub fn element(self) -> impl IntoElement {
        let grow = f32::from(self.grow);
        canvas(|_, _, _| {}, move |bounds, (), window, _| self.lay(bounds, window))
            .absolute()
            .top(px(-grow))
            .right(px(-grow))
            .bottom(px(-grow))
            .left(px(-grow))
    }

    /// Draws the skin in `bounds`, the box's own edge.
    fn lay(self, bounds: Bounds<Pixels>, window: &mut Window) {
        let scale = window.scale_factor();
        let area = Area::new(f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height));
        let fill = self.fill.filter(|fill| fill.a > 0.0);
        let ring = self.ring.filter(|(colour, width)| colour.a > 0.0 && f32::from(*width) > 0.0);
        let drawn = plan(area, self.radii, ring.map_or(0.0, |(_, width)| f32::from(width)), scale);
        if drawn.outer.is_empty() {
            return;
        }
        if let Some(fill) = fill {
            paint(&drawn.outer, None, fill, window);
        }
        if let Some((colour, _)) = ring {
            paint(&drawn.outer, drawn.inner.as_deref(), colour, window);
        }
        #[cfg(test)]
        {
            self.lay_quads(bounds, window);
            LAID.with(|laid| {
                laid.borrow_mut().push(Laid { bounds: area, fill, ring: ring.map(|(colour, _)| colour), outer: drawn.outer.clone(), inner: drawn.inner.clone() })
            });
        }
    }

    /// The quads that a box with these colours would have painted for them: the fill under, as a box paints it, and the border (with a clear
    /// middle) after it. They are what the tests that read a frame see of a skin.
    #[cfg(test)]
    fn lay_quads(self, bounds: Bounds<Pixels>, window: &mut Window) {
        let radii = self.radii;
        let corners = Corners { top_left: px(radii.top_left), top_right: px(radii.top_right), bottom_right: px(radii.bottom_right), bottom_left: px(radii.bottom_left) };
        if let Some(fill) = self.fill.filter(|fill| fill.a > 0.0) {
            window.paint_quad(quad(bounds, corners, fill, Edges::default(), Hsla { a: 0.0, ..fill }, BorderStyle::default()));
        }
        if let Some((colour, width)) = self.ring.filter(|(colour, width)| colour.a > 0.0 && f32::from(*width) > 0.0) {
            window.paint_quad(quad(bounds, corners, Hsla { a: 0.0, ..colour }, Edges::all(width), colour, BorderStyle::default()));
        }
    }
}

/// Fills `outer`, less `inner` where there is one, with `colour`: the closed lines are filled by the rule of odd and even, so the second is a
/// hole in the first.
fn paint(outer: &[(f32, f32)], inner: Option<&[(f32, f32)]>, colour: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::even_odd()));
    let points = |line: &[(f32, f32)]| -> Vec<Point<Pixels>> { line.iter().map(|&(x, y)| point(px(x), px(y))).collect() };
    path.add_polygon(&points(outer), true);
    if let Some(inner) = inner {
        path.add_polygon(&points(inner), true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// What one skin drew: the box it was laid in, the colours of its fill and its ring if it had them, and the lines of its outline and of the inside of its ring, as they went to the
/// display.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Laid {
    pub bounds: Area,
    pub fill: Option<Hsla>,
    pub ring: Option<Hsla>,
    pub outer: Vec<(f32, f32)>,
    pub inner: Option<Vec<(f32, f32)>>,
}

#[cfg(test)]
thread_local! {
    /// The skins drawn on this thread since a test last cleared them. What a window keeps for its frames is out of a test's reach (a test is never
    /// inside a frame), and a window is one thread, so there is one list for each app.
    static LAID: std::cell::RefCell<Vec<Laid>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The skins drawn on this thread since `forget_laid` was last called.
#[cfg(test)]
pub fn laid() -> Vec<Laid> {
    LAID.with(|laid| laid.borrow().clone())
}

/// Forgets the skins drawn so far, so that the next frame's are the only ones in `laid`.
#[cfg(test)]
pub fn forget_laid() {
    LAID.with(|laid| laid.borrow_mut().clear());
}
