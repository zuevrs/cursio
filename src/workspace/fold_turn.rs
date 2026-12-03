//! The chevron at the end of a heading of the vertical list that folds (a computer's, a project's): a heading that folds or opens turns it through the quarter between right and down
//! (`TURN`), where it was swapped for the other picture at once. It is drawn by the heading only while the pointer is on it, so the turn is worked out each frame from what the heading
//! was the frame before, and not from the press: a heading that folded while the pointer was away does not turn when the pointer comes back to it.

use super::*;
use std::time::Duration;

/// How long the chevron takes to turn a quarter: a little more than the 100 ms of the chevron of a Thread's disclosure (`Tempo::TURN`), which it shares the curve with.
pub(super) const TURN: Duration = Duration::from_millis(180);

/// What a heading was when its chevron was last asked for: whether it was folded, which fold of it this is (the turn that is drawn is told from the one before by it), and when the
/// last change was seen.
#[derive(Clone, Copy)]
struct Seen {
    folded: bool,
    epoch: u32,
    at: Option<Instant>,
}

/// Whether a chevron that changed at `at` is still on its way at `now` (and motion is wanted): the turn is drawn for `TURN` after the change and not after.
fn turning(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.saturating_duration_since(at) < TURN)
}

/// How far from "right" a chevron is when `done` of its turn is gone: 0 is right and 1 is down, so a heading that opens goes from 0 to 1 and one that folds from 1 to 0.
fn way(folded: bool, done: f32) -> f32 {
    let along = widgets::Tempo::TURN.curve.at(done.clamp(0.0, 1.0));
    if folded { 1.0 - along } else { along }
}

/// The chevron of the heading kept by `key`, which is `folded` or open now: right when folded and down when open, turning between the two for `TURN` after it changed. It is asked for every
/// frame that the heading is drawn in, with or without the pointer on it, so that the change is seen when it is made. Its colour is that of the picture it replaces, and its size is the small picture's (`ICON_SMALL`) that both headings drew.
pub(super) fn chevron(key: (&'static str, usize), folded: bool, colour: Hsla, window: &mut Window, cx: &mut Context<Workspace>) -> gpui_kit::AnyElement {
    let kept = window.use_keyed_state(key, cx, move |_, _| Seen { folded, epoch: 0, at: None });
    let now = widgets::now();
    let mut seen = *kept.read(cx);
    if seen.folded != folded {
        seen = Seen { folded, epoch: seen.epoch.wrapping_add(1), at: Some(now) };
        kept.update(cx, |kept, _| *kept = seen);
    }
    let right = glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, colour);
    if !(widgets::moves() && turning(seen.at, now)) {
        return glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, colour).into_any_element();
    }
    widgets::eased(true, right, (ElementId::from(key), seen.epoch.to_string()), TURN, move |svg, done| {
        svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.25 * way(folded, done))))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chevron_turns_for_the_time_of_a_turn_after_it_changed_and_not_before_or_after() {
        let now = Instant::now();
        assert!(!turning(None, now), "a heading that never changed has nothing to turn");
        assert!(turning(Some(now), now), "it turns from the first frame");
        assert!(turning(Some(now), now + TURN - Duration::from_millis(1)));
        assert!(!turning(Some(now), now + TURN), "and has turned when the time is up: the picture of where it points takes over, which is where the turn ended");
    }

    #[test]
    fn a_heading_that_opens_turns_from_right_to_down_and_one_that_folds_from_down_to_right() {
        assert_eq!((way(false, 0.0), way(false, 1.0)), (0.0, 1.0), "opening: right, then down");
        assert_eq!((way(true, 0.0), way(true, 1.0)), (1.0, 0.0), "folding: down, then right");
        for done in [0.1_f32, 0.5, 0.9] {
            let (open, fold) = (way(false, done), way(true, done));
            assert!((open + fold - 1.0).abs() < 1e-6, "the two are mirrors of each other at {done}");
            assert!((0.0..=1.0).contains(&open));
        }
        assert_eq!(way(false, 7.0), 1.0, "past its end it stays at its end");
    }
}
