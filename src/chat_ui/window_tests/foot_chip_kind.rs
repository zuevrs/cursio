//! The chips of the line under the field are ONE kind (the owner's A959, design66 `P8_A`): the ink of the text at three quarters of it while nothing points at them and the whole of it
//! under the pointer, and NO fill, at rest or under the pointer (the grey fill that they took under the pointer is gone), 24 high with 4 between them. What is read is what the window
//! paints: the quads with a fill that lie in each chip's box, at rest and with the pointer on the chip, and the boxes; the ink itself is a fact of the theme, held in every scheme.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::message_time::{middle, move_to};
use super::*;
use crate::theme::contrast;

type Box4 = (f32, f32, f32, f32);

/// The fills that show (an alpha that can be seen) of the quads painted wholly inside `at` (x, y, width, height, in points): what a chip with a fill of its own would have.
pub(super) fn fills_in(window: &Window, at: Box4) -> Vec<f32> {
    let scale = window.scale_factor();
    let points = |value: gpui_kit::ScaledPixels| f64::from(value) as f32 / scale;
    window
        .painted_quads()
        .iter()
        .filter_map(|quad| {
            let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
            let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
            let inside = left >= at.0 - 0.5 && top >= at.1 - 0.5 && left + width <= at.0 + at.2 + 0.5 && top + height <= at.1 + at.3 + 0.5;
            let alpha = quad.background.as_solid().map_or(0.0, |fill| fill.a);
            (inside && alpha > 0.001).then_some(alpha)
        })
        .collect()
}

#[gpui_kit::test]
fn the_chips_under_the_field_are_24_high_with_no_fill_at_rest_and_none_under_the_pointer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    let mut chips: Vec<(&str, Box4)> = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        let boxes = drawn_with(&view, "", window, cx);
        for name in ["chat-where", "chat-setting-mode"] {
            chips.push((name, *boxes.get(name).unwrap_or_else(|| panic!("{name} is in the line under the field: {:?}", names_with(&boxes, "chat-")))));
        }
        for (name, at) in &chips {
            assert!((at.3 - field::FOOT_CHIP).abs() <= 0.5, "{name} is {} high, not {}: {at:?}", at.3, field::FOOT_CHIP);
            let fills = fills_in(window, *at);
            assert!(fills.is_empty(), "{name} has no fill at rest, and {} quads are filled in its box: {fills:?}", fills.len());
        }
        // The gap between neighbours is the line's own 4 (`slots::GAP`): the chain and the access are neighbours in the line.
        let mut row = chips.clone();
        row.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
        let space = row[1].1.0 - (row[0].1.0 + row[0].1.2);
        assert!((space - slots::GAP).abs() <= 0.5, "{} and {} are {space} apart, not {}", row[0].0, row[1].0, slots::GAP);
    })
    .unwrap();
    for (name, at) in &chips {
        let (x, y) = middle(*at);
        move_to(cx, handle, x, y);
        cx.update_window(handle, |_, window, _| {
            let fills = fills_in(window, *at);
            assert!(fills.is_empty(), "{name} has no fill under the pointer either (the grey one is gone), and {} quads are filled in its box: {fills:?}", fills.len());
        })
        .unwrap();
        move_to(cx, handle, 4.0, 4.0);
    }
}

#[test]
fn the_ink_of_a_chip_under_the_field_is_the_text_at_74_per_cent_and_the_whole_text_under_the_pointer_and_is_read_in_every_scheme() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let ink = field::foot_ink(theme);
        assert!((ink.rest.a - 0.74).abs() < 1e-4, "{appearance:?}: the chip rests at 74 per cent of the text, not {}", ink.rest.a);
        assert_eq!((ink.rest.h, ink.rest.s, ink.rest.l), (theme.text.h, theme.text.s, theme.text.l), "{appearance:?}: it is the text's own colour");
    }
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let ink = field::foot_ink(theme);
        assert_eq!(ink.pointed, theme.text, "{}: under the pointer it is the whole text", scheme.id);
        assert!(ink.rest.a >= field::FOOT_INK_REST - 1e-4 && ink.rest.a <= 1.0, "{}: the share of the text is {}", scheme.id, ink.rest.a);
        let ground = pane(theme);
        let got = contrast(over(ink.rest, ground), ground);
        assert!(got >= READABLE, "{}: a chip at rest is read at {got:.2} on the pane, and the least is {READABLE}", scheme.id);
    }
}

/// GPUI paints a picture in the colour of its OWN style and draws none where it has no colour: a picture that took its colour from the box it stands in was a gap in the window (the
/// chain's folder, the access's lock, the isolation's branch, the place's laptop and caret) and no box of the layout said so. So a picture on a chip of the line says its rest ink itself,
/// whatever the scheme is, and is told the whole ink for the pointer.
#[test]
fn a_picture_on_a_chip_of_the_foot_line_is_given_the_rest_ink_of_the_chip_by_itself() {
    use gpui_kit::Styled;
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let mut picture = field::foot_picture(assets::FOLDER, crate::controls::ICON_SMALL, theme);
        assert_eq!(picture.style().text.color, Some(field::foot_ink(theme).rest), "{}: the picture has the rest ink of the chips of the line, as their words have", scheme.id);
    }
}
