//! The corner of the writing field as it is painted (his A964e: Cursor's is 0.30 of its height, ours was 0.17 to 0.22 and the same working or at rest). One test reads the quads
//! that the window painted where the field is, at the usual width (the one row of 40), at 300 points (the narrow row, whose words are cut), stacked, and at its tallest (a field of
//! fourteen lines and more, over 250 points high; it grows to three quarters of its pane), at rest and while the agent works: in all of them the corner is the field's own `design::R_FIELD`, a size and not a share of the height, and never past a
//! capsule. The test platform draws no picture, so the corner is read from the quads and the field's box from the names the window gives.

use super::composer_and_bar::drawn_with;
use super::composer_axis::drawn_in;
use super::*;

/// The radius, in points, of the top corners (the larger of the two) and of the bottom ones, of every quad that was painted exactly where the field is: its fill and its edge,
/// which are as big as it is.
fn corners_painted_at(window: &Window, field: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let scale = window.scale_factor();
    let points = |pixels: gpui_kit::ScaledPixels| f64::from(pixels) as f32 / scale;
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    window
        .painted_quads()
        .into_iter()
        .filter_map(|quad| {
            let bounds = quad.bounds;
            let at = (points(bounds.origin.x), points(bounds.origin.y), points(bounds.size.width), points(bounds.size.height));
            let there = near(at.0, field.0) && near(at.1, field.1) && near(at.2, field.2) && near(at.3, field.3);
            there.then(|| {
                let radii = quad.corner_radii;
                (points(radii.top_left).max(points(radii.top_right)), points(radii.bottom_left).max(points(radii.bottom_right)))
            })
        })
        .collect()
}

/// What is wrong with the corner of the field in this frame, said with where it was read; its share of the height is returned with it.
fn read(window: &Window, field: (f32, f32, f32, f32), when: &str, faults: &mut Vec<String>) -> f32 {
    let corners = corners_painted_at(window, field);
    if corners.is_empty() {
        faults.push(format!("{when}: nothing is painted where the field is: {field:?}"));
    }
    for (top, bottom) in corners {
        if (top - design::R_FIELD).abs() > 0.5 || (bottom - design::R_FIELD).abs() > 0.5 {
            faults.push(format!("{when}: the field's corner is {top} at the top and {bottom} at the bottom, and not {}: {field:?}", design::R_FIELD));
        }
    }
    if design::R_FIELD * 2.0 > field.3 + 0.5 {
        faults.push(format!("{when}: the corner of {} is more than a capsule of the field's height {}", design::R_FIELD, field.3));
    }
    design::R_FIELD / field.3
}

#[gpui_kit::test]
fn the_field_has_its_own_corner_at_the_usual_width_and_at_300_points_stacked_and_tallest_at_rest_and_at_work(cx: &mut TestAppContext) {
    let at_rest = vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-corner".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Said { text: "an answer".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_rest);
    cx.update_window(handle, |_, window, cx| {
        let mut faults = Vec::new();
        for state in ["at rest", "at work"] {
            if state == "at work" {
                terminal.update(cx, |terminal, cx| {
                    terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx)
                });
                view.update(cx, |view, cx| view.sync(cx));
            }
            for width in [900.0f32, 300.0] {
                let one_row = drawn_in(window, cx, width);
                let field = one_row["chat-field"];
                assert_eq!(field.3, field::ONE_ROW, "{state}, {width} points: the empty field is the one row");
                let share = read(window, field, &format!("{state}, {width} points, one row"), &mut faults);
                // The share of the height at the usual height is the one that Cursor's silhouette reads 0.30 on: a corner of about 0.45 of the row.
                assert!((0.42..=0.48).contains(&share), "{state}, {width} points: the corner is {share:.3} of the one row");
                let stacked = drawn_with(&view, "one\ntwo", window, cx);
                assert!(stacked["chat-field"].3 > field.3 + 20.0, "{state}, {width} points: two lines make the stacked card: {:?}", stacked["chat-field"]);
                read(window, stacked["chat-field"], &format!("{state}, {width} points, stacked"), &mut faults);
                let tallest = drawn_with(&view, &"line\n".repeat(14), window, cx);
                assert!(tallest["chat-field"].3 > 250.0, "{state}, {width} points: fourteen lines make a field of over 250 points: {:?}", tallest["chat-field"]);
                read(window, tallest["chat-field"], &format!("{state}, {width} points, fourteen lines"), &mut faults);
                drawn_with(&view, "", window, cx);
            }
        }
        assert!(faults.is_empty(), "the corner of the field is not its own:\n{}", faults.join("\n"));
    })
    .unwrap();
}
