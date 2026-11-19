//! The strip of facts stands ON the top edge of the field (build326, the owner's A948e: the `Files 1` chip lay badly over the field, better as in Cursor). The row that
//! says `Files 1`, `Queue 2`, `Changes` and the rest was a line of chips centred on the card's top edge: half of every chip lay over the Thread and half over the field,
//! across its border, and the first of them over the corner of the card and the circle of the `+`. It is ONE strip docked on that edge now, as Cursor docks the bar of its
//! changed files on the input: as wide as the field, its bottom edge is the field's top edge (no gap between them and no overlap), the chips are inside it as they were
//! (the same order, the same fold into `+N`, the same presses and names) and nothing of it is drawn over the field's border. The strip has the round corners at the top and
//! the field has square ones under it, so that the two are one block. Where the row has nothing to say there is no strip and the field is what it was: round at all four corners.
//! The way back to the latest, a pill over the foot of the Thread, is lifted by what the strip reaches, so that it stands clear over the strip and is not sunk in it.
//!
//! Read at 900 and at 640 points, in the one row and stacked, in a dark, a light and a glass look, from the boxes that the window names and from the quads that it painted
//! (the test platform draws no picture).

use super::composer_and_bar::drawn_with;
use super::composer_axis::drawn_in;
use super::mentions_and_drafts::a_project;
use super::*;
use crate::chat::Detail;

type Seen = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// How tall the strip is, from the code that draws it.
pub(super) const STRIP: f32 = crate::chat_ui::foot_chips::STRIP;

/// How far in from each end of the strip the first and the last of what it holds stand, from the code that draws it (8 since A1013c, it was 12).
pub(super) const STRIP_SIDE: f32 = crate::chat_ui::foot_chips::STRIP_SIDE;

/// The top of the strip that stands on this field: its height over the field's top edge, where it ends. The tests of the places that were pinned to the line that was
/// centred on that edge read the new place from here.
pub(super) fn strip_top(field: (f32, f32, f32, f32)) -> f32 {
    field.1 - STRIP
}

/// The middle of what the strip holds, which is what the working line and a chip are centred on: half way between the strip's own line (the point under its top) and the
/// field's top edge, where the strip ends.
pub(super) fn strip_middle(field: (f32, f32, f32, f32)) -> f32 {
    field.1 - (STRIP - 1.0) / 2.0
}

