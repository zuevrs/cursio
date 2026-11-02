//! What gpui's `line_clamp(n)` counts, as the kit does it today (`fix159` t2; the audit of the 23 other places that clamp a text by lines, after b562).
//! Without `text_ellipsis()` it counts only the lines that a WRAP makes inside each line that a `\n` ends and never the `\n` lines themselves (`text_system.rs`,
//! `shape_text`: `wrapped_lines += layout.wrap_boundaries.len()`), so a text of forty short lines is forty lines in a box that was to be two. With
//! `text_ellipsis()` and a wrap width (and `n` over one) the text first goes through `LineWrapper::truncate_wrapped_line`, which does count the `\n` lines. The
//! places that clamp a text that may hold a `\n` and have `text_ellipsis()` are right by that; the places that have none cut the text by lines first
//! (`graphemes::clamp_lines`). This test is the tripwire for both halves: a kit that changes either way fails here, and the audit in the report is read again.

use super::composer_and_bar::boxes_drawn;
use super::*;
use crate::probe::named;
use gpui_kit::{AvailableSpace, Context, Render, point};

/// What the window holds while the boxes are drawn on their own.
struct Blank;
impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The height of one line of the text in these boxes.
const LINE: f32 = 16.0;

/// A box of `text` that is cut at two lines, as the places that clamp a text do: with the ellipsis, and without it.
fn clamped(text: &SharedString, name: &'static str, ellipsis: bool) -> gpui_kit::AnyElement {
    let words = div().w_full().text_size(px(12.0)).line_height(px(LINE)).line_clamp(2);
    let words = if ellipsis { words.text_ellipsis() } else { words };
    named(words.child(text.clone()), move || name.to_string()).into_any_element()
}

/// The heights of the two boxes, with the ellipsis and without it, for a text, in a column that is 300 points wide.
fn heights(cx: &mut TestAppContext, text: &str) -> (f32, f32) {
    let _guard = crate::probe::lock_window();
    cx.update(gpui_kit::init);
    let (_, cx) = cx.add_window_view(|_, _| Blank);
    let text = SharedString::from(text.to_string());
    for _ in 0..3 {
        crate::probe::forget_named("clamp-");
        let text = text.clone();
        cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), move |_, _| {
            div().flex().flex_col().w(px(300.0)).child(clamped(&text, "clamp-with", true)).child(clamped(&text, "clamp-without", false)).into_any_element()
        });
    }
    let boxes = boxes_drawn();
    (boxes["clamp-with"].3, boxes["clamp-without"].3)
}

#[gpui_kit::test]
fn a_clamp_with_an_ellipsis_counts_the_lines_that_a_break_ends_and_one_without_it_does_not(cx: &mut TestAppContext) {
    let (with, without) = heights(cx, &a_message_of_lines(40));
    assert!(with <= 2.0 * LINE + 0.5, "with `text_ellipsis()` forty short lines are cut at two: {with} high");
    assert!(without >= 40.0 * LINE - 0.5, "and without it they are forty lines, which is why a clamp with no ellipsis cuts the text by lines first: {without} high");
}

#[gpui_kit::test]
fn both_count_the_lines_that_a_wrap_makes(cx: &mut TestAppContext) {
    let (with, without) = heights(cx, &"word ".repeat(400));
    assert!((with - 2.0 * LINE).abs() <= 0.5, "one long line that wraps is cut at two lines with the ellipsis: {with} high");
    assert!((without - 2.0 * LINE).abs() <= 0.5, "and without it: {without} high");
}
