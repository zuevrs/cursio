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

/// A colour as the study reads a picture (`work/halo.py`, "lum of 255"): 0.2126, 0.7152 and 0.0722 of the three channels as they are written, 0 to 255.
fn levels(colour: Hsla) -> f32 {
    let rgb = colour.to_rgb();
    255.0 * (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b)
}

/// The ring is one solid colour, so a box laid over another is never seen through its line.
fn solid(colour: Hsla) -> Hsla {
    Hsla { a: 1.0, ..colour }
}

/// A layer of black that is under this much of an alpha darkens a pane by less than 3 per cent, which is under what the study's `halo.py` counts as a halo (it reads 5 and
/// 10 per cent). The one layer of the light look that falls below it is Cursor's own far layer of `popupLight`, 2 per cent, which is why the light look's reach is its middle layer's.
const SEEN: f32 = 0.03;

/// How far from the box the layers are seen: the farthest of each layer's fall plus twice its blur, over the layers that are seen. GPUI's blur is the deviation of the Gaussian
/// (`gpui-component`'s own shadows and the shader agree), so a layer is down to about 2 per cent of itself at that distance.
fn reach(layers: &[Layer]) -> f32 {
    layers.iter().filter(|layer| layer.alpha >= SEEN).map(|layer| layer.down + 2.0 * layer.blur).fold(0.0, f32::max)
}

/// The most that what a Pop or a Card casts may be seen from its box, in points. Cursor's halo is gone in about 4 and the one of today's `Floating` reaches 33 to 45.
const REACH: f32 = 12.0;

fn rows(layers: &[Layer]) -> Vec<(f32, f32, f32)> {
    layers.iter().map(|layer| (layer.down, layer.blur, layer.alpha)).collect()
}

#[test]
fn what_pop_casts_is_cursors_three_tight_layers_and_is_seen_no_further_than_12_points_in_dark_and_in_light() {
    for dark in [true, false] {
        let look = if dark { "dark" } else { "light" };
        let layers = SHADOW_POP.layers(dark);
        assert_eq!(layers.len(), 3, "{look}: three layers");
        assert!(layers.windows(2).all(|pair| pair[0].down <= pair[1].down && pair[0].blur <= pair[1].blur), "{look}: from the close layer to the far one");
        assert!(reach(layers) <= REACH, "{look}: seen out to {} points, at most {REACH}", reach(layers));
        assert!(reach(layers) >= 8.0, "{look}: it is a halo and not a line, {} points", reach(layers));
        assert!(
            reach(SHADOW_SHEET.layers(dark)) > 4.0 * reach(layers),
            "{look}: the sheet's shadow is the wide one ({} points) and this is not ({})",
            reach(SHADOW_SHEET.layers(dark)),
            reach(layers)
        );
    }
    // Cursor's `popupDark` (`0 3px 8px`, `0 2px 5px`, `0 1px 1px`) and `popupLight` (`0 6px 18px`, `0 3px 9px`, `0 1px 1px`) with the blur halved, as GPUI's is the
    // deviation and CSS's is twice it. The dark alpha was fitted at 10 per cent a layer on a picture of Cursor (the study's `language.md`) and is 12 since `halo_and_line`
    // read it on the shader's own arithmetic (`halo_tests.rs`: the pane is 25 per cent darker at the box's edge, where 10 left it at 21); the light alphas are Cursor's own.
    assert_eq!(rows(SHADOW_POP.layers(true)), [(1.0, 0.5, 0.12), (2.0, 2.5, 0.12), (3.0, 4.0, 0.12)]);
    assert_eq!(rows(SHADOW_POP.layers(false)), [(1.0, 0.5, 0.04), (3.0, 4.5, 0.04), (6.0, 9.0, 0.02)]);
    assert_eq!((reach(SHADOW_POP.layers(true)), reach(SHADOW_POP.layers(false))), (11.0, 12.0), "3 + 2 x 4, and 3 + 2 x 4.5 (the 2 per cent layer is not seen)");
    assert!(SHADOW_POP.layers(false).iter().any(|layer| layer.alpha < SEEN && layer.down + 2.0 * layer.blur > REACH), "the light far layer is the one that is left out, and it is why");
}

