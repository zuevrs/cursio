//! A pane carried onto a tab and held there opens that tab (b3321; Rex Beta does the same: the tab a pane rests on comes in front, and the pane
//! is let go on the panes of that tab, into their split). The tab is lit at once, as it always was (`tab_drop::lit_for_carried`); after a third of a
//! second of rest it blinks twice, and a third of a second after that, if the pane is still on it, it is the tab in front. The pane going off the
//! tab, or being let go, ends the wait before it opens anything; the tab in front and the tab the pane is in are not opened (there is nothing to
//! open, or nothing to be moved). Where motion is not wanted the blink is left out and the tab opens at the same time. The chips of the strip and
//! the rows of the list both say where the pointer is (`spring_over`) and both draw the blink (`spring_layer`).

use super::*;
use crate::design::motion::Curve;
use crate::theme::Appearance;
use std::time::{Duration, Instant};

/// How long a carried pane rests on a tab before the tab blinks: the time to the opening less the time of the blink.
pub(super) const REST: Duration = Duration::from_millis(330);

/// How long the blink takes, and so how long after it begins the tab opens.
pub(super) const BLINK: Duration = Duration::from_millis(320);

/// How much of the ink the blink lays on a tab at its strongest: white on a look of the dark family, black on one of the light family.
const ON_DARK: f32 = 0.07;
const ON_LIGHT: f32 = 0.05;

/// How much of its tint a tab wears when `done` (0 to 1) of the blink has gone: clear, tint, clear, tint, clear, each stretch a quarter of the
/// time and eased in and out.
pub(super) fn blink(done: f32) -> f32 {
    let along = done.clamp(0.0, 1.0) * 4.0;
    let leg = (along.floor() as u32).min(3);
    let eased = Curve::EASE_IN_OUT.at(along - leg as f32);
    if leg.is_multiple_of(2) { eased } else { 1.0 - eased }
}

/// What the pane that is carried is doing to the tabs it passes over. In memory only.
#[derive(Default)]
pub(super) struct Spring {
    /// The tab the pane has come to rest on, and when its blink began once it has.
    on: Option<(u64, Option<Instant>)>,
    /// The wait: the blink and then the opening, two timers set together. Letting the task go ends what it would still do.
    wait: Option<Task<()>>,
}

impl Spring {
    fn is_on(&self, tab: u64) -> bool {
        self.on.is_some_and(|(on, _)| on == tab)
    }

    /// How much of its tint the tab wears at `now`; none while it does not blink.
    pub(super) fn tint(&self, tab: u64, now: Instant) -> Option<f32> {
        let (_, began) = self.on.filter(|(on, _)| *on == tab)?;
        Some(blink(now.saturating_duration_since(began?).as_secs_f32() / BLINK.as_secs_f32()))
    }

    pub(super) fn blinking(&self) -> bool {
        self.on.is_some_and(|(_, began)| began.is_some())
    }

    /// Ends the wait, if there is one; true when there was.
    pub(super) fn stop(&mut self) -> bool {
        self.wait = None;
        self.on.take().is_some()
    }
}

impl Workspace {
    /// A pane is carried, and the pointer is over the tab `tab` (`inside`) or is not: a tab that it has come to starts waiting, a tab that it has
    /// gone off stops. Every chip and row hears every move of the pointer, so a tab that is not the one waited on ignores a pointer that is not on it.
    pub(super) fn spring_over(&mut self, tab: u64, inside: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !inside {
            if self.spring.is_on(tab) {
                self.spring.stop();
                cx.notify();
            }
            return;
        }
        if self.spring.is_on(tab) {
            return;
        }
        // The tab in front is open, and the tab the pane is in would be given nothing by a drop: neither is waited on.
        let worth = self.tabs.iter().position(|candidate| candidate.id == tab).is_some_and(|ix| ix != self.active && self.pane_would_join(ix));
        if !worth {
            return;
        }
        self.spring.stop();
        self.spring.on = Some((tab, None));
        let executor = cx.background_executor().clone();
        let (rested, opened) = (executor.timer(REST), executor.timer(REST + BLINK));
        self.spring.wait = Some(cx.spawn_in(window, async move |this, cx| {
            rested.await;
            if this.update_in(cx, |this, _, cx| this.spring_begin(tab, cx)).is_err() {
                return;
            }
            opened.await;
            let _ = this.update_in(cx, |this, window, cx| this.spring_open(tab, window, cx));
        }));
    }

    /// The rest is over: the tab blinks, if the pane is still on it.
    fn spring_begin(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.carrying.is_none() {
            self.spring.stop();
        } else if let Some((on, began)) = self.spring.on.as_mut()
            && *on == tab
        {
            *began = Some(widgets::now());
        }
        cx.notify();
    }

    /// The blink is over: the tab is the one in front, if the pane is still on it.
    fn spring_open(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.spring.is_on(tab) && self.carrying.is_some();
        self.spring.stop();
        match self.tabs.iter().position(|candidate| candidate.id == tab).filter(|_| held) {
            Some(ix) => self.select_tab_at(ix, window, cx),
            None => cx.notify(),
        }
    }

    /// The blink over the chip or the row of the tab `tab` while its turn is on (named `name` for a script); `corner` is the corner of what it lies on.
    pub(super) fn spring_layer(&self, tab: u64, name: String, corner: crate::design::Corner) -> Option<gpui_kit::AnyElement> {
        if !widgets::moves() {
            return None;
        }
        let share = self.spring.tint(tab, widgets::now())?;
        let ink = if self.theme.appearance == Appearance::Dark {
            gpui_kit::hsla(0.0, 0.0, 1.0, ON_DARK * share)
        } else {
            gpui_kit::hsla(0.0, 0.0, 0.0, ON_LIGHT * share)
        };
        Some(probe::named(div().absolute().top_0().left_0().size_full().rounded_by(corner).bg(ink), move || name.clone()).into_any_element())
    }

    /// Asks for the next frame while a blink goes on (a window that draws only when something changes would stop in the middle of it).
    pub(super) fn keep_springing(&self, window: &mut Window) {
        if self.spring.blinking() && widgets::moves() {
            window.request_animation_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blink_is_clear_then_tint_twice_and_the_rest_and_the_blink_come_to_the_time_that_the_opening_waits() {
        for clear in [0.0, 0.5, 1.0] {
            assert!(blink(clear) < 0.001, "clear at {clear}: {}", blink(clear));
        }
        for tinted in [0.25, 0.75] {
            assert!(blink(tinted) > 0.999, "tinted at {tinted}: {}", blink(tinted));
        }
        let part = blink(0.125);
        assert!(part > 0.2 && part < 0.8, "part way between clear and tint: {part}");
        assert_eq!(REST + BLINK, Duration::from_millis(650));
    }
}
