//! The Files chip of the strip, end to end (b2898, item 4 of `pack_ink_ladder_like_cursor_1119`; the owner's A1013c, «`N Files` is a label and not a button put on a band», and A1023, the three greys of Cursor).
//! Cursor's `2 Files` is a word on the line of its bar, in the second grey, and in the first when the pointer is on it. The chip `Files 1` of this window is read here in a dark and a light look, in Classic and in
//! the Glass (the Glass of a Mac, of a Mac with macOS 26, and Cursio Light's), with the window's own boxes and quads:
//!
//! - at rest it paints NO box of its own (no fill, no rim, no lifted tone: no quad of the frame has the chip's box), so it does not read as a tab, and the words it is given are the quiet ink of the
//!   Thread (`dim`);
//! - under the pointer a box of the hover's wash is painted in its box, and its words are the text's own;
//! - in the Glass of Cursio Dark the quiet ink stands at the second step of the pack's ladder over the text (`ink_ladder_tests::DIM_AIM`), over the pane as the screen has it over a typical desktop.
//!
//! The test platform draws no picture, so the ink of the words is read from what `count_chip` told the element to wear (`foot_chips::chips_drawn`, as `controls::pictures_drawn` does for the icons) and the
//! box from the quads that the window painted.

use super::composer_axis::drawn_in;
use super::mentions_and_drafts::a_project;
use super::*;
use crate::chat::Detail;
use crate::chat_ui::code_blocks::dim;
use crate::chat_ui::foot_chips::{chip_wash, chips_drawn, forget_chips};
use crate::glass_style::{Platform, Strength};
use crate::theme::ink_ladder_tests::{DIM_AIM, level};
use crate::theme::typical_desktop;

type Seen = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// A Thread in `dir` that read one file and is over: the row says `Files 1` and nothing else.
pub(super) fn read_one_file(dir: &Path) -> Vec<Event> {
    vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-files-chip-ink".into()) },
        Event::User { text: "look at it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "r0".into(), title: "Read src/lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "r0".into(), title: "Read src/lib.rs".into(), ok: true, details: vec![Detail::File("src/lib.rs".into())], stopped: false },
        Event::Said { text: "Done with that.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The looks: Cursio's two as they are, and the Glass of a Mac and of macOS 26 on the dark one and the Mac's on the light one.
fn looks() -> Vec<(&'static str, Theme)> {
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    vec![
        ("Cursio Dark", dark),
        ("Cursio Light", light),
        ("Cursio Dark, glass of a Mac", dark.glassy_on(Platform::Mac, Strength::Calm)),
        ("Cursio Dark, glass of macOS 26", dark.glassy_on(Platform::MacTinted, Strength::Calm)),
        ("Cursio Light, glass of a Mac", light.glassy_on(Platform::Mac, Strength::Calm)),
    ]
}

/// One quad of the last frame, in points: its box, and its fill where it is one colour.
struct Quad {
    at: (f32, f32, f32, f32),
    fill: Option<gpui_kit::Rgba>,
}

fn painted(window: &Window) -> Vec<Quad> {
    let scale = window.scale_factor();
    let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
    window
        .painted_quads()
        .into_iter()
        .map(|quad| Quad {
            at: (points(quad.bounds.origin.x), points(quad.bounds.origin.y), points(quad.bounds.size.width), points(quad.bounds.size.height)),
            fill: quad.background.as_solid().map(|fill| fill.to_rgb()),
        })
        .collect()
}

/// Whether two boxes are the same one, to a point (the chip's box is read from whole points).
fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 1.0 && (a.1 - b.1).abs() <= 1.0 && (a.2 - b.2).abs() <= 1.0 && (a.3 - b.3).abs() <= 1.0
}

/// Whether two colours are the same one, to a hundredth of each part.
fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01 && (a.a - b.a).abs() <= 0.01
}

