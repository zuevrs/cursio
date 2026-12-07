//! The bead that says how a tab stands (`glossy_dot`), the way Rex Beta draws its status badge (`StatusBadgeDrawing`; the numbers were read, not copied): a nine point disc lit from above,
//! a little deeper at its foot, with a ring round it, a faint line where its lower rim catches the light and a short shadow under it. It takes the place of the flat seven point disc that
//! `mark::alone_in` drew. GPUI paints a fill with two stops, so the three of the original (lighter, the colour, deeper) are two here, taken to end where the colour sits a little above the middle.

use super::*;
use crate::theme::mix;
use gpui_kit::{BoxShadow, black, hsla, linear_color_stop, linear_gradient, point, white};

/// How wide the bead is, in points.
pub const BEAD: f32 = 9.0;

/// The colours one bead is made of in a look.
#[derive(Clone, Copy, Debug)]
pub struct Gloss {
    /// What the top of the disc is lit to.
    pub top: Hsla,
    /// What its foot is taken down to.
    pub bottom: Hsla,
    /// The line that the lower rim catches.
    pub rim: Hsla,
    /// The ring round the disc: light on a dark look, dark on a light one.
    pub ring: Hsla,
    /// What it casts.
    pub shadow: Hsla,
}

/// The colours of the bead for a status `colour`: the colour taken a fifth of the way to white at the top and a tenth of the way to black at the foot (alpha as the colour has it), and the three
/// lines of white or black that a dark look and a light one want.
pub fn gloss_of(colour: Hsla, dark: bool) -> Gloss {
    let keep = |lit: Hsla| Hsla { a: colour.a, ..lit };
    Gloss {
        top: keep(mix(colour, white(), 0.20)),
        bottom: keep(mix(colour, black(), 0.10)),
        rim: hsla(0.0, 0.0, 1.0, if dark { 0.34 } else { 0.20 }),
        ring: if dark { hsla(0.0, 0.0, 1.0, 0.12) } else { hsla(0.0, 0.0, 0.0, 0.12) },
        shadow: hsla(0.0, 0.0, 0.0, if dark { 0.28 } else { 0.16 }),
    }
}

/// The bead for a status `colour`, `dark` for a dark look. Its box is the disc alone: the shadow and the ring are painted round it and take no room.
pub fn glossy_dot(colour: Hsla, dark: bool) -> Div {
    let gloss = gloss_of(colour, dark);
    let ring = BoxShadow { color: gloss.ring, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(0.75), inset: true };
    let cast = BoxShadow { color: gloss.shadow, offset: point(px(0.0), px(1.0)), blur_radius: px(2.0), spread_radius: px(0.0), inset: false };
    div()
        .relative()
        .size(px(BEAD))
        .flex_none()
        .shaped(Form::Round)
        .bg(linear_gradient(180.0, linear_color_stop(gloss.top, 0.0), linear_color_stop(gloss.bottom, 1.0)))
        .shadow(vec![cast, ring])
        .child(div().absolute().left(px(2.5)).bottom(px(0.75)).w(px(4.0)).h(px(1.0)).shaped(Form::Round).bg(gloss.rim))
}