#[test]
fn what_a_sheet_casts_is_what_floating_casts_today_layer_for_layer() {
    // `design.rs` before `build165`: Floating was dark (1, 3, .30) and (10, 28, .44), light (1, 3, .06) and (8, 24, .18): a point of fall and a far shadow of 33 to 45 points.
    assert_eq!(SHADOW_SHEET.cast_in(true), vec![cast(1.0, 3.0, 0.30), cast(10.0, 28.0, 0.44)]);
    assert_eq!(SHADOW_SHEET.cast_in(false), vec![cast(1.0, 3.0, 0.06), cast(8.0, 24.0, 0.18)]);
    for (name, theme) in themes() {
        assert_eq!(SHADOW_SHEET.of(&theme), SHADOW_SHEET.cast_in(theme.appearance == Appearance::Dark), "{name}: the theme says which of the two looks");
        assert_eq!(SHADOW_POP.of(&theme), SHADOW_POP.cast_in(theme.appearance == Appearance::Dark), "{name}: the same for the tight one");
        assert_ne!(SHADOW_POP.of(&theme), SHADOW_SHEET.of(&theme), "{name}: and they are two shadows");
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
fn the_ring_of_a_frame_is_12_per_cent_of_the_text_and_stands_22_levels_from_the_fill_on_dark_and_24_on_light() {
    assert_eq!(EDGE_POP, 0.12);
    const { assert!(EDGE_POP > EDGE_STEP && EDGE_POP < EDGE_STEP_FIRM, "stronger than the 7 per cent edge of today, and under the firm one that Increase contrast asks for") };
    let mut table = String::new();
    for (name, theme) in themes() {
        let fill = fill(&theme, Tone::Floating);
        let ring = POP.edge(&theme, false);
        assert_eq!(ring, mix(solid(fill), solid(theme.text), EDGE_POP), "{name}: 12 per cent of the text mixed into the fill taken solid");
        assert_eq!(ring.a, 1.0, "{name}: one solid colour, so that nothing shines through the line");
        assert_eq!(ring, CARD.edge(&theme, false), "{name}: the same ring for every step");
        assert_eq!(ring, SHEET.edge(&theme, false), "{name}: the same ring for every step");
        assert_eq!(ring, edge(&theme, Tone::Floating), "{name}: and the ring that `Surface::edge` draws on what floats, since `halo_and_line`");
        assert_eq!(POP.edge(&theme, true), mix(solid(fill), solid(theme.text), EDGE_STEP_FIRM), "{name}: Increase contrast keeps the firm 30 per cent");
        let apart = levels(ring) - levels(fill);
        // The colours a picture holds (8 bits a channel), for the proof tool's table of rings (`halo.py`, RINGS): the fill, the ring of 7 per cent that was and this one.
        let hex = |colour: Hsla| {
            let rgb = colour.to_rgb();
            format!("#{:02x}{:02x}{:02x}", (rgb.r * 255.0).round() as u8, (rgb.g * 255.0).round() as u8, (rgb.b * 255.0).round() as u8)
        };
        table.push_str(&format!("RING {name:<18} {} {} {}\n", hex(solid(fill)), hex(edge_on(&theme, fill)), hex(ring)));
        table.push_str(&format!("{name:<18} ring minus fill {apart:+.1} levels\n"));
        match theme.appearance {
            Appearance::Dark => assert!(apart > 0.0, "{name}: the line is lighter than a dark fill ({apart:+.1})"),
            Appearance::Light => assert!(apart < 0.0, "{name}: the line is darker than a light fill ({apart:+.1})"),
        }
    }
    println!("{table}");
    // Cursor's line reads +25 levels on its fill in a picture (the study's `cursor.md`), and ours read +15 with the 7 per cent ring.
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    let on_dark = levels(POP.edge(&dark, false)) - levels(fill(&dark, Tone::Floating));
    let on_light = levels(POP.edge(&light, false)) - levels(fill(&light, Tone::Floating));
    assert!(on_dark >= 22.0, "Cursio Dark: the ring is {on_dark:+.1} levels from the fill, at least +22");
    assert!(on_light <= -24.0, "Cursio Light: the ring is {on_light:+.1} levels from the fill, at most -24");
}

#[test]
fn the_three_steps_are_the_table_of_the_language_and_each_number_is_a_rung() {
    assert_eq!(POP, Elevation { radius: 10.0, edge_mix: 0.12, shadow: SHADOW_POP, pad: Pad { across: 12.0, down: 6.0 }, gap: 4.0 });
    assert_eq!(CARD, Elevation { radius: 14.0, edge_mix: 0.12, shadow: SHADOW_POP, pad: Pad::all(12.0), gap: 8.0 });
    assert_eq!(SHEET, Elevation { radius: 14.0, edge_mix: 0.12, shadow: SHADOW_SHEET, pad: Pad::all(16.0), gap: 8.0 });
    assert_eq!((POP.radius, CARD.radius, SHEET.radius), (R_CONTROL, R_PANEL, R_PANEL), "a menu or a tip is a control's corner, a card and a sheet the panel's");
    assert_eq!((HALF, POP.pad), (6.0, Pad { across: MD, down: HALF }), "a card of text is 12 across and the half-rung up and down");
    assert_eq!(POP.gap, XS);
    assert_eq!((CARD.gap, SHEET.gap), (SM, SM));
    assert_eq!((CARD.pad, SHEET.pad), (Pad::all(MD), Pad::all(LG)));
    const { assert!(XS < HALF && HALF < SM, "the half-rung stands between the first two rungs and is no rung of its own") };
    assert_eq!([XS, SM, MD, LG, XL], [4.0, 8.0, 12.0, 16.0, 24.0], "the ladder is as it was");
    // The card and the sheet are the anatomy of a card (`design::card`), so that one number is said once.
    assert_eq!((CARD.radius, CARD.pad, CARD.gap), (card::CORNER, Pad::all(card::PAD), card::GAP));
    assert_eq!((SHEET.radius, SHEET.pad), (card::CORNER, Pad::all(card::SHEET_PAD)));
    // A one-line tip, a pill or a note up to 26 points tall takes the small corner and nothing else of the step changes.
    assert_eq!(POP.small(), Elevation { radius: R_SMALL, ..POP });
    assert_eq!(R_SMALL, 6.0);
    // A popover or a list that Cursio draws takes the popup's corner and nothing else of the step changes.
    assert_eq!(POP.popup(), Elevation { radius: R_POPUP, ..POP });
    assert_eq!(POP.list().popup(), Elevation { radius: R_POPUP, ..POP.list() }, "the two say the same in either order");
    // A list of rows has 4 round them (the rows carry their own room across) and nothing else of the step changes.
    assert_eq!(POP.list(), Elevation { pad: Pad::all(XS), ..POP });
    assert_eq!(POP.list().pad, Pad::all(4.0));
    for step in [POP, CARD, SHEET] {
        assert!([R_CONTROL, R_PANEL].contains(&step.radius), "{step:?}: a corner of the ladder");
        assert_eq!(step.edge_mix, EDGE_POP, "{step:?}: one ring");
    }
}

#[test]
fn an_elevated_frame_is_the_corner_the_floating_fill_the_shadow_then_the_ring_and_the_room_and_no_border_in_every_scheme_and_step() {
    for (name, theme) in themes() {
        for (what, step) in [("pop", POP), ("card", CARD), ("sheet", SHEET), ("a one-line tip", POP.small()), ("a list popover", POP.list()), ("a popup", POP.list().popup())] {
            let style = told(div().elevated(&theme, step));
            let corner = &style.corner_radii;
            assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [points(step.radius); 4], "{name}: {what} has the corner of its step, in all four");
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