/// The pointer goes to the middle of `at` and the window is drawn twice, as GPUI needs to take a hover into the next frame, and once more after the motion clock has gone past the time that the
/// wash of the chip takes to come up (`controls::fade_hover`; the way up is read in `foot_chip_fade`): what is read is the wash that has come.
fn point_at(window: &mut Window, cx: &mut App, at: (f32, f32, f32, f32)) {
    let position = gpui_kit::point(px(at.0 + at.2 / 2.0), px(at.1 + at.3 / 2.0));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    for _ in 0..2 {
        window.render_frame(cx);
    }
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    window.render_frame(cx);
}

/// The pointer goes far from the chip, into the top left corner of the window, and the window is drawn twice and once more after the wash of the chip has had its time to go down.
fn point_away(window: &mut Window, cx: &mut App) {
    let position = gpui_kit::point(px(2.0), px(2.0));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    for _ in 0..2 {
        window.render_frame(cx);
    }
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    window.render_frame(cx);
}

fn chip_box(seen: &Seen, look: &str) -> (f32, f32, f32, f32) {
    *seen.get("chat-foot-chip-files").unwrap_or_else(|| panic!("{look}: the chip `Files 1` is not drawn: {:?}", names_with(seen, "chat-foot")))
}

#[gpui_kit::test]
fn the_files_chip_is_a_word_in_the_second_grey_at_rest_and_the_first_under_the_pointer_in_every_look(cx: &mut TestAppContext) {
    let dir = a_project("files-chip-ink");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_one_file(&dir));
    cx.update_window(handle, |_, window, cx| {
        let mut faults = Vec::new();
        for (look, theme) in looks() {
            view.update(cx, |view, cx| view.set_theme(theme, cx));
            point_away(window, cx);
            forget_chips();
            let seen = drawn_in(window, cx, 900.0);
            let chip = chip_box(&seen, look);
            // At rest: no box of its own. Any quad of the frame with the chip's own box is a fill, a rim or a lifted tone that makes it a tab (the strip's and the field's are bigger).
            let boxes_at_rest: Vec<Quad> = painted(window).into_iter().filter(|quad| same(quad.at, chip)).collect();
            if !boxes_at_rest.is_empty() {
                faults.push(format!("{look}: at rest the chip paints {} box(es) of its own, at {chip:?}", boxes_at_rest.len()));
            }
            let told = chips_drawn();
            let Some(&(rest, pointed, fill)) = told.get("chat-foot-chip-files") else {
                faults.push(format!("{look}: the chip did not say what it wears: {:?}", told.keys().collect::<Vec<_>>()));
                continue;
            };
            if fill.is_some() {
                faults.push(format!("{look}: at rest the chip is given a fill: {fill:?}"));
            }
            if rest != dim(theme) {
                faults.push(format!("{look}: at rest its words are {rest:?}, and the quiet ink of the Thread is {:?}", dim(theme)));
            }
            if pointed != theme.text {
                faults.push(format!("{look}: under the pointer its words are {pointed:?}, and the text is {:?}", theme.text));
            }
            // The second step of the ladder: over the pane as the screen has it, over a typical desktop where it is the Glass.
            if theme.glass && theme.appearance == Appearance::Dark {
                let pane = theme.pane_over(theme.held_desktop(typical_desktop()));
                let (ink, text) = (level(rest, pane, true), level(theme.text, pane, true));
                let ratio = ink / text;
                if !(DIM_AIM.0..=DIM_AIM.1).contains(&ratio) {
                    faults.push(format!("{look}: the words of the chip stand at {ratio:.2} of the text's, and the second step is {:.2} to {:.2}", DIM_AIM.0, DIM_AIM.1));
                }
            }
            // Under the pointer: the box of the hover's wash, in the chip's own box, and nothing else.
            point_at(window, cx, chip);
            let wash = chip_wash(&theme, false).to_rgb();
            let washed = painted(window).into_iter().filter(|quad| same(quad.at, chip) && quad.fill.is_some_and(|fill| alike(fill, wash))).count();
            if washed == 0 {
                faults.push(format!("{look}: under the pointer the chip paints no box of the hover's wash at {chip:?}"));
            }
            point_away(window, cx);
        }
        assert!(faults.is_empty(), "the Files chip is not a word on the strip:\n{}", faults.join("\n"));
    })
    .unwrap();
}
