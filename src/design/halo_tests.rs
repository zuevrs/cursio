//! The shadow and the ring of what floats (`build166` s3, `halo_and_line`, from the study of surfaces `research39`): what floats casts the tight shadow of a step
//! (`SHADOW_POP`) and has the ring of 12 per cent, and the five sheets (the palette, the agent sheet, the question of an Archive Task, the settings sheet of omp, the picker sheet of omp)
//! keep the far shadow they always had (`SHADOW_SHEET`), so they do not move.
//!
//! The halo of a shadow is READ here and not guessed: `fs_shadow` of `gpui-pre-wgpu`'s `shaders.wgsl` is written out below step for step (four samples of the gaussian
//! down the box, the `erf` of GPUI along it), and the alpha of the dark `SHADOW_POP` is the one that leaves the pane 25 (give or take 5) per cent darker at the box's
//! edge and under 10 within 6 points below and 3 at the side. A small Python model in the study `build166_surfaces_halo_menus` is the same arithmetic.

use super::*;
use gpui_kit::{AbsoluteLength, StyleRefinement};

/// What a part was told, to read it back.
fn told(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

// ---- the shader ---------------------------------------------------------------------------------------------------------------------

/// GPUI's approximation of the error function (`erf` in `shaders.wgsl`).
fn erf(v: f64) -> f64 {
    let sign = if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 };
    let a = v.abs();
    let r1 = 1.0 + (0.278393 + (0.230389 + (0.000972 + 0.078108 * a) * a) * a) * a;
    let r2 = r1 * r1;
    sign - sign / (r2 * r2)
}

fn gaussian(x: f64, sigma: f64) -> f64 {
    (-(x * x) / (2.0 * sigma * sigma)).exp() / ((2.0 * std::f64::consts::PI).sqrt() * sigma)
}

/// `blur_along_x`: the share of a row of the box that the gaussian lets through at `x` from the box's middle, `y` rows from it.
fn blur_along_x(x: f64, y: f64, sigma: f64, corner: f64, half: (f64, f64)) -> f64 {
    let delta = (half.1 - corner - y.abs()).min(0.0);
    let curved = half.0 - corner + (corner * corner - delta * delta).max(0.0).sqrt();
    let k = 0.5f64.sqrt() / sigma;
    (0.5 + 0.5 * erf((x + curved) * k)) - (0.5 + 0.5 * erf((x - curved) * k))
}

/// `fs_shadow` for one blurred rect of half size `half` at `point` from its middle: the four samples that the shader takes down the box.
fn cover(point: (f64, f64), half: (f64, f64), corner: f64, sigma: f64) -> f64 {
    let (low, high) = (point.1 - half.1, point.1 + half.1);
    let start = (-3.0 * sigma).max(low).min(high);
    let end = (3.0 * sigma).max(low).min(high);
    let step = (end - start) / 4.0;
    let mut y = start + step * 0.5;
    let mut alpha = 0.0;
    for _ in 0..4 {
        alpha += blur_along_x(point.0, point.1 - y, sigma, corner, half) * gaussian(y, sigma) * step;
        y += step;
    }
    alpha
}

#[derive(Clone, Copy, Debug)]
enum Where {
    Below,
    Above,
    Beside,
}

/// The box that the study measured on: 200 by 120, with the corner of a menu, read at the middle of an edge, far from its corners.
const BOX_HALF: (f64, f64) = (100.0, 60.0);
const BOX_CORNER: f64 = 10.0;

/// How much of the pane's light the layers take at `d` points from the box, read at the middle of a pixel (0.5 is the first pixel out): each layer is black of its alpha
/// over what is under it, so the pane keeps the product of what each leaves.
fn darkening(layers: &[Layer], at: Where, d: f64) -> f64 {
    let point = match at {
        Where::Below => (0.0, BOX_HALF.1 + d),
        Where::Above => (0.0, -BOX_HALF.1 - d),
        Where::Beside => (BOX_HALF.0 + d, 0.0),
    };
    let keep = layers.iter().fold(1.0, |keep, layer| {
        let from_the_layer = (point.0, point.1 - f64::from(layer.down));
        keep * (1.0 - f64::from(layer.alpha) * cover(from_the_layer, BOX_HALF, BOX_CORNER, f64::from(layer.blur)))
    });
    1.0 - keep
}

fn per_cent(layers: &[Layer], at: Where, d: f64) -> f64 {
    100.0 * darkening(layers, at, d)
}

// ---- what floats casts the tight shadow and a sheet keeps the far one -----------------------------------------------------------------------

