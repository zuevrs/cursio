//! A tab whose agent needs a look hops once (`tab_bounce`, `build117` t7).
//!
//! The one key the owner's list names is `tab_bounce`; what it does is a guess that the report lists as a draft: when an agent in a tab that is NOT in
//! front ends its turn or asks, the icon of that tab rises 3 points and settles over 0.3 s, once. It is for the person who works in one tab and
//! wants a tab behind to say, with a movement and no sound, that it has something; the dots and the ring that say it for good are not changed.
//!
//! What it never does: hop where motion is not wanted (`widgets::moves()`), hop in a window the person is not in (the tab will be marked when they
//! come back, and a movement nobody sees is only frames), hop the tab in front (they are looking at it), hop one tab twice within `QUIET_FOR`
//! (an agent that asks again and again must not make the row twitch), or ask for a frame when nothing is hopping. A tab that closes while it hops is
//! gone with its hop. The state is in memory, never saved. The arc as a number is `rise`; the window's part is `bounce_tab` (when a hop begins) and
//! the strip's and the list's tile (which lifts by `lift` and asks for frames while `busy`).

use super::*;
use std::collections::HashMap;

/// How long a hop takes, how high the icon rises at the top of it, and how long a tab is let alone after a hop.
pub(super) const HOP: Duration = Duration::from_millis(300);
pub(super) const RISE: f32 = 3.0;
pub(super) const QUIET_FOR: Duration = Duration::from_secs(10);

/// How high the icon is, `since` the hop began: 0 before, a rise to `RISE` at the middle of `HOP` and back to 0 at its end (a parabola, so that it is
/// slow at the top and quick at the ends, as a thing thrown up is), and 0 after.
pub(super) fn rise(since: Duration) -> f32 {
    if since >= HOP {
        return 0.0;
    }
    let part = since.as_secs_f32() / HOP.as_secs_f32();
    4.0 * RISE * part * (1.0 - part)
}

/// The hops that are going and when each tab last hopped: in memory, by the number a tab has for good (`Tab::id`), not by its place.
#[derive(Default)]
pub(super) struct Bounces {
    /// The tabs that are hopping and when each began, by the motion clock.
    hops: Vec<(u64, Duration)>,
    /// When each tab that hopped lately began its last hop.
    last: HashMap<u64, Duration>,
}

impl Bounces {
    /// A hop of tab `tab` begins at `now`, unless it hopped within `QUIET_FOR`. Whether it did begin.
    pub(super) fn begin(&mut self, tab: u64, now: Duration) -> bool {
        if self.last.get(&tab).is_some_and(|before| now >= *before && now - *before < QUIET_FOR) {
            return false;
        }
        // What is over is forgotten, so the lists are as long as the tabs that hopped lately and no longer.
        self.hops.retain(|(_, began)| now < *began || now - *began < HOP);
        self.last.retain(|_, began| now < *began || now - *began < QUIET_FOR);
        self.hops.push((tab, now));
        self.last.insert(tab, now);
        true
    }

    /// How high the icon of tab `tab` is at `now`.
    pub(super) fn lift(&self, tab: u64, now: Duration) -> f32 {
        self.hops.iter().filter(|(hopping, _)| *hopping == tab).map(|(_, began)| rise(now.saturating_sub(*began))).fold(0.0, f32::max)
    }

    /// Whether any hop is still going at `now`: only then the window asks for frames.
    pub(super) fn busy(&self, now: Duration) -> bool {
        self.hops.iter().any(|(_, began)| now >= *began && now - *began < HOP)
    }

    /// Everything is forgotten (the switch was turned off).
    pub(super) fn clear(&mut self) {
        self.hops.clear();
        self.last.clear();
    }
}

impl Workspace {
    /// An agent in pane `id` asked, or ended its turn (`attend` is told so): if the switch is on, the window is the one the person is in, motion is
    /// wanted and the pane's tab is not the one in front, that tab's icon hops once.
    pub(super) fn bounce_tab(&mut self, id: PaneId, kind: notify::Kind, window: &Window, cx: &mut Context<Self>) {
        if !self.config.tab_bounce || !matches!(kind, notify::Kind::Waiting | notify::Kind::Finished) {
            return;
        }
        if !widgets::moves() || !notify::window_active(window) {
            return;
        }
        // Only an agent: a program that ended in a shell is not a turn, and the dots say it anyway. An agent that says how it is has a status; one
        // that does not is known by its program (the same two ways `look_for_quiet` knows an agent).
        let is_agent = self.panes.get(&id).is_some_and(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.status.is_some() || (kind == notify::Kind::Waiting && terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
        });
        if !is_agent {
            return;
        }
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else { return };
        if ix == self.active {
            return;
        }
        if self.sidebar.bounces.begin(self.tabs[ix].id, widgets::clock_elapsed()) {
            cx.notify();
        }
    }

