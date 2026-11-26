//! Figures that change in place are set in one width (b2021 F11, `k02_tabular_digits` of the study): the seconds of the pill at the field and the time of the live
//! line count without the edge of what holds them stepping by a point or two at each second, where proportional digits make it (a `1` is narrower than a `0` in most
//! faces, so `11s` turning into `12s` moves it). A step of a whole digit stays where a number really grows (`9s` into `10s`), and the same everywhere.
//!
//! The test platform gives every glyph the one width, so no width of digits could be measured in it: these tests run over a text system of their own (`Figures`), in
//! which a `1` is narrow unless the run asks for `tnum`, and which is the only difference from the platform's.

use super::*;
use crate::chat::Event;
use gpui_kit::{Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, LineLayout, Pixels, PlatformTextSystem, RenderGlyphParams, ShapedGlyph, ShapedRun, Size, TextRenderingMode};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

const PLAIN: usize = 1;
const TABULAR: usize = 2;

/// A text system with two faces: the plain one, in which a `1` is narrow as it is in most proportional faces, and the one that a run asks for with `tnum`, in which every
/// digit is as wide as a `0`. Every other glyph is six tenths of an em, as the test platform has it.
struct Figures;

impl Figures {
    /// How wide `ch` is in the face, in thousandths of an em.
    fn advance_of(face: usize, ch: char) -> f32 {
        if ch == '1' && face != TABULAR { 350.0 } else { 600.0 }
    }
}

impl PlatformTextSystem for Figures {
    fn add_fonts(&self, _fonts: Vec<Cow<'static, [u8]>>) -> gpui_kit::Result<()> {
        Ok(())
    }

    fn all_font_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn font_id(&self, descriptor: &Font) -> gpui_kit::Result<FontId> {
        let tabular = descriptor.features.tag_value_list().iter().any(|(tag, value)| tag == "tnum" && *value != 0);
        Ok(FontId(if tabular { TABULAR } else { PLAIN }))
    }

    fn font_metrics(&self, _font_id: FontId) -> FontMetrics {
        FontMetrics {
            units_per_em: 1000,
            ascent: 1025.0,
            descent: -275.0,
            line_gap: 0.0,
            underline_position: -95.0,
            underline_thickness: 60.0,
            cap_height: 698.0,
            x_height: 516.0,
            bounding_box: Bounds { origin: gpui_kit::point(-260.0, -245.0), size: gpui_kit::size(1501.0, 1364.0) },
        }
    }

