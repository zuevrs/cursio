//! The two marks of the pane head's switch are one size (S2-5 of the audit of 2026-10-19): the speech bubble that goes to the Thread inked
//! about 14 by 13 points and the bare `>_` that goes to the Terminal about 11 by 7, so the one button seemed to change size when it was
//! pressed. The prompt is drawn in a box on the grid of the bubble now.

use crate::assets;
use crate::workspace::forms::switch_button;
use gpui_kit::AssetSource as _;

/// The inked box of an icon, as width and height in points when the icon is drawn at the size of the pane head's buttons (16): the
/// pixels that a renderer fills with more than a quarter of full strength, found on the icon drawn with 8 pixels to a point.
fn inked(path: &str) -> (f32, f32) {
    let svg = assets::Assets.load(path).expect("an icon").unwrap_or_else(|| panic!("{path} is not an icon of ours"));
    let renderer = gpui_kit::SvgRenderer::new(std::sync::Arc::new(()));
    let image = renderer.render_single_frame(&svg, 4.0).expect("a drawing");
    let size = image.size(0);
    let (across, down) = (size.width.0 as usize, size.height.0 as usize);
    let bytes = image.as_bytes(0).expect("a frame");
    let (mut left, mut top, mut right, mut bottom) = (across, down, 0, 0);
    for (at, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] > 64 {
            let (x, y) = (at % across, at / across);
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
        }
    }
    assert!(right > left && bottom > top, "{path} draws nothing");
    // The icon is 24 units across and is drawn 16 points wide.
    let per_pixel = 16.0 / across as f32;
    (((right - left + 1) as f32) * per_pixel, ((bottom - top + 1) as f32) * per_pixel)
}

#[test]
fn the_two_switch_marks_ink_the_same_size() {
    let to_thread = inked(switch_button(false).picture);
    let to_terminal = inked(switch_button(true).picture);
    for (side, thread, terminal) in [("wide", to_thread.0, to_terminal.0), ("high", to_thread.1, to_terminal.1)] {
        assert!(
            (thread - terminal).abs() <= 0.2 * thread.max(terminal),
            "the mark that goes to the Thread inks {thread:.1} points {side} and the one that goes to the Terminal {terminal:.1}"
        );
    }
    // Both are drawn as large as a mark of the head is (a box of 12 to 14 points), and not as the bare `>_` was.
    for (side, points) in [("wide", to_terminal.0), ("high", to_terminal.1)] {
        assert!((11.5..=14.5).contains(&points), "the mark that goes to the Terminal inks {points:.1} points {side}");
    }
    // The bare prompt is what the test is against, so it must still fail the first rule of this test. Mended for build136 to the new fact: Hugeicons' bare `>_` inks about 11.8 by 10.5
    // points (the old one 11 by 7, which this line met as "under 70% of the bubble's height"), so it is no longer that low, but it is still more than a fifth lower than the bubble, which
    // is exactly what the first rule refuses.
    let bare = inked(assets::PROMPT);
    assert!(
        (to_thread.1 - bare.1).abs() > 0.2 * to_thread.1.max(bare.1),
        "the bare prompt ({bare:?}) is what the test is against: it must still be more than a fifth lower than the bubble ({to_thread:?})"
    );
}
