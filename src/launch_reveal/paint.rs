//! The film on the screen: the lines of a frame (`scene`) filled by the rule of odd and even, so that the creature, which is inside the window's rectangle, is a hole in the curtain, and its eyes, which
//! are inside the creature, are curtain again.

use super::scene::{reach, scene};
use super::{Moment, timeline};
use gpui_kit::{Bounds, FillOptions, Hsla, PathBuilder, PathStyle, Pixels, Point, Window, point, px};

/// Draws the frame at `moment` over `bounds`, the window: the curtain in `ground` and, over it, the creature's own ink in `ink` for as long as it has any.
pub(super) fn film(bounds: Bounds<Pixels>, moment: Moment, ground: Hsla, ink: Hsla, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if width < 1.0 || height < 1.0 {
        return;
    }
    let pose = timeline::pose(moment.t, moment.still, reach(width, height));
    let frame = scene(width, height, &pose);
    fill(window, bounds.origin, &frame.curtain, ground.opacity(pose.curtain));
    if pose.ink > 0.0 {
        fill(window, bounds.origin, &frame.ink, ink.opacity(pose.ink));
    }
}

/// Fills the closed `lines`, put at `origin`, by the rule of odd and even.
fn fill(window: &mut Window, origin: Point<Pixels>, lines: &[Vec<(f32, f32)>], colour: Hsla) {
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::even_odd()));
    for line in lines {
        let points: Vec<Point<Pixels>> = line.iter().map(|&(x, y)| point(origin.x + px(x), origin.y + px(y))).collect();
        path.add_polygon(&points, true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}
