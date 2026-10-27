//! The gap that the strip opens for a tab that is carried (`t2`, Tern's `.tb-tabs.dragging`: the tabs that stand between where the tab was and
//! where it would land slide out of its way). The tab itself leaves the row while it is carried (what follows the pointer is its ghost), a
//! gap of its width stands where a drop would put it, and when that place changes the tabs that the gap passed slide into their new places
//! over `glide::STRIP_GAP` (.32 s, ease-out). The picture is the result: the row with the gap in it is the row that the drop makes
//! (`tabs::clamp_move` decides the place, as `move_tab` does, so a tab never shows a gap among the other kind of tab).
//!
//! The vertical list keeps its line between two rows (`tab_hook`): a line says where a row lands there and the rows do not move.

use super::glide::{OUT, STRIP_GAP};
use super::*;

/// The state of the gap while a tab is carried over the strip, and for the .32 s after, when it closes where nothing was moved.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Gap {
    /// The tab that is carried (its id), whether it is pinned, and where in the row it stood when it was taken up.
    pub carried: u64,
    pub pinned: bool,
    pub from: usize,
    /// The place in the row of the chip that the pointer is over: a drop on it puts the tab there (`drop_tab_on`).
    pub target: usize,
    /// How many of the OTHER tabs stand before the carried one if it were let go now: the place of the gap among them. It is `target` as
    /// `tabs::clamp_move` makes it, for a pinned tab stays among the pinned and one that is not among the rest.
    pub at: usize,
    /// Where the gap was before its last change, which of the changes it was, and when it was: the tabs it passed slide from there.
    pub was: usize,
    pub changes: u32,
    pub since: Instant,
    /// The width of the carried chip, in design points; 0 until the chip has said how wide it is.
    pub room: f32,
    /// The carry is over and the tab did not move: the gap goes back to where the tab was, then it is gone.
    pub closing: bool,
}

impl Gap {
    pub(super) fn new(carried: u64, pinned: bool, from: usize, now: Instant) -> Gap {
        Gap { carried, pinned, from, target: from, at: from, was: from, changes: 0, since: now, room: 0.0, closing: false }
    }

    /// The pointer is over the chip at `target` in the row, `flags` saying which tabs are pinned. Whether the gap moved.
    pub(super) fn aim(&mut self, target: usize, flags: &[bool], now: Instant) -> bool {
        let at = tabs::clamp_move(flags, self.from, target);
        self.target = target;
        if at == self.at {
            return false;
        }
        self.was = self.at;
        self.at = at;
        self.changes += 1;
        self.since = now;
        true
    }

    /// The carry is over and the tab stands where it did: the gap goes back to its place. Whether there is anything to glide (a gap that
    /// never left it has none).
    pub(super) fn close(&mut self, now: Instant) -> bool {
        if self.at == self.from {
            return false;
        }
        self.was = self.at;
        self.at = self.from;
        self.target = self.from;
        self.changes += 1;
        self.since = now;
        self.closing = true;
        true
    }

    /// Whether the tabs are still on their way at `now`.
    pub(super) fn sliding(&self, now: Instant) -> bool {
        self.changes > 0 && now.saturating_duration_since(self.since) < STRIP_GAP.time
    }

    /// The place among the other tabs of the chip at `ix` in the row (the carried tab is not one of them).
    pub(super) fn among_others(&self, ix: usize) -> usize {
        ix - usize::from(ix > self.from)
    }

    /// How far the chip at `ix` in the row stands from the place it is going to when the gap has just passed it, in design points: the width of
    /// the gap and one space of the row, to the right of its place when the gap went right past it, to the left when it went left. 0 for the
    /// tabs the gap did not pass.
    pub(super) fn offset(&self, ix: usize, space: f32) -> f32 {
        let step = self.room + space;
        let other = self.among_others(ix);
        if self.at > self.was && (self.was..self.at).contains(&other) {
            step
        } else if self.at < self.was && (self.at..self.was).contains(&other) {
            -step
        } else {
            0.0
        }
    }