    fn typographic_bounds(&self, _font_id: FontId, _glyph_id: GlyphId) -> gpui_kit::Result<Bounds<f32>> {
        Ok(Bounds { origin: gpui_kit::point(54.0, 0.0), size: gpui_kit::size(392.0, 528.0) })
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> gpui_kit::Result<Size<f32>> {
        Ok(gpui_kit::size(Self::advance_of(font_id.0, char::from_u32(glyph_id.0).unwrap_or(' ')), 0.0))
    }

    fn glyph_for_char(&self, _font_id: FontId, ch: char) -> Option<GlyphId> {
        Some(GlyphId(ch as u32))
    }

    fn glyph_raster_bounds(&self, _params: &RenderGlyphParams) -> gpui_kit::Result<Bounds<DevicePixels>> {
        Ok(Default::default())
    }

    fn rasterize_glyph(&self, _params: &RenderGlyphParams, raster_bounds: Bounds<DevicePixels>) -> gpui_kit::Result<(Size<DevicePixels>, Vec<u8>)> {
        Ok((raster_bounds.size, Vec::new()))
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let metrics = self.font_metrics(FontId(PLAIN));
        let per_em = metrics.units_per_em as f32;
        let mut x = gpui_kit::px(0.0);
        let (mut shaped, mut from) = (Vec::new(), 0);
        for run in runs {
            let to = (from + run.len).min(text.len());
            let mut glyphs = Vec::new();
            for (at, ch) in text[from..to].char_indices() {
                glyphs.push(ShapedGlyph { id: GlyphId(ch as u32), position: gpui_kit::point(x, gpui_kit::px(0.0)), index: from + at, is_emoji: false });
                x += font_size * (Self::advance_of(run.font_id.0, ch) / per_em);
            }
            if !glyphs.is_empty() {
                shaped.push(ShapedRun { font_id: run.font_id, glyphs });
            }
            from = to;
        }
        LineLayout { font_size, width: x, ascent: font_size * (metrics.ascent / per_em), descent: font_size * (metrics.descent / per_em), runs: shaped, len: text.len() }
    }

    fn recommended_rendering_mode(&self, _font_id: FontId, _font_size: Pixels) -> TextRenderingMode {
        TextRenderingMode::Grayscale
    }
}

/// A window test over the text system of `Figures`, run as `#[gpui_kit::test]` runs one.
pub(super) fn over_figures(name: &'static str, body: fn(&mut TestAppContext)) {
    gpui_kit::run_test(
        1,
        &[],
        0,
        &mut |dispatcher, _seed| {
            let mut cx = TestAppContext::build_with_text_system(dispatcher.clone(), Some(name), Arc::new(Figures));
            let _entity_refcounts = cx.app.borrow().ref_counts_drop_handle();
            body(&mut cx);
            cx.run_until_parked();
            cx.update(|cx| {
                cx.background_executor().forbid_parking();
                cx.quit();
            });
            cx.run_until_parked();
            drop(cx);
            dispatcher.drain_tasks();
            drop(dispatcher);
        },
        None,
    );
}

fn at_send() -> Vec<Event> {
    vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 2 }]
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What a text of `secs` looks like to a face: the same for every number that has as many digits, with every digit as `0`.
fn shape_of(text: &str) -> String {
    text.chars().map(|ch| if ch.is_ascii_digit() { '0' } else { ch }).collect()
}

#[test]
fn the_stand_in_draws_a_one_narrower_than_the_other_digits_unless_the_run_asks_for_tabular_figures() {
    let (plain, tabular) = (Figures.font_id(&gpui_kit::font("Menlo")).unwrap(), {
        let mut face = gpui_kit::font("Menlo");
        face.features = crate::chat_ui::motion::tabular();
        Figures.font_id(&face).unwrap()
    });
    let width = |face: FontId, text: &str| Figures.layout_line(text, gpui_kit::px(10.0), &[FontRun { len: text.len(), font_id: face }]).width;
    assert!(width(plain, "11s") < width(plain, "10s"), "in the plain face a 1 is narrow, so the stand-in can see a step");
    assert_eq!(width(tabular, "11s"), width(tabular, "10s"), "and with `tnum` it cannot");
}