#[test]
fn what_floats_casts_the_tight_shadow_and_a_sheet_frame_still_carries_the_old_far_layer_in_every_scheme() {
    for (name, theme) in themes() {
        let dark = theme.appearance == Appearance::Dark;
        assert_eq!(shadow(&theme, Tone::Floating), SHADOW_POP.of(&theme), "{name}: `Floating` is the tight shadow of a step");
        assert_eq!(told(div().tone(&theme, Tone::Floating)).box_shadow, Some(SHADOW_POP.of(&theme)), "{name}: and a box given the tone casts it");
        assert_eq!(SHADOW_POP.of(&theme).len(), 3, "{name}: three close layers");

        // The frame of a sheet: the corner of a card, the far shadow of the sheet, then the ring of what floats, and nothing else.
        let frame = told(card::sheet_frame(&theme));
        let mut wanted = SHADOW_SHEET.of(&theme);
        wanted.push(edge_ring(edge(&theme, Tone::Floating)));
        assert_eq!(frame.box_shadow, Some(wanted), "{name}: a sheet's frame carries the sheet's shadow and then the ring");
        let corner = &frame.corner_radii;
        let radius: Option<AbsoluteLength> = Some(px(card::CORNER).into());
        assert_eq!([corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left], [radius; 4], "{name}: the card's corner, in all four");
        assert_eq!(frame.background, Some(gpui_kit::Fill::from(fill(&theme, Tone::Floating))), "{name}: filled with what floats");

        // The far layer that it keeps is the old one, whole: a point of fall and a far shadow of 24 to 28 points of blur.
        let far = SHADOW_SHEET.of(&theme).pop().expect("a far layer");
        let blur = f32::from(far.blur_radius) / f32::from(px(1.0));
        assert_eq!(blur, if dark { 28.0 } else { 24.0 }, "{name}: the far layer's blur is the one the sheets had");
        assert_eq!(far.offset.y, px(if dark { 10.0 } else { 8.0 }), "{name}: and its fall");
    }
}

/// The five sheets name the shadow that they keep: what they draw is not read from a window here (each has its own window tests for its looks), so the sources are read for
/// the one call. A sheet that takes `tone(.., Floating)` again would lose the far layer and move. MENDED to the new fact (r205: build168's s9 moved the sheets onto their step,
/// `elevated(&theme, design::SHEET)`, whose shadow is `SHADOW_SHEET` by name): the call is `sheet_tone`, `card::sheet_frame` or the step `design::SHEET`.
#[test]
fn the_five_sheets_ask_for_the_far_shadow_by_name() {
    for (what, source) in [
        ("the palette", include_str!("../palette.rs")),
        ("the agent sheet", include_str!("../chat_ui/agent_sheet.rs")),
        ("Archive Task", include_str!("../workspace/tasks/sheet.rs")),
        ("the settings sheet of omp", include_str!("../chat_ui/omp_settings/sheet.rs")),
        ("the picker sheet of omp", include_str!("../chat_ui/omp_sheets/view.rs")),
    ] {
        assert!(
            source.contains(".sheet_tone(") || source.contains("sheet_frame(") || source.contains("design::SHEET"),
            "{what} keeps the far shadow of a sheet: `sheet_tone`, `card::sheet_frame` or the step `design::SHEET`"
        );
    }
}

// ---- the halo ---------------------------------------------------------------------------------------------------------------------------

const DISTANCES: [f64; 10] = [0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0];

/// The table that the report quotes (`cargo test ... the_halo -- --nocapture`): the darkening of the pane by distance, below, beside and above the box.
fn table(name: &str, layers: &[Layer], out: &mut String) {
    for at in [Where::Below, Where::Beside, Where::Above] {
        let label = format!("{at:?}");
        out.push_str(&format!("HALO {name:<12} {label:<7}"));
        for d in DISTANCES {
            out.push_str(&format!(" {:5.1}", per_cent(layers, at, d)));
        }
        out.push('\n');
    }
}

/// The alpha of the dark `SHADOW_POP` is mended on this arithmetic. The study fitted .10 on a picture of Cursor's menu, which the shader would leave 21 per cent
/// darker at the box's edge (the picture reads 26 to 28); .12 leaves 25, in the middle of the 25 (give or take 5) that was asked for, and the pane is under 10 per
/// cent darker from 4 points below and 2 beside.
#[test]
fn the_halo_of_the_dark_pop_is_25_per_cent_at_the_edge_and_under_10_from_6_points_below_and_3_beside() {
    let layers = SHADOW_POP.layers(true);
    let mut out = format!("HALO {:<12} {:<7} {}\n", "", "", DISTANCES.map(|d| format!("{d:5}")).join(" "));
    table("pop dark", layers, &mut out);
    table("pop light", SHADOW_POP.layers(false), &mut out);
    table("sheet dark", SHADOW_SHEET.layers(true), &mut out);
    table("sheet light", SHADOW_SHEET.layers(false), &mut out);
    println!("{out}");
    let edge_below = per_cent(layers, Where::Below, 0.5);
    assert!((20.0..=30.0).contains(&edge_below), "the pane is {edge_below:.1} per cent darker at the box's edge below it, 25 give or take 5");
    assert!((24.0..=27.0).contains(&edge_below), "{edge_below:.1}: the middle of that, which is where Cursor's own picture reads (26 to 28)");
    for (at, d) in [(Where::Below, 6.0), (Where::Beside, 3.0), (Where::Below, 4.0), (Where::Beside, 2.0)] {
        let seen = per_cent(layers, at, d);
        assert!(seen < 10.0, "{at:?} at {d} points the pane is still {seen:.1} per cent darker, under 10 is asked");
    }
    assert!(per_cent(layers, Where::Above, 0.5) < 5.0, "above the box there is hardly a shadow: the layers fall");
    // A little less would be a thinner halo and no more would be a heavier one; a mend moves this alpha and so the tests above and below say why it is here.
    assert_eq!(layers.iter().map(|layer| layer.alpha).collect::<Vec<_>>(), [0.12, 0.12, 0.12], "the alpha that these numbers are for");
}

