//! What the wheel over the list of vertical tabs asks for while the setting `tabs_wheel` is on (b1850, B3): it walks the tabs, one for each notch of a wheel and one for each
//! `PER_TAB` points of a trackpad's travel, down the list when the content goes up (the way the list itself would scroll under it). Nothing here reads a clock, a window or
//! the system: an event is a number and a phase, the answer is a count of tabs, so each way it can go wrong is a test of numbers.

use super::swipe::Phase;

/// How far a trackpad's content travels for one tab, in points. A notch of a wheel is one tab, whatever it is in points.
pub const PER_TAB: f32 = 40.0;

/// The wheel's memory between two events: the travel that did not yet make a tab, and whether fingers are on the trackpad.
#[derive(Debug, Default)]
pub struct Wheel {
    carried: f32,
    fingers: bool,
}

impl Wheel {
    /// One scroll event of `dy` points (`precise`, a trackpad) or lines (a wheel), the content going down being positive: how many tabs it walks, forward (down the
    /// list) positive and back negative. A trackpad counts only between the fingers' coming down and their lifting: what the system's momentum sends after that is
    /// nobody's to walk the tabs with, and neither is a gesture that began before the pointer came to the list. A wheel has no fingers and counts each event.
    pub fn hear(&mut self, dy: f32, precise: bool, phase: Phase) -> isize {
        let travel = if precise {
            if phase == Phase::Started {
                self.fingers = true;
                self.carried = 0.0;
            }
            if !self.fingers {
                return 0;
            }
            dy
        } else {
            dy * PER_TAB
        };
        // The content going up is the list going down.
        self.carried -= travel;
        let steps = (self.carried / PER_TAB).trunc();
        self.carried -= steps * PER_TAB;
        if precise && phase == Phase::Ended {
            self.forget();
        }
        steps as isize
    }

    /// The gesture is let go: what was carried is dropped, and the next trackpad gesture is heard from the fingers' coming down.
    pub fn forget(&mut self) {
        *self = Wheel::default();
    }
}

/// The place `delta` steps from `from` in `order`, and none past either end: the wheel does not come round, as a long scroll that ran off the last tab would go on to the first.
/// With `from` not among them (the tab in front is left out of the list by the strip's scope) forward is the first and back the last, as the keys do.
pub fn neighbour<T: Copy + PartialEq>(order: &[T], from: T, delta: isize) -> Option<T> {
    let Some(at) = order.iter().position(|place| *place == from) else {
        return if delta < 0 { order.last().copied() } else { order.first().copied() };
    };
    let to = isize::try_from(at).ok()?.checked_add(delta)?;
    usize::try_from(to).ok().and_then(|to| order.get(to)).copied()
}
