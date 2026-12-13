//! The edge of the writing fields of a Thread, as the window PAINTS it (his A1037a and A1037b, 2026-11-20, and A1284a). The field under the conversation and the box that edits a message
//! each draw ONE line of a point round the card: the form's own border (`Theme::form_border`) at rest, and the lit one (`Theme::form_border_lit`) while the pointer is on the card or the
//! keyboard is in the words (no ring of 3 : 1, which was the brightest line of the window). The test platform draws no picture, so the line is read from the quads that the window painted
//! where the card is, and the box's fill and corner the same way: the box is the field's twin, with the field's own fill, corner and edge, and the two read the SAME colours because one pair of
//! tokens makes them.

use super::edit_and_revert::{click_named, three_turns};
use super::menus_and_slash::point_at;
use super::model_agent_tabs::window_of;
use super::*;
use crate::theme::Appearance;

/// The quads that the window painted exactly where the box `at` is (the names of the window give the card's box, and the fill and the line that it has are as big as it is),
/// with the size of the window's points: each with its solid fill (none for a quad that has no fill), its corner and the colour and width of its line (none and 0 where it has none).
pub(super) struct Painted {
    pub(super) fill: Option<gpui_kit::Hsla>,
    pub(super) corner: f32,
    pub(super) line: gpui_kit::Hsla,
    pub(super) width: f32,
}

pub(super) fn painted_at(window: &Window, at: (f32, f32, f32, f32)) -> Vec<Painted> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    window
        .painted_quads()
        .into_iter()
        .filter_map(|quad| {
            let bounds = quad.bounds;
            let there = near(points(bounds.origin.x), at.0) && near(points(bounds.origin.y), at.1) && near(points(bounds.size.width), at.2) && near(points(bounds.size.height), at.3);
            let radii = quad.corner_radii;
            there.then(|| Painted {
                fill: quad.background.as_solid().filter(|fill| fill.a > 0.0),
                corner: points(radii.top_left).max(points(radii.top_right)).max(points(radii.bottom_left)).max(points(radii.bottom_right)),
                line: quad.border_color,
                width: points(quad.border_widths.top).max(points(quad.border_widths.left)),
            })
        })
        .collect()
}

/// The line of a point that was painted round the box `at`: its colour and width. The last one painted, which is the one on top.
pub(super) fn line_at(window: &Window, at: (f32, f32, f32, f32)) -> Option<(gpui_kit::Hsla, f32)> {
    painted_at(window, at).into_iter().filter(|quad| quad.width > 0.0).map(|quad| (quad.line, quad.width)).next_back()
}

/// The fill and the corner of the card that was painted round the box `at`: the last of the quads that have a fill.
pub(super) fn card_at(window: &Window, at: (f32, f32, f32, f32)) -> Option<(gpui_kit::Hsla, f32)> {
    painted_at(window, at).into_iter().filter_map(|quad| quad.fill.map(|fill| (fill, quad.corner))).next_back()
}

/// What eases in (about 200 ms of the wall clock) comes to rest.
pub(super) fn settled(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    crate::widgets::advance_clock(std::time::Duration::from_millis(400));
    frames_of(window, cx)
}