    /// How high the icon of tab `tab` is in this frame, and the frame that comes after is asked for while any hop goes on.
    pub(super) fn tab_lift(&self, tab: u64) -> f32 {
        if !self.config.tab_bounce {
            return 0.0;
        }
        self.sidebar.bounces.lift(tab, widgets::clock_elapsed())
    }

    /// Asks for the next frame while a hop goes on (a window that draws only when something changes would stop in the middle of it).
    pub(super) fn keep_hopping(&self, window: &mut Window) {
        if self.config.tab_bounce && self.sidebar.bounces.busy(widgets::clock_elapsed()) {
            window.request_animation_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_icon_rises_three_points_at_the_middle_of_the_hop_and_is_down_before_and_after() {
        assert_eq!(rise(ms(0)), 0.0);
        assert!((rise(ms(150)) - RISE).abs() < 1e-5, "the top of the hop is {RISE}: {}", rise(ms(150)));
        assert_eq!(rise(ms(300)), 0.0, "settled at the end");
        assert_eq!(rise(ms(301)), 0.0);
        assert_eq!(rise(Duration::from_secs(60)), 0.0);
        for at in 0..300 {
            let up = rise(ms(at));
            assert!((0.0..=RISE + 1e-5).contains(&up), "{up} at {at} ms is outside the hop");
        }
        assert!(rise(ms(75)) < rise(ms(150)) && rise(ms(225)) < rise(ms(150)), "it rises, then falls");
        assert!((rise(ms(100)) - rise(ms(200))).abs() < 1e-5, "and the fall is the rise turned round");
    }

    #[test]
    fn a_tab_hops_once_and_is_let_alone_for_ten_seconds_by_the_tab_and_not_by_the_row() {
        let mut bounces = Bounces::default();
        assert!(bounces.begin(1, ms(0)));
        assert!(!bounces.begin(1, ms(100)), "while it hops");
        assert!(!bounces.begin(1, ms(9_999)), "and until ten seconds are over");
        assert!(bounces.begin(2, ms(100)), "another tab is not held back by the first");
        assert!(bounces.begin(1, ms(10_000)), "ten seconds later it may hop again");
        assert!(!bounces.begin(1, ms(10_100)));
    }

    #[test]
    fn the_hop_is_the_tabs_own_and_the_frames_are_asked_for_only_while_one_goes_on() {
        let mut bounces = Bounces::default();
        assert!(!bounces.busy(ms(0)), "nothing hops to begin with");
        bounces.begin(7, ms(1_000));
        assert!(bounces.busy(ms(1_000)) && bounces.busy(ms(1_299)));
        assert!(!bounces.busy(ms(1_300)), "no frame is asked for once it is over");
        assert!(bounces.lift(7, ms(1_150)) > 2.9);
        assert_eq!(bounces.lift(8, ms(1_150)), 0.0, "a tab that did not hop does not rise");
        assert_eq!(bounces.lift(7, ms(1_300)), 0.0);
        assert_eq!(bounces.lift(7, ms(500)), 0.0, "a clock that reads before the hop began lifts nothing");
    }

    #[test]
    fn ten_tabs_that_finish_at_once_all_hop_and_what_is_over_is_forgotten() {
        let mut bounces = Bounces::default();
        for tab in 0..10 {
            assert!(bounces.begin(tab, ms(5_000)), "tab {tab}");
        }
        assert!((0..10).all(|tab| bounces.lift(tab, ms(5_150)) > 2.9));
        assert_eq!((bounces.hops.len(), bounces.last.len()), (10, 10));
        // Eleven seconds on one more begins: the lists are as long as the hops of lately.
        assert!(bounces.begin(99, ms(16_000)));
        assert_eq!((bounces.hops.len(), bounces.last.len()), (1, 1), "the old ones are forgotten, not kept for good");
        bounces.clear();
        assert!(!bounces.busy(ms(16_000)) && bounces.begin(99, ms(16_001)), "cleared, a tab may hop at once");
    }
}
