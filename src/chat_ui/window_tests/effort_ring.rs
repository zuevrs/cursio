//! The ring of a landing as the window draws it (`build86_effort_like_the_video`, e3). The window snaps the border of a quad to whole device pixels, so what
//! reaches the screen is a count of pixels and not the number of points that the arithmetic says: the test reads the quads that the window painted last
//! (`painted_quads`) and finds the ring in them, so that what is pinned is the picture and not the curve beside it.

use super::effort_card_frames::{STEP, bring_to_front, card_open, confirm, key, pass};
use super::*;
use std::time::Duration;

/// The ring in the quads painted last, as `(the width of its border in device pixels, its radius in device pixels)`: a circle (its corners are half its
/// width) with no fill, a border, and wider than the handle's own disc.
fn ring_of(window: &Window) -> Option<(f32, f32)> {
    window.painted_quads().iter().find_map(|quad| {
        let device = |size: gpui::ScaledPixels| f64::from(size) as f32;
        let (width, height) = (device(quad.bounds.size.width), device(quad.bounds.size.height));
        let (edge, round) = (device(quad.border_widths.top), device(quad.corner_radii.top_left));
        let clear = quad.background.as_solid().is_some_and(|colour| colour.a == 0.0);
        (clear && edge > 0.0 && (width - height).abs() < 0.5 && width >= 30.0 && (round - width / 2.0).abs() < 1.0).then_some((edge, round))
    })
}

#[gpui_kit::test]
fn the_ring_the_window_draws_is_whole_pixels_of_a_point_and_a_half_at_its_birth_and_never_thicker_after(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    bring_to_front(cx, handle);
    card_open(cx, handle, &terminal, &view, "max");
    // Down to the first stop and up to the top again: now the handle comes by a move and a ring leaves it.
    key(cx, handle, "home");
    confirm(cx, &terminal, "default");
    pass(cx, handle, Duration::from_millis(800));
    key(cx, handle, "end");
    confirm(cx, &terminal, "max");
    let mut seen: Vec<(f32, f32, f32)> = Vec::new();
    for _ in 0..70 {
        pass(cx, handle, STEP);
        let (found, scale) = cx.update_window(handle, |_, window, _| (ring_of(window), window.scale_factor())).unwrap();
        if let Some((edge, round)) = found {
            seen.push((edge, round, scale));
        }
    }
    assert!(seen.len() >= 40, "the ring is drawn for most of its half second: {} frames of 70 had one", seen.len());
    let scale = seen[0].2;
    for &(edge, round, _) in &seen {
        assert!((edge - edge.round()).abs() < 1e-3 && edge >= 1.0, "a border of {edge} device pixels is not whole pixels");
        let points = edge / scale;
        assert!((0.95..=1.55).contains(&points), "the ring is {points} points thick ({edge} pixels at {scale} to the point); the video's is 1.44 through its blur");
        assert!(round > 0.0);
    }
    let edges: Vec<f32> = seen.iter().map(|ring| ring.0).collect();
    assert!(edges.windows(2).all(|pair| pair[1] <= pair[0]), "it only thins: {edges:?}");
    assert!(seen.windows(2).all(|pair| pair[1].1 >= pair[0].1), "and it only spreads");
    // At its birth it is the stroke of the table, to the pixel: 1.5 points is 1 pixel at one to the point and 3 at two (halves go towards zero).
    let wanted = (1.5 * scale - 0.5).ceil().max(1.0);
    assert_eq!(seen[0].0, wanted, "the ring begins {} pixels thick at {scale} to the point", seen[0].0);
}