/// The four looks that matter: the dark and the light of Cursio as they are and with the desktop showing through, which is how his window is.
fn looks() -> [(&'static str, Theme); 4] {
    [
        ("Dark", Theme::new(Appearance::Dark)),
        ("Dark, glass", Theme::new(Appearance::Dark).glassy()),
        ("Light", Theme::new(Appearance::Light)),
        ("Light, glass", Theme::new(Appearance::Light).glassy()),
    ]
}

/// The pointer is put away from every field: the top left corner of the window.
fn put_away(window: &mut Window, cx: &mut App) {
    let position = gpui_kit::point(px(2.0), px(2.0));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    window.render_frame(cx);
}

/// MENDED to the new fact (his A1284a, 2026-12-06): the field and the box have the form's own border at rest (`Theme::form_border`) and the lit one (`Theme::form_border_lit`) both while the pointer
/// is on the card and while a key has the words, where the keyed edge was a step over the resting one for a key alone; the fill is the form's (`Theme::form_fill`). The numbers that this test used to
/// read (the grey of the line and its contrast on the fill) are gone with the colours they pinned.
#[gpui_kit::test]
fn the_edge_of_the_field_and_of_the_box_is_the_form_border_lit_by_the_pointer_or_a_key_and_is_the_same_line_for_both(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _calm) = window_of(cx);
    terminal.update(cx, |terminal, cx| terminal.hears(&three_turns(false), cx));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for (look, theme) in looks() {
            view.update(cx, |view, cx| {
                view.set_theme(theme, cx);
                view.sync(cx);
            });
            // Mended to the new fact: the field and the box that edits a message are filled with the one fill of the blocks round the field (`design::block_fill`), which is the panel's on the glass and
            // the form's own pocket (`Theme::form_fill`) in every other look.
            let (ground, rest, lit) = (design::block_fill(&theme), theme.form_border(), theme.form_border_lit());
            assert_ne!(rest, lit, "{look}: the two borders are two colours");
            let focus = view.read(cx).focus.clone();

            // The field under the conversation, with the pointer away, with the pointer on it and with a key: the resting border, then the lit one for each of the others, ONE point wide, round the
            // card. The last look ended with a key (Escape gave the keyboard back to the field), so the first thing is a press of the pointer: the field is at rest only while the last input was
            // not a key's.
            click_named(window, cx, "chat-field");
            window.focus(&focus, cx);
            put_away(window, cx);
            let at_rest = settled(window, cx);
            let field = at_rest["chat-field"];
            let (line, width) = line_at(window, field).unwrap_or_else(|| panic!("{look}: the border of the field is painted at {field:?}"));
            assert_eq!(line, rest, "{look}: with the pointer away the field has its resting border");
            assert!((width - 1.0).abs() < 0.01, "{look}: a point wide: {width}");
            let (fill, _) = card_at(window, field).unwrap_or_else(|| panic!("{look}: the fill of the field is painted at {field:?}"));
            assert_eq!(fill, ground, "{look}: the field has the form's fill");
            point_at(window, cx, "chat-field");
            let pointed = settled(window, cx);
            let (line, width) = line_at(window, pointed["chat-field"]).unwrap_or_else(|| panic!("{look}: the border of the field is painted with the pointer on it"));
            assert_eq!(line, lit, "{look}: the pointer on the field lights its border");
            assert!((width - 1.0).abs() < 0.01, "{look}: it is still one point: {width}");
            assert!(!pointed.contains_key("chat-ring"), "{look}: the pointer is not the keyboard, and nothing says it is: {:?}", pointed.keys().collect::<Vec<_>>());
            assert_eq!(card_at(window, pointed["chat-field"]).map(|(fill, _)| fill), Some(ground), "{look}: nothing but the border changes");
            put_away(window, cx);
            window.press("right", cx);
            let typed = settled(window, cx);
            assert!(typed.contains_key("chat-ring"), "{look}: the keyboard has the field: {:?}", typed.keys().collect::<Vec<_>>());
            let (composer, width) = line_at(window, typed["chat-field"]).unwrap_or_else(|| panic!("{look}: the lit border of the field is painted"));
            assert_eq!(composer, lit, "{look}: a key in the field lights its border, the same as the pointer does");
            assert!((width - 1.0).abs() < 0.01, "{look}: it is still ONE point and no ring of two: {width}");

            // The box that edits his message: the field's twin, opened by a press that puts the keyboard in its words.
            click_named(window, cx, "msg-box-3");
            let open = settled(window, cx);
            let card = open["msg-edit-box-3"];
            assert!(open.contains_key("msg-edit-ring-3"), "{look}: the keyboard is in the words of the box and its border says so: {:?}", open.keys().collect::<Vec<_>>());
            let (boxed, width) = line_at(window, card).unwrap_or_else(|| panic!("{look}: the lit border of the box is painted at {card:?}"));
            assert_eq!(boxed, composer, "{look}: the box and the field read the SAME border: one pair of tokens makes it");
            assert!((width - 1.0).abs() < 0.01, "{look}: one point, as the field's, and not the ring of two that the box had: {width}");
            // Its fill and its corner are the field's own, where they were the tone of his message and the corner of a control.
            let (fill, corner) = card_at(window, card).unwrap_or_else(|| panic!("{look}: the fill of the box is painted at {card:?}"));
            assert_eq!(fill, ground, "{look}: the box has the field's own fill");
            assert!((corner - design::Form::Composer.corner().points()).abs() <= 0.5, "{look}: and its corner: {corner}");

            // The keyboard leaves the words (the keyboard goes to the field under the conversation) and the pointer goes away: the box has its resting border, which is the field's, and the name is gone.
            window.focus(&focus, cx);
            put_away(window, cx);
            let left = settled(window, cx);
            assert!(!left.contains_key("msg-edit-ring-3"), "{look}: the keyboard is not in the box: {:?}", left.keys().collect::<Vec<_>>());
            let (still, width) = line_at(window, left["msg-edit-box-3"]).unwrap_or_else(|| panic!("{look}: the resting border of the box is painted"));
            assert_eq!(still, rest, "{look}: the box at rest has the field's resting border");
            assert!((width - 1.0).abs() < 0.01, "{look}: one point at rest too: {width}");
            window.press("escape", cx);
            let _ = frames_of(window, cx);
        }
    })
    .unwrap();
}