/// Light: the halo is gone as fast, and it is lighter than the dark one at the edge by about as much as the look is (Cursor's own alphas, 4, 4 and 2 per cent).
#[test]
fn the_halo_of_the_light_pop_is_under_10_per_cent_everywhere_and_under_5_from_2_points() {
    let layers = SHADOW_POP.layers(false);
    for at in [Where::Below, Where::Beside, Where::Above] {
        assert!(per_cent(layers, at, 0.5) < 10.0, "{at:?}: {:.1} per cent at the edge", per_cent(layers, at, 0.5));
        assert!(per_cent(layers, at, 2.0) < 5.0, "{at:?}: {:.1} per cent at 2 points", per_cent(layers, at, 2.0));
    }
}

/// What the rail's pill and card, and Quick Entry's card, cast before: each had a `cast` of its own that was deleted (`rail_ui.rs`, `quick_entry_ui.rs`). Their alphas
/// were 34 and 30 per cent on a dark look and 8 and 16 on a light one; they fell 1 and 2 points, and 1 and 4, with 2 and 7, and 2 and 12, points of blur.
fn old_rail(dark: bool) -> Vec<Layer> {
    let (near, far) = if dark { (0.34, 0.30) } else { (0.08, 0.16) };
    vec![Layer { down: 1.0, blur: 2.0, alpha: near }, Layer { down: 2.0, blur: 7.0, alpha: far }]
}

fn old_quick_entry(dark: bool) -> Vec<Layer> {
    let (near, far) = if dark { (0.34, 0.30) } else { (0.08, 0.16) };
    vec![Layer { down: 1.0, blur: 2.0, alpha: near }, Layer { down: 4.0, blur: 12.0, alpha: far }]
}

/// The proof tool says a picture that only got lighter or moved its ring is explained (`halo.py prove`). That is true only if the new shadow is nowhere stronger than the
/// one it replaces: at no distance, below, beside or above the box, but for a quarter of a level of 255 (0.1 per cent): the light look's far layer of 2 per cent is seen 21 points
/// below at 0.10 where the rail's old cast left 0.04, which no flat pixel shows (white needs 0.2 to fall one level) and which the rail's own window, 10 points of margin, never draws.
#[test]
fn the_tight_shadow_is_nowhere_darker_than_any_shadow_it_replaces_so_a_picture_only_gets_lighter() {
    for dark in [true, false] {
        let look = if dark { "dark" } else { "light" };
        let new = SHADOW_POP.layers(dark);
        let old = [("a sheet or the old `Floating`", SHADOW_SHEET.layers(dark).to_vec()), ("the rail's cast", old_rail(dark)), ("Quick Entry's cast", old_quick_entry(dark))];
        for (what, before) in old {
            for at in [Where::Below, Where::Above, Where::Beside] {
                for step in 1..=96 {
                    let d = step as f64 * 0.5;
                    let (then, now) = (darkening(&before, at, d), darkening(new, at, d));
                    assert!(now <= then + 0.001, "{look}: {at:?} at {d} points: {:.2} per cent where {what} left {:.2}", 100.0 * now, 100.0 * then);
                }
            }
        }
    }
}

/// The windows of the rail and of Quick Entry leave a margin round their card and cut a shadow that goes past it, which shows as a line. The tight shadow is under one per
/// cent where the margin ends, so the cut is not seen (the rail's margin is 10 points and Quick Entry's 24).
#[test]
fn the_tight_shadow_is_under_one_per_cent_at_the_margin_of_the_rail_and_of_quick_entry() {
    for dark in [true, false] {
        for (what, margin) in [("the rail", crate::rail::PAD), ("Quick Entry", crate::quick_entry::MARGIN)] {
            for at in [Where::Below, Where::Beside, Where::Above] {
                let seen = per_cent(SHADOW_POP.layers(dark), at, margin);
                assert!(seen < 1.0, "dark {dark}: at the margin of {what} ({margin} points) {at:?} the pane is {seen:.2} per cent darker");
            }
        }
    }
}
