//! The wheel over the list of the vertical tabs, when the setting `tabs_wheel` is on (b1850, B3; off unless the file says on): the window's side of `crate::sidebar::wheel`, which counts
//! the tabs a scroll walks. The window hears every scroll event in the capture phase, as the swipe does (`sidebar_swipe.rs`), and takes the ones that go up or down over the list as
//! it stands in the layout: they walk the tabs, from the one in front, and do not scroll the list, whose own scrolling follows the tab in front where it goes (`reveal_front_row`).
//! Everything else is let through: a scroll over a pane, a scroll that goes sideways (the swipe's), a scroll with ⌘, ⌃ or ⌥ held, and every scroll while something stands over the
//! window (a menu, a sheet, the palette).

use super::*;
use crate::sidebar::swipe::Phase;
use crate::sidebar::wheel;
use gpui_kit::{AnyElement, ScrollDelta, ScrollEvent, TouchPhase, canvas};

impl Workspace {
    /// The ear of the wheel for the frame that is drawn: a layer that paints nothing and puts up one listener of the scroll, and no layer at all where there is nothing to hear (the
    /// setting is off, or the tabs are along the top), so the setting off costs a window nothing. It stands after the swipe's ear, so the swipe hears each event first.
    pub(super) fn wheel_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.config.tabs_wheel || !self.vertical() {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        if phase.capture() && this.update(cx, |workspace, cx| workspace.hear_wheel(event, window, cx)).unwrap_or(false) {
                            // The list below does not scroll under a wheel that walks the tabs.
                            cx.stop_propagation();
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

    /// One scroll event of the window; whether the wheel took it. It is taken when it is a plain scroll that goes more up or down than sideways, with the pointer over the list in the
    /// layout and nothing standing over the window; the tabs are walked by what `wheel::Wheel` counts.
    fn hear_wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let width = f32::from(crate::scale::viewport(window).width);
        let column = self.side_width(width);
        let x = crate::scale::design(f32::from(event.position.x));
        let over = match self.tabs_side() {
            TabsSide::Left => x < column,
            TabsSide::Right => x > width - column,
        };
        let keys = &event.modifiers;
        if !self.config.tabs_wheel || !self.vertical() || column <= 0.0 || !over || self.something_is_over() || keys.platform || keys.control || keys.alt {
            self.sidebar.wheel.forget();
            return false;
        }
        let ((dx, dy), precise) = match event.delta {
            ScrollDelta::Pixels(by) => ((f32::from(by.x), f32::from(by.y)), true),
            ScrollDelta::Lines(by) => ((by.x, by.y), false),
        };
        // A scroll that goes mostly sideways is the swipe's, and the list scrolls under it as it did.
        if dx.abs() > dy.abs() {
            return false;
        }
        let phase = match event.touch_phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            // The system took the gesture and it will not end: what was carried is dropped, and the list stays still for the event.
            TouchPhase::Cancelled => {
                self.sidebar.wheel.forget();
                return true;
            }
        };
        let dy = if precise { crate::scale::design(dy) } else { dy };
        let steps = self.sidebar.wheel.hear(dy, precise, phase);
        for _ in 0..steps.unsigned_abs() {
            if !self.walk_one_tab(steps.signum(), window, cx) {
                // The end of the list: what is left of the gesture is not carried to the first tab, and a turn back walks at once.
                self.sidebar.wheel.forget();
                break;
            }
        }
        true
    }

    /// The tab next to the one in front in the order the list draws them, one way or the other, and none past either end (`wheel::neighbour`: the keys come round, the wheel does
    /// not). With another computer open beside this one the rows of every computer are walked as the list draws them, as the keys walk them (`listed_stops`). Whether there was a tab to go to.
    fn walk_one_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(stops) = self.listed_stops(window, cx) {
            let Some(stop) = wheel::neighbour(&stops, crate::sidebar::Stop::Own(self.active), delta) else { return false };
            self.go_to_stop(stop, window, cx);
            return true;
        }
        let Some(order) = self.listed_tabs(window, cx) else { return false };
        let Some(ix) = wheel::neighbour(&order, self.active, delta) else { return false };
        self.select_tab_at(ix, window, cx);
        true
    }
}
