//! What a test needs to say that a box is drawn as a step of what floats (`build168`, s8 and s9, from the study of surfaces `research39`): its corner, its fill, the shadow of the
//! step and the one ring after it, and the room inside it, all read back from what the box was told, so that no window is needed. A frame of one step is the same in every scheme
//! but for what its shadow is made of, so a check runs over every scheme (`themes`).

use super::*;
use gpui_kit::{AbsoluteLength, DefiniteLength, Fill, StyleRefinement};

/// The four sizes of text that a floating thing is set in (the study's `language.md`): 14, 12.5, 12 and 11. Another size is a fault of the one that wrote it.
pub(crate) const SIZES: [f32; 4] = [14.0, 12.5, 12.0, 11.0];

/// Every scheme there is, by its name.
pub(crate) fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

/// What a box was told, to read it back.
pub(crate) fn told(part: &mut impl Styled) -> StyleRefinement {
    part.style().clone()
}

fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

/// A length of room in points, as the style holds one.
pub(crate) fn room(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

/// The room inside the box, as (left, right, above, below).
pub(crate) fn padding_of(style: &StyleRefinement) -> [Option<DefiniteLength>; 4] {
    let padding = &style.padding;
    [padding.left, padding.right, padding.top, padding.bottom]
}

/// The box has this much room inside it, in points: (left, right, above, below).
pub(crate) fn assert_room(style: &StyleRefinement, wanted: (f32, f32, f32, f32), what: &str) {
    assert_eq!(padding_of(style), [room(wanted.0), room(wanted.1), room(wanted.2), room(wanted.3)], "{what}: the room inside it, left, right, above and below");
}

/// The box has the corner `radius` in all four.
pub(crate) fn assert_corner(style: &StyleRefinement, radius: f32, what: &str) {
    let corner = &style.corner_radii;
    assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [points(radius); 4], "{what}: the corner ({radius}), in all four");
}

/// The box is drawn as `step`: the corner of the step in all four, the fill of what floats, the shadow of the step with the one ring of the step after it and nothing else, and no
/// border (which would take a point of the room). The room is a separate check (`assert_room`), since a banner of one line says its own height and a list its own rows.
pub(crate) fn assert_frame(style: &StyleRefinement, theme: &Theme, step: Elevation, what: &str) {
    assert_corner(style, step.corner().points(), what);
    assert_eq!(style.background, Some(Fill::from(fill(theme, Tone::Floating))), "{what}: filled with what floats");
    let mut wanted = step.shadow.of(theme);
    wanted.push(edge_ring(step.edge(theme, crate::access::increase_contrast())));
    assert_eq!(style.box_shadow, Some(wanted), "{what}: the shadow of its step and then the one ring, nothing else");
    let border = &style.border_widths;
    assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{what}: no border, which would take a point of the room");
}
