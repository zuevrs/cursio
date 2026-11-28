//! The row of pills over the field and what the tests of the places read from it (his A1146f, 2026-11-27: the strip was ONE band docked on the field's top edge, with a fill, a ring and round
//! corners at its top and the field's own top corners squared to meet it, `Files 1` and the rest inside it; Cursor draws outline pills standing over the field, with nothing docked). The band
//! is gone, and the test that read it as one block with the field (its fill, its round top, the field's square top, no gap between the two) is deleted with it: it pinned the look of a thing
//! that does not exist any more (pack_composer_popups_like_cursor_1127, rule 8). What stays here is what is still true and not a look: where nothing stands over the field it is round at all four
//! corners, the way back to the latest stands clear over the row, and the two places that the other tests of the foot read the row from (`strip_top`, `strip_middle`).
//!
//! Read from the boxes that the window names and from the quads that it painted (the test platform draws no picture).

use super::composer_axis::drawn_in;
use super::mentions_and_drafts::a_project;
use super::*;
use crate::chat::Detail;

/// How far the row reaches over the field's top edge (its pills and the air under them), from the code that draws it.
pub(super) const STRIP: f32 = crate::chat_ui::foot_chips::STRIP;

/// How far in from each end of the strip the first and the last of what it holds stand, from the code that draws it (8 since A1013c, it was 12).
pub(super) const STRIP_SIDE: f32 = crate::chat_ui::foot_chips::STRIP_SIDE;

/// The top of the row that stands over this field: `STRIP` over the field's top edge. The tests of the places that were pinned to the line that was centred on that edge read the place from here.
pub(super) fn strip_top(field: (f32, f32, f32, f32)) -> f32 {
    field.1 - STRIP
}

/// The middle of the pills of the row, which is what the working line and a chip are centred on: half a pill under the row's top.
pub(super) fn strip_middle(field: (f32, f32, f32, f32)) -> f32 {
    strip_top(field) + crate::chat_ui::foot_chips::POD / 2.0
}

/// A Thread that has nothing for the row to say: it read nothing and ran nothing.
fn quiet(dir: &Path) -> Vec<Event> {
    vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-strip-quiet".into()) },
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The looks: a dark and a light one, and each of them on the glass, where the pane lets the desktop through and a ground that is not the field's own shows as a square.
fn looks() -> Vec<(&'static str, Theme)> {
    vec![
        ("dark", Theme::new(Appearance::Dark)),
        ("light", Theme::new(Appearance::Light)),
        ("dark on the glass", Theme::new(Appearance::Dark).glassy()),
        ("light on the glass", Theme::new(Appearance::Light).glassy()),
    ]
}

/// A length of the painted scene (scaled pixels) in points.
fn points(pixels: impl Into<f64>, scale: f32) -> f32 {
    pixels.into() as f32 / scale
}

/// One quad of the last frame, in points: its box, the radius of its top corners (the larger of the two) and of its bottom ones, and its fill where it is one colour.
struct Painted {
    at: (f32, f32, f32, f32),
    top: f32,
    bottom: f32,
    fill: Option<gpui_kit::Rgba>,
}

fn painted(window: &Window) -> Vec<Painted> {
    let scale = window.scale_factor();
    window
        .painted_quads()
        .into_iter()
        .map(|quad| {
            let radius = |at: gpui_kit::ScaledPixels| points(at, scale);
            let (radii, bounds) = (quad.corner_radii, quad.bounds);
            Painted {
                at: (points(bounds.origin.x, scale), points(bounds.origin.y, scale), points(bounds.size.width, scale), points(bounds.size.height, scale)),
                top: radius(radii.top_left).max(radius(radii.top_right)),
                bottom: radius(radii.bottom_left).max(radius(radii.bottom_right)),
                fill: quad.background.as_solid().map(|fill| fill.to_rgb()),
            }
        })
        .collect()
}

/// Whether two boxes are the same one, to half a point.
fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5 && (a.2 - b.2).abs() <= 0.5 && (a.3 - b.3).abs() <= 0.5
}