fn the_pill_counts_without_its_edge_stepping_and_grows_by_one_digit_where_a_digit_comes(cx: &mut TestAppContext) {
    assert!(!crate::widgets::deterministic_clock(), "this test needs a run whose clock is not the golden's: the pill counts the seconds of the real clock there");
    // The pill is drawn where the line under the last row does not say the work (A933a): the wait for the provider is its own, and its sentence stands in every frame of the ladder.
    let (_guard, handle, terminal, view) = chat_window(cx, true, super::pill_goes::with_the_pill(at_send()));
    drawn(cx, handle, &view);
    let ladder: Vec<u64> = (2..=9).chain(10..=19).chain([20, 21, 29, 31, 41, 51, 59, 60, 61, 65, 69, 70, 71, 79, 81, 91, 99]).collect();
    // (shape of the time, the time, the width of the pill, the width of its time)
    let mut seen: Vec<(String, String, f32, f32)> = Vec::new();
    for secs in ladder {
        let boxes = hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs }]);
        let text = crate::elapsed::took_secs(secs);
        assert!(boxes.contains_key("chat-edge") && boxes.contains_key("chat-edge-time"), "the pill is drawn at {secs} s: {:?}", boxes.keys().filter(|name| name.starts_with("chat-edge")).collect::<Vec<_>>());
        seen.push((shape_of(&text), text, boxes["chat-edge"].2, boxes["chat-edge-time"].2));
    }
    let first_of = |shape: &str| seen.iter().find(|(own, ..)| own == shape).cloned().unwrap_or_else(|| panic!("no time of the shape {shape}"));
    for (shape, text, pill, time) in &seen {
        let (_, first_text, first_pill, first_time) = first_of(shape);
        assert!((time - first_time).abs() < 0.01, "{text} is {time} wide and {first_text} is {first_time}: digits that change in place stand in one width");
        assert!((pill - first_pill).abs() < 0.01, "the pill is {pill} wide at {text} and {first_pill} at {first_text}: its edge does not step for a digit that stays");
    }
    // Nothing else in the pill moves for the time: it is as wide as its time and the rest, which stays.
    let rest = seen[0].2 - seen[0].3;
    assert!(seen.iter().all(|(_, _, pill, time)| (pill - time - rest).abs() < 0.01), "only the time moves the edge of the pill, at {:?}", seen.iter().map(|(_, text, pill, time)| (text, pill - time)).collect::<Vec<_>>());
    // A digit more is a step of one digit, the same wherever it comes.
    let digit = first_of("00s").3 - first_of("0s").3;
    assert!(digit > 1.0, "a digit has a width: {digit}");
    assert!((first_of("0m 00s").3 - first_of("0m 0s").3 - digit).abs() < 0.01, "and it is the same one in minutes");
}

#[test]
fn the_pill_counts_without_its_edge_stepping_and_grows_by_one_digit_where_a_digit_comes_in_a_text_system_with_narrow_ones() {
    over_figures("the_pill_counts_without_its_edge_stepping", the_pill_counts_without_its_edge_stepping_and_grows_by_one_digit_where_a_digit_comes);
}

fn the_time_of_the_line_counts_in_one_width_for_all_of_the_seconds_that_have_two_digits(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    drawn(cx, handle, &view);
    let mut widths: Vec<(u64, f32)> = Vec::new();
    // The turn's clock is told a second at a time, and every look is drawn after the number changed, so what is drawn is the number of that second (the time is plain words that
    // change where they stand: the hold that a count that rolls waits for is not in it any more).
    for secs in 12..=57u64 {
        crate::widgets::advance_clock(Duration::from_millis(1300));
        hear(cx, handle, &terminal, &view, vec![Event::Working { doing: None, secs }]);
        let boxes = drawn(cx, handle, &view);
        let time = boxes.get("chat-live-time").unwrap_or_else(|| panic!("the line says the time at {secs} s: {:?}", boxes.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>()));
        widths.push((secs, time.2));
    }
    assert!(widths.len() > 30, "{} looks between 12 and 57 seconds", widths.len());
    let first = widths[0].1;
    for (secs, width) in &widths {
        assert!((width - first).abs() < 0.01, "at {secs} s the time is {width} wide and at {} s it is {first}: the seconds stand in one width", widths[0].0);
    }
}

#[test]
fn the_time_of_the_line_counts_in_one_width_for_all_of_the_seconds_that_have_two_digits_in_a_text_system_with_narrow_ones() {
    over_figures("the_time_of_the_line_counts_in_one_width", the_time_of_the_line_counts_in_one_width_for_all_of_the_seconds_that_have_two_digits);
}

#[test]
fn the_timer_of_a_subagent_is_set_in_tabular_figures_where_it_is_drawn() {
    // A subagent's row is drawn only with a running helper in the Thread; its timer is one line of `rich.rs`, which the lint reads: the digits that count there are the
    // digits of the pill and of the line.
    let source = std::fs::read_to_string(crate::testkit::tree::root().join("src/chat_ui/rich.rs")).expect("the source of the rows is there");
    let at = source.find("chat-subagent-time-").expect("the timer of a subagent is named");
    let before = &source[at.saturating_sub(600)..at];
    assert!(before.contains("motion::tabular()"), "the timer that counts seconds of a helper is set in tabular figures: {before}");
}
