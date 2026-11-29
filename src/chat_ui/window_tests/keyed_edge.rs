//! The edge of the writing fields of a Thread while the keyboard is in them, as the window PAINTS it (his A1037a and A1037b, 2026-11-20). The field under the conversation and the
//! box that edits a message each draw ONE line of a point round the card, and while the keyboard is in the words it is the resting edge taken one step further towards the text
//! (`design::keyed_edge`: about 62 of 255 on his dark glass window, where the ring of 3 : 1 that was there read 164 and was the brightest line of the window; a line one step
//! darker than the paper in a Light look). The test platform draws no picture, so the line is read from the quads that the window painted where the card is, and the box's fill and
//! corner the same way: the box is the field's twin, with the field's own fill, corner and edge, and the two read the SAME colour because one function makes it
//! (`composer_border_colors`).

use super::edit_and_revert::{click_named, three_turns};
use super::model_agent_tabs::window_of;
use super::*;
use crate::theme::{Appearance, contrast};

/// How bright a colour is as a picture reads it, 0 to 255 in the encoded space with the weights of a grey scale: the scale that his pictures were measured on.
pub(super) fn grey(colour: gpui_kit::Hsla) -> f32 {
    let rgb = colour.to_rgb();
    255.0 * (0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b)
}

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

#[gpui_kit::test]
fn the_keyed_edge_of_the_field_and_of_the_box_is_the_same_line_one_step_firmer_than_the_resting_edge_and_not_the_ring(cx: &mut TestAppContext) {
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
            let (ground, rest, keyed) = (theme.field_ground(), theme.outline_of(theme.field_ground()), design::keyed_edge(&theme, theme.field_ground()));
            assert_ne!(rest, keyed, "{look}: the two edges are two colours");
            let focus = view.read(cx).focus.clone();

            // The field under the conversation, with the pointer and then with a key: a resting edge, then the keyed one, ONE point wide, round the card. The last look ended with a
            // key (Escape gave the keyboard back to the field), so the first thing is a press of the pointer: the field is at rest only while the last input was not a key's.
            click_named(window, cx, "chat-field");
            window.focus(&focus, cx);
            let at_rest = settled(window, cx);
            let field = at_rest["chat-field"];
            let (line, width) = line_at(window, field).unwrap_or_else(|| panic!("{look}: the edge of the field is painted at {field:?}"));
            assert_eq!(line, rest, "{look}: with the pointer the field has its resting edge");
            assert!((width - 1.0).abs() < 0.01, "{look}: a point wide: {width}");
            window.press("right", cx);
            let typed = settled(window, cx);
            assert!(typed.contains_key("chat-ring"), "{look}: the keyboard has the field: {:?}", typed.keys().collect::<Vec<_>>());
            let (composer, width) = line_at(window, typed["chat-field"]).unwrap_or_else(|| panic!("{look}: the keyed edge of the field is painted"));
            assert_eq!(composer, keyed, "{look}: the keyed edge of the field is `design::keyed_edge` of the field's own fill");
            assert!((width - 1.0).abs() < 0.01, "{look}: it is still ONE point and no ring of two: {width}");

            // The box that edits his message: the field's twin, opened by a press that puts the keyboard in its words.
            click_named(window, cx, "msg-box-3");
            let open = settled(window, cx);
            let card = open["msg-edit-box-3"];
            assert!(open.contains_key("msg-edit-ring-3"), "{look}: the keyboard is in the words of the box and its edge says so: {:?}", open.keys().collect::<Vec<_>>());
            let (boxed, width) = line_at(window, card).unwrap_or_else(|| panic!("{look}: the keyed edge of the box is painted at {card:?}"));
            assert_eq!(boxed, composer, "{look}: the box and the field read the SAME edge: one function makes it");
            assert!((width - 1.0).abs() < 0.01, "{look}: one point, as the field's, and not the ring of two that the box had: {width}");
            // Its fill and its corner are the field's own, where they were the tone of his message and the corner of a control.
            let (fill, corner) = card_at(window, card).unwrap_or_else(|| panic!("{look}: the fill of the box is painted at {card:?}"));
            assert_eq!(fill, ground, "{look}: the box has the field's own fill");
            assert!((corner - design::Form::Composer.corner().points()).abs() <= 0.5, "{look}: and its corner: {corner}");

            // The numbers. His dark window: one step over the resting 50, near the 58 of Cursor's own box, and a long way under the 164 of the ring. A light look: a line that reads
            // between 1.12 and 2 to 1 on the field's own fill.
            eprintln!(
                "{look}: painted edge of the box {:.1} and of the field {:.1} of 255 (the resting edge {:.1}, the ring that was there {:.1}); on the field's fill the box reads {:.3} to 1 and the resting edge {:.3}",
                grey(boxed),
                grey(composer),
                grey(rest),
                grey(theme.focus),
                contrast(boxed, ground),
                contrast(rest, ground)
            );
            if theme.appearance == Appearance::Dark {
                let (read, was) = (grey(boxed), grey(theme.focus));
                assert!((55.0..=70.0).contains(&read), "{look}: the keyed edge reads {read:.1} of 255 on the field's fill (the ring read {was:.1})");
                assert!(read < was - 60.0, "{look}: far under the ring of 3 : 1: {read:.1} for {was:.1}");
            } else {
                let read = contrast(boxed, ground);
                assert!((1.12..=2.0).contains(&read), "{look}: the keyed edge reads {read:.3} to 1 on the field's fill");
            }

            // The keyboard leaves the words (the pointer goes to the field under the conversation): the box has its resting edge, which is the field's, and the name is gone.
            window.focus(&focus, cx);
            let left = settled(window, cx);
            assert!(!left.contains_key("msg-edit-ring-3"), "{look}: the keyboard is not in the box: {:?}", left.keys().collect::<Vec<_>>());
            let (still, width) = line_at(window, left["msg-edit-box-3"]).unwrap_or_else(|| panic!("{look}: the resting edge of the box is painted"));
            assert_eq!(still, rest, "{look}: the box at rest has the field's resting edge");
            assert!((width - 1.0).abs() < 0.01, "{look}: one point at rest too: {width}");
            window.press("escape", cx);
            let _ = frames_of(window, cx);
        }
    })
    .unwrap();
}