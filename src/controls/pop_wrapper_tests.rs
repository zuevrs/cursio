//! The wrapper that a menu of the library is given (`pop_wrapper`): the corner of a menu and, on Windows, the line that a Windows menu has round it. It is the frame of the right-click
//! menus, the `+` menu, the menus of a Thread and the list beside the first menu of the model; the library's own ring and thin shadows are drawn by the menu itself and are its one edge.

use super::*;
use crate::theme::Appearance;
use gpui_kit::AbsoluteLength;

/// What a part was told, to read it back.
fn style_of(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

/// Both looks, each with the hairline of what floats on it: what a menu is given as the colour of its line on Windows.
fn looks() -> [(bool, Appearance, Hsla); 2] {
    [Appearance::Dark, Appearance::Light].map(|look| (look == Appearance::Dark, look, design::edge(&Theme::new(look), Tone::Floating)))
}

/// The four corners of a part, as it was told them.
fn corners(style: &StyleRefinement) -> [Option<AbsoluteLength>; 4] {
    let corner = &style.corner_radii;
    [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left]
}

/// The four borders of a part, as it was told them.
fn borders(style: &StyleRefinement) -> [Option<AbsoluteLength>; 4] {
    let width = &style.border_widths;
    [width.top, width.right, width.bottom, width.left]
}

// DELETED with the change that took the three layers of the step off the wrapper (a pin of a look, which a deliberate change breaks): the test of the Mac's frame, which said that the wrapper
// carried the three layers of `SHADOW_POP`, the corner of a menu in all four, no fill and no line. The wrapper has the corner alone now, and the library's own ring and two thin shadows are the
// menu's one edge.

/// A Windows menu has a line round it. It is a border of the wrapper, one pixel, in the hairline of what floats; the corner and the lack of a fill are the frame's as they were, so there is one frame
/// and the line is all that Windows adds.
#[test]
fn on_windows_the_wrapper_has_a_one_pixel_line_in_the_hairline_of_what_floats_and_is_the_same_frame_otherwise() {
    for (dark, _, edge) in looks() {
        let mac = style_of(pop_wrapper_as(false, edge));
        let style = style_of(pop_wrapper_as(true, edge));
        let one: Option<AbsoluteLength> = Some(gpui_kit::px(1.0).into());
        assert_eq!(borders(&style), [one; 4], "dark {dark}: one pixel, at all four sides");
        assert_eq!(style.border_color, Some(edge), "dark {dark}: in the colour that it was given");
        assert_eq!(style.box_shadow, mac.box_shadow, "dark {dark}: the line is a border and no layer of the shadow: the shadow is the Mac's");
        assert_eq!(corners(&style), corners(&mac), "dark {dark}: the corner is the rung that the lint reads, not a corner that is one more than the library's");
        assert!(style.background.is_none(), "dark {dark}: still no fill");
        assert_eq!(borders(&mac), [None; 4], "dark {dark}: a Mac's menu has no line of the wrapper's own: the library's ring is its edge");
    }
}

/// The line is the hairline of what floats: a menu that is drawn with no `Theme` of ours at hand (`PopupLayer`) is given it from the colours that the library keeps (`design::popover_edge`),
/// and a list that is drawn with one (the model's) from `design::edge`. The two are one colour in every look, and the line is not the card's 7 per cent.
#[test]
fn a_menu_that_has_only_the_colours_of_the_library_has_the_same_line_as_one_that_has_the_theme() {
    for (_, look, edge) in looks() {
        let theme = Theme::new(look);
        assert_eq!(design::popover_edge(theme.overlay, theme.text), edge, "{look:?}: the library's popover fill is our `Floating` fill and its ink our text");
        assert_ne!(edge, design::edge(&theme, Tone::Card), "{look:?}: the ring of what floats is firmer than a card's");
    }
}

/// `popup_layer` is the frame of the right-click menus and of the `+` menu: it asks the wrapper for it and casts no shadow of its own.
#[test]
fn the_popup_layer_is_wrapped_in_the_step_and_casts_no_shadow_of_its_own() {
    let source = include_str!("../controls.rs");
    let layer = &source[source.find("impl RenderOnce for PopupLayer").expect("the layer is drawn here")..];
    let layer = &layer[..layer.find("\n}\n").expect("an end of the impl")];
    assert!(layer.contains("pop_wrapper(edge)"), "the layer's wrapper is the step's");
    assert!(layer.contains("design::popover_edge(library.popover, library.popover_foreground)"), "its line is the hairline of what floats, from the colours that the library keeps");
    assert!(!layer.contains("shadow_in(") && !layer.contains("Tone::Floating") && !layer.contains(".shadow("), "and no shadow of its own beside it: {layer}");
    assert!(!layer.contains("border"), "and no line of its own beside the wrapper's: there is one style of edge for a menu: {layer}");
}
