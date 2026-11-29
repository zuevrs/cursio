//! The wrapper that a menu of the library is given (`pop_wrapper`; `build166_surfaces_halo_menus`, s6 and s7): the corner and the three layers of step 1 and nothing else. It is the
//! frame of the right-click menus, the `+` menu, the menus of a Thread and the list beside the first menu of the model; the library's own ring and thin shadows are drawn by the menu
//! itself and are not in it.

use super::*;
use crate::design::{POP, SHADOW_POP};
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

/// All that a frame is told that reads as a shape: its layers, its corners, its borders and the colour of them, and whether it has a fill.
type Shape = (Option<Vec<BoxShadow>>, [Option<AbsoluteLength>; 4], [Option<AbsoluteLength>; 4], Option<Hsla>, bool);

fn shape_of(style: &StyleRefinement) -> Shape {
    (style.box_shadow.clone(), corners(style), borders(style), style.border_color, style.background.is_some())
}

#[test]
fn the_wrapper_of_a_menu_of_the_library_carries_exactly_the_three_layers_of_the_pop_step_and_its_corner_and_no_fill_in_both_looks() {
    for (dark, _, edge) in looks() {
        // The window of a test is a Mac's on every system, so `pop_wrapper` is the Mac's frame here, and `pop_wrapper_as(false, ..)` says the same.
        assert_eq!(shape_of(&style_of(pop_wrapper(dark, edge))), shape_of(&style_of(pop_wrapper_as(false, dark, edge))), "dark {dark}: the window of a test is a Mac's");
        let style = style_of(pop_wrapper_as(false, dark, edge));
        let layers = style.box_shadow.clone().expect("a shadow");
        assert_eq!(layers.len(), 3, "dark {dark}: the three tight layers of a step");
        assert_eq!(layers, SHADOW_POP.cast_in(dark), "dark {dark}: the layers of `SHADOW_POP` and nothing after them");
        assert!(layers.iter().all(|layer| layer.spread_radius == px(0.0) && !layer.inset), "dark {dark}: no ring and no spread: the library's menu draws its own ring");
        let wanted: Option<AbsoluteLength> = Some(px(POP.corner().points()).into());
        assert_eq!(corners(&style), [wanted; 4], "dark {dark}: the corner of a menu, in all four");
        assert!(style.background.is_none(), "dark {dark}: no fill: the library's menu has its own, and a second one would show at the corners");
        assert_eq!(borders(&style), [None; 4], "dark {dark}: a Mac's menu has no line of the wrapper's own: the library's ring is its edge");
        assert!(style.border_color.is_none(), "dark {dark}: and no colour for one");
    }
}

/// `build202_win_left_after_build199` x5: a Windows menu has a line round it. It is a border of the wrapper, one pixel, in the hairline of what floats; the layers, the corner and the
/// lack of a fill are the frame's as they were, so there is one frame and the line is all that Windows adds.
#[test]
fn on_windows_the_wrapper_has_a_one_pixel_line_in_the_hairline_of_what_floats_and_is_the_same_frame_otherwise() {
    for (dark, _, edge) in looks() {
        let mac = style_of(pop_wrapper_as(false, dark, edge));
        let style = style_of(pop_wrapper_as(true, dark, edge));
        let one: Option<AbsoluteLength> = Some(gpui_kit::px(1.0).into());
        assert_eq!(borders(&style), [one; 4], "dark {dark}: one pixel, at all four sides");
        assert_eq!(style.border_color, Some(edge), "dark {dark}: in the colour that it was given");
        assert_eq!(style.box_shadow, mac.box_shadow, "dark {dark}: the line is a border and no layer of the shadow: the three layers are the Mac's");
        assert_eq!(corners(&style), corners(&mac), "dark {dark}: the corner is the rung that the lint reads, not a corner that is one more than the library's");
        assert!(style.background.is_none(), "dark {dark}: still no fill");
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

/// `popup_layer` is the frame of the right-click menus and of the `+` menu: it asks the wrapper for it and no longer casts the shadow of the tone of what floats by itself.
#[test]
fn the_popup_layer_is_wrapped_in_the_step_and_casts_no_shadow_of_its_own() {
    let source = include_str!("../controls.rs");
    let layer = &source[source.find("impl RenderOnce for PopupLayer").expect("the layer is drawn here")..];
    let layer = &layer[..layer.find("\n}\n").expect("an end of the impl")];
    assert!(layer.contains("pop_wrapper(dark, edge)"), "the layer's wrapper is the step's");
    assert!(layer.contains("design::popover_edge(library.popover, library.popover_foreground)"), "its line is the hairline of what floats, from the colours that the library keeps");
    assert!(!layer.contains("shadow_in(") && !layer.contains("Tone::Floating") && !layer.contains(".shadow("), "and no shadow of its own beside it: {layer}");
    assert!(!layer.contains("border"), "and no line of its own beside the wrapper's: there is one style of edge for a menu: {layer}");
}
