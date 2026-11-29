//! The line along the foot of the address while a page loads. The address is the one place of the head that is about the page, so what the page is doing is said under it: a lit part
//! crosses the line from one end to the other over two seconds, growing as it goes and shrinking again, until the load has ended. Where motion is not wanted (`widgets::moves`) the
//! line is one steady faint bar under the whole address, which says as much and asks for no frame.
//!
//! It takes no room (it lies over the last two points of the address's box) and no pointer: the click that edits the address goes through it.

use super::*;
use gpui_kit::{AnyElement, Animation, AnimationExt as _, relative};
use crate::design::Form;

/// How long the lit part takes to cross the line once. The next crossing begins as soon as this one has left.
const CROSS: Duration = Duration::from_millis(2000);
/// How much of the line's width the lit part is where it is narrowest (at its two ends) and where it is widest (in the middle of its way).
const NARROW: f32 = 0.3;
const WIDE: f32 = 0.6;
/// How tall the line is, in points.
const THICK: f32 = 2.0;
/// How strong the line is where it does not move: quieter than the lit part of a crossing.
const STEADY: f32 = 0.45;

/// Where the lit part stands `done` of the way through a crossing (0.0 at the start, 1.0 at the end), as the left edge and the width of it in parts of the line's width: it comes in at
/// the left end, growing from `NARROW` to `WIDE` and back, goes faster in the middle of its way than at the ends (a sine's ease, as the page's own bars do), and has left at the
/// right end when the crossing is over, so that there is a moment in each crossing when none of it is on the line.
pub(super) fn span(done: f32) -> (f32, f32) {
    let done = done.clamp(0.0, 1.0);
    let width = NARROW + (WIDE - NARROW) * (std::f32::consts::PI * done).sin();
    let way = 0.5 - 0.5 * (std::f32::consts::PI * done).cos();
    (-width + (1.0 + width) * way, width)
}

/// The line of a page that loads, for the foot of the address: a track over its last two points, inset by the corner of the address so that it keeps to the straight of the
/// box, with the lit part in it. The track is what a script and the tests name.
pub(super) fn bar(theme: &Theme) -> AnyElement {
    let ink = theme.text_dim;
    let track = div().absolute().bottom_0().left(px(Form::Control.corner().points())).right(px(Form::Control.corner().points())).h(px(THICK)).overflow_hidden();
    let lit = move |left: f32, width: f32| div().absolute().top_0().h_full().left(relative(left)).w(relative(width)).bg(ink);
    let track = if widgets::moves() && !widgets::step_mode() {
        let pace = Animation::new(CROSS).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::PULSE_FPS));
        track.child(div().size_full().with_animation("browser-loading-cross", pace, move |holder, done| {
            let (left, width) = span(done);
            holder.child(lit(left, width))
        }))
    } else {
        track.bg(ink.opacity(STEADY))
    };
    probe::named(track, || "browser-loading-bar".to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lit_part_comes_in_at_the_left_end_and_has_left_at_the_right_end() {
        let (left, width) = span(0.0);
        assert!(left + width <= 1e-6, "none of it is on the line at the start: {left} + {width}");
        let (left, _) = span(1.0);
        assert!(left >= 1.0 - 1e-6, "none of it is on the line at the end: {left}");
    }

    #[test]
    fn what_is_seen_of_the_lit_part_only_goes_one_way_and_all_of_it_is_on_the_line_in_the_middle_of_its_way() {
        // Off the line, at either end, its edges may go back for a moment (it widens faster than it moves, and narrows again as it leaves): nothing of that is seen.
        let seen = |at: f32| {
            let (left, width) = span(at);
            (left.max(0.0), (left + width).min(1.0))
        };
        let (mut tail, mut head) = seen(0.0);
        for step in 1..=100 {
            let at = step as f32 / 100.0;
            let (new_tail, new_head) = seen(at);
            assert!(new_tail >= tail - 1e-6, "its tail never goes back: {tail} then {new_tail} at step {step}");
            assert!(new_head >= head - 1e-6, "its head never goes back: {head} then {new_head} at step {step}");
            let width = span(at).1;
            assert!(width > 0.0 && width <= 1.0, "it has a width that fits the line: {width}");
            (tail, head) = (new_tail, new_head);
        }
        let (left, width) = span(0.5);
        assert!(left > 0.0 && left + width < 1.0, "half way it is wholly on the line: {left} + {width}");
    }

    #[test]
    fn a_crossing_asked_beyond_its_ends_stays_at_them() {
        assert_eq!(span(-3.0), span(0.0));
        assert_eq!(span(7.0), span(1.0));
    }
}
