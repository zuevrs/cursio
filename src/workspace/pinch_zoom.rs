//! The pinch that zooms a pane (`trackpad_gestures`, b3489, after Rex Beta's `Use trackpad gestures`): two fingers of a trackpad that spread over the window zoom the pane in front, as the zoom button of its
//! header does, and two that close put the zoomed pane back. The window hears every pinch event in the capture phase, as it hears the swipe (`sidebar_swipe.rs`), and stops none of them.
//!
//! A pinch is one gesture from the fingers' touch to their lift, and it asks ONCE: at the moment the fingers have gone a quarter of the way they began at, and what the same fingers do after that is
//! nothing, so a gesture that goes on and on is one zoom and not a flicker. Where it is not heard: with the switch off (`trackpad_gestures`, the one switch of every gesture: there is no ear then,
//! as there is none for the swipe), under the palette, the overview, a sheet or a menu (`something_is_over`), and in a tab of one pane, which has all of its room already and which a pinch leaves in
//! peace, without a word.

use super::*;
use gpui_kit::{AnyElement, PinchEvent, TouchPhase, canvas};
use std::cell::Cell;

/// How far the fingers of one gesture must have gone, in the unit of the system's pinch (the share of the distance that they began at: a quarter is 0.25), before it is a pinch. What two fingers
/// at rest on the glass do is far under it.
pub(super) const FAR: f32 = 0.25;

/// What a pinch asks of the pane in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// The fingers came apart: the pane is zoomed.
    Zoom,
    /// The fingers came together: the zoomed pane is put back.
    Back,
}

/// What the fingers of the gesture that is on have made so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pinch {
    /// How far the fingers have gone since they came down: more than 0 is apart, less is together.
    gone: f32,
    /// Whether the gesture has asked already, which it does once.
    asked: bool,
}

impl Pinch {
    /// One event of the gesture, `by` the share that the fingers went since the one before: what the gesture asks, the moment that it has gone far enough, and nothing for the rest of it.
    /// The fingers' touch begins a gesture afresh, their lift ends it, and a gesture that the system took is dropped as if it never was.
    pub(super) fn hear(&mut self, by: f32, phase: TouchPhase) -> Option<Way> {
        if matches!(phase, TouchPhase::Cancelled) {
            *self = Pinch::default();
            return None;
        }
        if matches!(phase, TouchPhase::Started) {
            *self = Pinch::default();
        }
        let way = if self.asked {
            None
        } else {
            self.gone += by;
            if self.gone >= FAR {
                Some(Way::Zoom)
            } else if self.gone <= -FAR {
                Some(Way::Back)
            } else {
                None
            }
        };
        self.asked |= way.is_some();
        if matches!(phase, TouchPhase::Ended) {
            *self = Pinch::default();
        }
        way
    }
}

thread_local! {
    /// The pinch that is on, for the windows of this thread: a window is one thread, so one for each app, and a gesture is the fingers of one hand over one window.
    static ON: Cell<Pinch> = const { Cell::new(Pinch { gone: 0.0, asked: false }) };
}

impl Workspace {
    /// The ear of the pinch for the frame that is drawn: a layer that paints nothing and puts up one listener, and no layer at all with the gestures off, so the switch off costs a window nothing.
    pub(super) fn pinch_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.config.trackpad_gestures {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
                        // Heard before anything below can stop it, and let through.
                        if phase.capture() {
                            let _ = this.update(cx, |workspace, cx| workspace.hear_pinch(event, window, cx));
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// One pinch event of the window: the gesture hears it, and the pane in front is zoomed or put back when the gesture asks.
    fn hear_pinch(&mut self, event: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        let asked = ON.with(|on| {
            let mut now = on.get();
            let asked = now.hear(event.delta, event.phase);
            on.set(now);
            asked
        });
        let Some(way) = asked else { return };
        if !self.config.trackpad_gestures || self.something_is_over() {
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else { return };
        let (front, zoomed) = (tab.focused, tab.zoomed);
        match way {
            Way::Zoom if self.zoom_state(front) == Some(false) => self.toggle_zoom(front, window, cx),
            Way::Back => {
                if let Some(id) = zoomed.filter(|id| self.zoom_state(*id) == Some(true)) {
                    self.toggle_zoom(id, window, cx);
                }
            }
            Way::Zoom => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The events of one gesture through the reader, and what each of them asked.
    fn run(pinch: &mut Pinch, steps: &[(f32, TouchPhase)]) -> Vec<Option<Way>> {
        steps.iter().map(|(by, phase)| pinch.hear(*by, *phase)).collect()
    }

    #[test]
    fn a_gesture_asks_once_at_a_quarter_of_the_way_and_the_rest_of_it_asks_nothing() {
        let mut pinch = Pinch::default();
        let asked = run(
            &mut pinch,
            &[(0.0, TouchPhase::Started), (0.1, TouchPhase::Moved), (0.1, TouchPhase::Moved), (0.1, TouchPhase::Moved), (0.3, TouchPhase::Moved), (-0.9, TouchPhase::Moved), (0.0, TouchPhase::Ended)],
        );
        assert_eq!(asked, [None, None, None, Some(Way::Zoom), None, None, None]);
    }

    #[test]
    fn fingers_that_close_ask_for_the_zoomed_pane_back() {
        let mut pinch = Pinch::default();
        let asked = run(&mut pinch, &[(0.0, TouchPhase::Started), (-0.2, TouchPhase::Moved), (-0.1, TouchPhase::Moved), (0.0, TouchPhase::Ended)]);
        assert_eq!(asked, [None, None, Some(Way::Back), None]);
    }

    #[test]
    fn a_tremor_asks_nothing_and_fingers_that_come_back_cancel_what_they_went() {
        let mut pinch = Pinch::default();
        let asked = run(
            &mut pinch,
            &[(0.0, TouchPhase::Started), (0.2, TouchPhase::Moved), (-0.3, TouchPhase::Moved), (0.15, TouchPhase::Moved), (-0.05, TouchPhase::Moved), (0.0, TouchPhase::Ended)],
        );
        assert_eq!(asked, [None; 6], "the sum of the gesture is what counts, not its largest step");
    }

    #[test]
    fn the_next_gesture_asks_again_and_one_that_the_system_took_leaves_nothing_behind() {
        let mut pinch = Pinch::default();
        assert_eq!(pinch.hear(0.3, TouchPhase::Started), Some(Way::Zoom), "the first event of a gesture counts: the system puts its share in it");
        assert_eq!(pinch.hear(0.3, TouchPhase::Moved), None);
        assert_eq!(pinch.hear(0.0, TouchPhase::Ended), None);
        assert_eq!(pinch.hear(-0.3, TouchPhase::Started), Some(Way::Back));
        // A half of a gesture that was cancelled does not add to the next one, nor does a gesture whose lift was never heard.
        let mut pinch = Pinch::default();
        assert_eq!(pinch.hear(0.2, TouchPhase::Started), None);
        assert_eq!(pinch.hear(0.2, TouchPhase::Cancelled), None);
        assert_eq!(pinch.hear(0.2, TouchPhase::Started), None, "the cancelled one was dropped");
        assert_eq!(pinch.hear(0.2, TouchPhase::Started), None, "and a touch begins afresh whatever came before it");
    }
}