/// A Thread in `dir` that read one file and is over: the row says `Files 1` and nothing else.
fn read_one_file(dir: &Path) -> Vec<Event> {
    vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-strip-docked".into()) },
        Event::User { text: "look at it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "r0".into(), title: "Read src/lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "r0".into(), title: "Read src/lib.rs".into(), ok: true, details: vec![Detail::File("src/lib.rs".into())], stopped: false },
        Event::Said { text: "Done with that.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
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

/// Whether two colours are the same one, to a hundredth of each part.
fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01 && (a.a - b.a).abs() <= 0.01
}

/// What the strip is in this frame, or what is wrong with it: the faults, each said with where it was read.
fn read(window: &Window, seen: &Seen, theme: Theme, when: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let (Some(&strip), Some(&field)) = (seen.get("chat-foot-row"), seen.get("chat-field")) else {
        return vec![format!("{when}: the strip or the field is not drawn: {:?}", names_with(seen, "chat-foot-row").into_iter().chain(names_with(seen, "chat-field")).collect::<Vec<_>>())];
    };
    // The strip is ON the field's top edge: its bottom is where the field begins, and it is as wide as the field.
    if (strip.1 + strip.3 - field.1).abs() > 0.5 {
        faults.push(format!("{when}: the strip's bottom edge is not the field's top edge: strip {strip:?}, field {field:?}"));
    }
    if (strip.0 - field.0).abs() > 0.5 || (strip.0 + strip.2 - (field.0 + field.2)).abs() > 0.5 {
        faults.push(format!("{when}: the strip is not as wide as the field: strip {strip:?}, field {field:?}"));
    }
    // The chip is in the strip and nothing of it is over the field's border; it is the only one, and it is the Files chip.
    let chips = names_with(seen, "chat-foot-chip-");
    if chips != ["chat-foot-chip-files"] {
        faults.push(format!("{when}: the row is the one chip `Files`, and these are drawn: {chips:?}"));
    }
    if let Some(&chip) = seen.get("chat-foot-chip-files") {
        if chip.1 < strip.1 - 0.5 || chip.1 + chip.3 > strip.1 + strip.3 + 0.5 || chip.1 + chip.3 > field.1 + 0.5 {
            faults.push(format!("{when}: the chip is not inside the strip, over the field's border: chip {chip:?}, strip {strip:?}, field {field:?}"));
        }
        if chip.0 < strip.0 - 0.5 || chip.0 + chip.2 > strip.0 + strip.2 + 0.5 {
            faults.push(format!("{when}: the chip runs out of the strip's sides: chip {chip:?}, strip {strip:?}"));
        }
    }
    // What was painted: the strip is a quad of the field's own ground with round corners at the top and square ones at the bottom, and the field (its fill and its edge,
    // which are as big as it is) has square corners at the top and round ones at the bottom: the two are one block, with no notch where they meet.
    let quads = painted(window);
    let ground = theme.field_ground().to_rgb();
    match quads.iter().find(|quad| same(quad.at, strip) && quad.fill.is_some_and(|fill| alike(fill, ground))) {
        None => faults.push(format!("{when}: no quad of the field's ground is painted where the strip is: {strip:?}")),
        Some(quad) => {
            if (quad.top - design::R_PANEL).abs() > 0.5 || quad.bottom > 0.5 {
                faults.push(format!("{when}: the strip is round at the top ({}) and square at the bottom ({}): {strip:?}", quad.top, quad.bottom));
            }
        }
    }
    let field_quads: Vec<&Painted> = quads.iter().filter(|quad| same(quad.at, field)).collect();
    if field_quads.is_empty() {
        faults.push(format!("{when}: nothing is painted where the field is: {field:?}"));
    }
    // Mended to the new fact (his A964e): the field has its own corner, `R_FIELD`; the strip that stands on it keeps the panel's.
    for quad in field_quads {
        if quad.top > 0.5 || (quad.bottom - design::R_FIELD).abs() > 0.5 {
            faults.push(format!("{when}: a quad of the field is round at the top ({}) or not round at the bottom ({}), under a strip: {field:?}", quad.top, quad.bottom));
        }
    }
    faults
}

#[gpui_kit::test]
fn the_files_chip_stands_in_one_strip_docked_on_the_field_as_wide_as_it_with_nothing_over_its_border_in_the_row_and_stacked_at_900_and_640(cx: &mut TestAppContext) {
    let dir = a_project("strip-docked");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_one_file(&dir));
    cx.update_window(handle, |_, window, cx| {
        let mut faults = Vec::new();
        for (look, theme) in looks() {
            view.update(cx, |view, cx| view.set_theme(theme, cx));
            for width in [900.0f32, 640.0] {
                let one_row = drawn_in(window, cx, width);
                faults.extend(read(window, &one_row, theme, &format!("{look}, one row, {width} points")));
                let stacked = drawn_with(&view, "one\ntwo", window, cx);
                faults.extend(read(window, &stacked, theme, &format!("{look}, stacked, {width} points")));
                assert!(stacked["chat-field"].3 > one_row["chat-field"].3 + 20.0, "{look}, {width} points: two lines make the stacked card: {:?} after {:?}", stacked["chat-field"], one_row["chat-field"]);
                drawn_with(&view, "", window, cx);
            }
        }
        assert!(faults.is_empty(), "the strip is not one block with the field:\n{}", faults.join("\n"));
    })
    .unwrap();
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
    assert!((strip.1 + strip.3 - field.1).abs() <= 0.5, "the strip stands on the field: {strip:?} {field:?}");
    // The air that the way back keeps over what stands on the field is the one that it kept over the pills of it: S2.
    assert!(strip.1 - (pill.1 + pill.3) >= S2 - 0.5, "the way back ends {} over the strip, and should end {S2} over it at the least: {pill:?} {strip:?}", strip.1 - (pill.1 + pill.3));
}
