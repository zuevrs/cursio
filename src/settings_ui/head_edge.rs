//! The faint edge under the head of a page while its body is scrolled: a shadow three points deep that fades from black to nothing, with a line one point
//! thick at its top, so that rows that have gone up under the title are seen to have gone somewhere. Rex Beta's page head casts the same two (the shadow black
//! at 7 per cent on a light scheme and 18 on a dark one, the line the text's ink at 10 per cent) and nothing at the top of a page, where there is nothing to tell
//! apart (pack_zone_s04, S4-SH09). The line here is Cursio's own divider (6 per cent of the text, a firm one for Increase contrast).

use super::*;

/// How thick the line at the foot of the head is, in points.
const LINE: f32 = 1.0;
/// How deep the shadow is, in points: the line stands over its first point.
const FADE: f32 = 3.0;

/// How much black the shadow starts with at this scroll offset (an offset is never above 0), or none while the body has not moved: the rule that the
/// list of pages uses (`page_list_edges`), and a darker black on a dark scheme, where a light one is not seen.
pub(super) fn head_shadow(offset: f32, dark: bool) -> Option<f32> {
    page_list_edges(offset, 0.0).0.then_some(if dark { 0.18 } else { 0.07 })
}

/// The edge as a canvas over the top of the body, painted after the body is laid out, in the frame that laid it out (what a view reads of a scroll when it
/// is built is the last frame's). `lined` is false where a hairline already stands under the head (the page of one agent has its own), so two do not stack.
pub(super) fn head_edge(scroll: ScrollHandle, theme: &Theme, lined: bool) -> AnyElement {
    let (line, dark) = (design::line(theme, Tone::Raised), theme.appearance == crate::theme::Appearance::Dark);
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let Some(alpha) = head_shadow(f32::from(scroll.offset().y), dark) else { return };
            let black = gpui_kit::black();
            let fade = gpui_kit::linear_gradient(
                180.0,
                gpui_kit::linear_color_stop(black.opacity(alpha), 0.0),
                gpui_kit::linear_color_stop(black.opacity(0.0), 1.0),
            );
            window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, gpui_kit::size(bounds.size.width, px(FADE))), fade));
            if lined {
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, gpui_kit::size(bounds.size.width, px(LINE))), line));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w_full()
    .h(px(FADE))
    .into_any_element()
}
