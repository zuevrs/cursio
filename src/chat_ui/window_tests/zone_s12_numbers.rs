//! The rows of the Thread at the numbers that Cursor's own code sets (the zone of the rows), read from what the window drew: the corner of the box of what a person said, the room
//! under a list, and the line, the box and the pitch of the rows of work (a tool, a thought and the line of a batch). The numbers themselves are `tests/zone_s12_numbers.rs`.

use super::thought_line::message;
use super::*;
use crate::chat::How;
use crate::widgets;
use std::time::Duration;

/// What every quad that was painted exactly where `card` is has for its smallest and its largest corner, in points: the fill of the box, and the wash that the pointer brings,
/// which is as big as it is.
fn corners_at(window: &Window, card: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    // The box of the dump is in whole points (each edge rounded), so its width can be a point off the quad's own.
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    window
        .painted_quads()
        .into_iter()
        .filter_map(|quad| {
            let bounds = quad.bounds;
            let at = (points(bounds.origin.x), points(bounds.origin.y), points(bounds.size.width), points(bounds.size.height));
            let there = near(at.0, card.0) && near(at.1, card.1) && near(at.2, card.2) && near(at.3, card.3);
            there.then(|| {
                let radii = quad.corner_radii;
                let all = [radii.top_left, radii.top_right, radii.bottom_left, radii.bottom_right].map(points);
                (all.into_iter().fold(f32::MAX, f32::min), all.into_iter().fold(0.0, f32::max))
            })
        })
        .collect()
}

#[gpui_kit::test]
fn the_box_of_what_a_person_said_is_drawn_with_a_corner_of_twelve_on_all_four_corners_at_two_widths(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let said = vec![message("what does it do?"), Event::Started, Event::Said { text: "It reads the file.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    for width in [900.0f32, 480.0] {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(700.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
                widgets::advance_clock(Duration::from_millis(250));
            }
            let card = frames_of(window, cx).get("msg-box-0").copied().expect("the box of what was said is drawn");
            let corners = corners_at(window, card);
            assert!(!corners.is_empty(), "something is painted where the box is at {width}: {card:?}");
            for (least, most) in corners {
                assert!((least - 12.0).abs() <= 0.1 && (most - 12.0).abs() <= 0.1, "the corner of the box is 12 on all four corners at {width}: {least} to {most}, {card:?}");
            }
        })
        .unwrap();
    }
}

/// A list between two paragraphs, and two paragraphs after it.
const STEPS: &str = "The steps:\n\n- read the loader\n- change the parser\n\nThen run the tests.\n\nAnd tell me what broke.";