    /// How much of the way the tabs have gone at `now`: 0 as the gap passes them and 1 at the end of `STRIP_GAP`. The strip's slide itself is
    /// eased by the element that draws it; a test reads the same number here.
    #[cfg(test)]
    pub(super) fn along(&self, now: Instant) -> f32 {
        super::glide::along(STRIP_GAP, now.saturating_duration_since(self.since))
    }
}

impl Workspace {
    /// The pointer moved while the tab `carried` is carried and the chip at `ix` of the strip (`width` real points wide) heard it; `inside` says
    /// whether the pointer is in that chip. Every chip hears every move of a drag, so the one that holds the pointer says where the gap goes,
    /// and the carried chip says how wide the gap is.
    pub(super) fn strip_over(&mut self, carried: u64, ix: usize, inside: bool, width: f32, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == carried) else { return };
        let now = widgets::now();
        let pinned = self.tabs[from].pinned;
        let fresh = !self.tab_gap.as_ref().is_some_and(|gap| gap.carried == carried && !gap.closing);
        if fresh {
            self.tab_gap = Some(Gap::new(carried, pinned, from, now));
            cx.notify();
        }
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let Some(gap) = self.tab_gap.as_mut() else { return };
        if ix == from && gap.room == 0.0 {
            gap.room = crate::scale::design(width);
            cx.notify();
        }
        if inside && gap.aim(ix.min(self.tabs.len().saturating_sub(1)), &flags, now) {
            cx.notify();
        }
    }

    /// The pointer is over the free end of the strip or over the plus with the tab `carried`: the gap goes to the end.
    pub(super) fn strip_over_end(&mut self, carried: u64, inside: bool, cx: &mut Context<Self>) {
        if inside {
            let last = self.tabs.len().saturating_sub(1);
            self.strip_over(carried, last, true, 0.0, cx);
        }
    }

    /// The window drew a frame with no tab carried any longer: the gap is gone, or goes back where the tab was if the drop moved nothing.
    pub(super) fn end_tab_gap(&mut self) {
        let now = widgets::now();
        let Some(gap) = self.tab_gap.as_mut() else { return };
        if gap.closing {
            if !gap.sliding(now) || !widgets::moves() {
                self.tab_gap = None;
            }
            return;
        }
        let moved = self.tabs.iter().position(|tab| tab.id == gap.carried) != Some(gap.from);
        if moved || !widgets::moves() || !gap.close(now) {
            self.tab_gap = None;
        }
    }

    /// Whether a tab is carried over the strip now (a gap is open and not closing): Escape lets it go.
    pub(super) fn carries_tab(&self) -> bool {
        self.tab_gap.as_ref().is_some_and(|gap| !gap.closing) || self.sidebar.carry.is_some()
    }

    /// The row's spacer: an empty place of the carried tab's width where a drop would put it, which takes the drop itself (the pointer is over
    /// it when the gap has just moved under it).
    pub(super) fn gap_spacer(&self, gap: &Gap, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let target = gap.target;
        probe::named(
            div()
                .id("tab-gap")
                .flex_none()
                .h_full()
                .w(px(gap.room))
                .on_drop(cx.listener(move |this, dropped: &DraggedTab, _, cx| {
                    cx.stop_propagation();
                    this.drop_tab_on(dropped.id, target, cx);
                })),
            || "tab-gap".to_string(),
        )
        .into_any_element()
    }
}

/// The wrapper that a chip is given while it slides: relative, so that it moves and its neighbours do not, from `offset` points to none.
pub(super) fn slides<E: gpui_kit::IntoElement + gpui_kit::Styled + 'static>(chip: E, offset: f32, id: (&'static str, u64)) -> gpui_kit::AnyElement {
    widgets::eased(true, chip, id, STRIP_GAP.time, move |chip, t| chip.relative().left(px(offset * (1.0 - OUT.at(t)))))
}