#[gpui_kit::test]
fn where_the_row_has_nothing_to_say_there_is_no_strip_and_the_field_is_round_at_all_four_corners(cx: &mut TestAppContext) {
    let dir = a_project("strip-quiet");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, quiet(&dir));
    cx.update_window(handle, |_, window, cx| {
        let mut faults = Vec::new();
        for (look, theme) in looks() {
            view.update(cx, |view, cx| view.set_theme(theme, cx));
            for width in [900.0f32, 640.0] {
                let seen = drawn_in(window, cx, width);
                let when = format!("{look}, {width} points");
                if !names_with(&seen, "chat-foot-row").is_empty() || !names_with(&seen, "chat-foot-chip-").is_empty() {
                    faults.push(format!("{when}: the row has nothing to say, and something is drawn: {:?}", names_with(&seen, "chat-foot-")));
                }
                let field = seen["chat-field"];
                let quads = painted(window);
                let field_quads: Vec<&Painted> = quads.iter().filter(|quad| same(quad.at, field)).collect();
                if field_quads.is_empty() {
                    faults.push(format!("{when}: nothing is painted where the field is: {field:?}"));
                }
                // Mended to the new fact (his A964e): the field's own corner, `R_FIELD`, at the top and at the bottom.
                for quad in field_quads {
                    if (quad.top - design::R_FIELD).abs() > 0.5 || (quad.bottom - design::R_FIELD).abs() > 0.5 {
                        faults.push(format!("{when}: the field has no strip on it and is round at the top ({}) and at the bottom ({}) as it was: {field:?}", quad.top, quad.bottom));
                    }
                }
            }
        }
        assert!(faults.is_empty(), "the field is not what it was where nothing stands on it:\n{}", faults.join("\n"));
    })
    .unwrap();
}

/// Three turns with long answers, the last of which read one file: the Thread is taller than the window, and the strip says `Files 1`.
fn long_thread_that_read_a_file(dir: &Path) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-strip-latest".into()) }];
    for turn in 0..3 {
        said.push(Event::User { text: format!("Prompt number {turn}: please do the thing, and show the code"), queued: false, files: Vec::new() });
        said.push(Event::Started);
        if turn == 2 {
            said.push(Event::ToolBegan { id: "r0".into(), title: "Read src/lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
            said.push(Event::ToolEnded { id: "r0".into(), title: "Read src/lib.rs".into(), ok: true, details: vec![Detail::File("src/lib.rs".into())], stopped: false });
        }
        let mut text = format!("Answer {turn}\n\n");
        for part in 0..8 {
            text.push_str(&format!("A paragraph of the answer, part {part}, which goes on a little.\n\n```rust\nfn part_{part}() {{\n    let x = {part};\n}}\n```\n\n"));
        }
        said.push(Event::Said { text, fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The way back to the latest is a pill that stands over the foot of the Thread, and the strip lies over the foot of it too, further than the pill's old place: the pill is
/// lifted by what the strip reaches, so that its bottom edge stands clear over the strip's top and is not sunk in it.
#[gpui_kit::test]
fn the_way_back_to_the_latest_stands_clear_over_the_strip_and_is_not_sunk_in_it(cx: &mut TestAppContext) {
    use super::composer_and_bar::frames_of;
    use super::scroll_scan::{Scene, Start};
    let dir = a_project("strip-latest");
    let scene = Scene { name: "files_strip_docked", history: long_thread_that_read_a_file(&dir), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, (860.0, 520.0));
    opened.settle(cx, 300);
    opened.put(cx, Start::Above(60.0));
    let seen = cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open");
    let (Some(&pill), Some(&strip), Some(&field)) = (seen.get("chat-latest"), seen.get("chat-foot-row"), seen.get("chat-field")) else {
        panic!("the way back, the strip and the field are drawn: {:?}", names_with(&seen, "chat-"));
    };
    assert!(strip.1 + strip.3 <= field.1 + 0.5, "the row stands over the field: {strip:?} {field:?}");
    // The air that the way back keeps over what stands on the field is the one that it kept over the pills of it: S2.
    assert!(strip.1 - (pill.1 + pill.3) >= S2 - 0.5, "the way back ends {} over the strip, and should end {S2} over it at the least: {pill:?} {strip:?}", strip.1 - (pill.1 + pill.3));
}
