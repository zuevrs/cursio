//! The wrapper that a menu of the library is given (`pop_wrapper`; `build166_surfaces_halo_menus`, s6 and s7): the corner and the three layers of step 1 and nothing else. It is the
//! frame of the right-click menus, the `+` menu, the menus of a Thread and the list beside the first menu of the model; the library's own ring and thin shadows are drawn by the menu
//! itself and are not in it.

use super::*;
use crate::design::{POP, SHADOW_POP};
use gpui_kit::AbsoluteLength;

/// What a part was told, to read it back.
fn style_of(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

#[test]
fn the_wrapper_of_a_menu_of_the_library_carries_exactly_the_three_layers_of_the_pop_step_and_its_corner_and_no_fill_in_both_looks() {
    for dark in [true, false] {
        let style = style_of(pop_wrapper(dark));
        let layers = style.box_shadow.clone().expect("a shadow");
        assert_eq!(layers.len(), 3, "dark {dark}: the three tight layers of a step");
        assert_eq!(layers, SHADOW_POP.cast_in(dark), "dark {dark}: the layers of `SHADOW_POP` and nothing after them");
        assert!(layers.iter().all(|layer| layer.spread_radius == px(0.0) && !layer.inset), "dark {dark}: no ring and no spread: the library's menu draws its own ring");
        let corner = &style.corner_radii;
        let wanted: Option<AbsoluteLength> = Some(px(POP.radius).into());
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [wanted; 4], "dark {dark}: the corner of a menu, in all four");
        assert!(style.background.is_none(), "dark {dark}: no fill: the library's menu has its own, and a second one would show at the corners");
    }
}

/// `popup_layer` is the frame of the right-click menus and of the `+` menu: it asks the wrapper for it and no longer casts the shadow of the tone of what floats by itself.
#[test]
fn the_popup_layer_is_wrapped_in_the_step_and_casts_no_shadow_of_its_own() {
    let source = include_str!("../controls.rs");
    let layer = &source[source.find("impl RenderOnce for PopupLayer").expect("the layer is drawn here")..];
    let layer = &layer[..layer.find("\n}\n").expect("an end of the impl")];
    assert!(layer.contains("pop_wrapper(dark)"), "the layer's wrapper is the step's");
    assert!(!layer.contains("shadow_in(") && !layer.contains("Tone::Floating") && !layer.contains(".shadow("), "and no shadow of its own beside it: {layer}");
}
