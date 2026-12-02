//! The three steps of what floats, as data (`build165` s1, from the study of surfaces `research39`, its `language.md`):
//! Pop, Card and Sheet each say a frame's corner, its ring, its shadow and its room, and `elevated` draws all of it from one place. `halo_and_line` (s3)
//! gave what floats the shadow of Pop and the ring of 12 per cent (`halo_tests.rs`); nothing else asks for a step yet, so the arrivals are the ones the
//! window has today, and a test below says so.

use super::*;
use crate::controls;
use gpui_kit::{AbsoluteLength, DefiniteLength, Fill, StyleRefinement};
use super::motion::{Arrival, Curve, MENU_IN, Move, POP_IN, SHEET_IN, TRAY_IN};

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

/// What a part was told, to read it back.
fn told(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

fn room(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

/// The bar at the window's foot casts what the same bar casts at the top, turned over (his A1176b and A1212b: the foot is the top turned over, shadow and all): every layer of `shadow` has its
/// fall reversed in `shadow_up` and keeps its blur, spread and colour, so what lies above the bar gets the shadow that what lies below a bar at the top gets. A relation, no number of a look.
#[test]
fn a_shadow_at_the_foot_is_the_shadow_at_the_top_turned_over() {
    for (name, theme) in themes() {
        for tone in [Tone::Ground, Tone::Raised, Tone::Floating] {
            let (down, up) = (shadow(&theme, tone), shadow_up(&theme, tone));
            assert_eq!(down.len(), up.len(), "{name} {tone:?}: the same layers");
            for (below, above) in down.iter().zip(&up) {
                assert_eq!(above.offset.y, -below.offset.y, "{name} {tone:?}: the fall is reversed");
                assert_eq!(above.offset.x, below.offset.x, "{name} {tone:?}: nothing moves sideways");
                assert_eq!((above.blur_radius, above.spread_radius, above.color), (below.blur_radius, below.spread_radius, below.color), "{name} {tone:?}: as soft and as dark");
            }
        }
        assert!(shadow_up(&theme, Tone::Floating).iter().any(|layer| layer.offset.y < px(0.0)), "{name}: what floats has a layer that falls up");
    }
}

/// What floats casts the tight shadow of a step since `halo_and_line` (s3); until then it was the sheet's. This pin said "Floating is the sheet's shadow, so that moving the
/// constants into a table moves no picture", and is mended to the new fact: Floating is `SHADOW_POP`, and the sheet's own shadow is asked for by name (`sheet_tone`).
#[test]
fn floating_casts_the_tight_shadow_of_a_step_and_the_far_one_of_a_sheet_is_asked_for_by_name() {
    for (name, theme) in themes() {
        assert_eq!(shadow(&theme, Tone::Floating), SHADOW_POP.of(&theme), "{name}");
        assert_ne!(shadow(&theme, Tone::Floating), SHADOW_SHEET.of(&theme), "{name}: no longer the sheet's");
        assert_eq!(told(div().sheet_tone(&theme)).box_shadow, Some(SHADOW_SHEET.of(&theme)), "{name}: the sheet's, asked for by name");
    }
    assert_eq!(shadow_in(true, Tone::Floating), rows_cast(SHADOW_POP.layers(true)), "dark: the three tight layers");
    assert_eq!(shadow_in(false, Tone::Floating), rows_cast(SHADOW_POP.layers(false)), "light: the three tight layers");
}

fn rows_cast(layers: &[Layer]) -> Vec<BoxShadow> {
    layers.iter().map(|layer| cast(layer.down, layer.blur, layer.alpha)).collect()
}

#[test]
fn an_elevated_frame_is_the_corner_the_floating_fill_the_shadow_then_the_ring_and_the_room_and_no_border_in_every_scheme_and_step() {
    for (name, theme) in themes() {
        for (what, step) in [("pop", POP), ("card", CARD), ("sheet", SHEET), ("a one-line tip", POP.small()), ("a list popover", POP.list()), ("a one-line bar", POP.of(Form::Control))] {
            let style = told(div().elevated(&theme, step));
            let corner = &style.corner_radii;
            assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [points(step.corner().points()); 4], "{name}: {what} has the corner of its step, in all four");
            assert_eq!(style.background, Some(Fill::from(fill(&theme, Tone::Floating))), "{name}: {what} is filled with what floats");
            let mut wanted = step.shadow.of(&theme);
            wanted.push(edge_ring(step.edge(&theme, crate::access::increase_contrast())));
            assert_eq!(style.box_shadow, Some(wanted), "{name}: {what} casts its step's shadow and has the one ring after it, nothing else");
            let padding = &style.padding;
            assert_eq!((padding.left, padding.right), (room(step.pad.across), room(step.pad.across)), "{name}: {what} has its room across");
            assert_eq!((padding.top, padding.bottom), (room(step.pad.down), room(step.pad.down)), "{name}: {what} has its room above and below");
            let border = &style.border_widths;
            assert!(border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(), "{name}: {what} has no border, which would take a point of the room");
            assert!(style.opacity.is_none(), "{name}: {what} is whole");
        }
    }
}

#[test]
fn the_arrivals_are_the_ones_that_menus_and_sheets_have_today_and_a_tray_comes_up_from_below() {
    // A menu or a popover: 100 ms, outQuint, two points, `controls::mount`.
    assert_eq!(POP_IN, Arrival { motion: MENU_IN, rise: controls::MOUNT_RISE });
    assert_eq!((POP_IN.motion.time, POP_IN.motion.curve, POP_IN.rise), (controls::MOUNT, Curve::OUT_QUINT, 2.0));
    // A sheet: 100 ms, outStrong, four points, `controls::arrive`.
    assert_eq!((SHEET_IN.motion.time, SHEET_IN.motion.curve, SHEET_IN.rise), (controls::FADE_SHEET, Curve::OUT_STRONG, controls::RISE_SHEET));
    assert_eq!(SHEET_IN.rise, 4.0);
    // A card docked above the field: eight points, on the move of what arrives from below.
    assert_eq!(TRAY_IN, Arrival { motion: Move::ARRIVE, rise: 8.0 });
    for step in 0..=20 {
        let done = step as f32 / 20.0;
        assert_eq!(POP_IN.at(done), controls::mounting(done), "a menu at {done} of its time");
        assert_eq!(SHEET_IN.at(done), controls::rising(done), "a sheet at {done} of its time");
    }
    for arrival in [POP_IN, TRAY_IN, SHEET_IN] {
        assert_eq!(arrival.at(0.0), (0.0, arrival.rise), "{arrival:?}: clear, and its rise below its place");
        assert_eq!(arrival.at(1.0), (1.0, 0.0), "{arrival:?}: whole, in its place, to the last bit");
        let (clear, below) = arrival.at(0.5);
        assert!(clear > 0.0 && clear < 1.0 && below > 0.0 && below < arrival.rise, "{arrival:?}: on its way at half of its time");
    }
}
