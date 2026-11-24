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
    /// The tabs that are carried with it as one block (`block_of`), each with the place it had in the row when they were taken up, in that order: the carried tab is one of them,
    /// and the only one for a tab that is carried alone. None of them is in the row while the block is carried; the gap is as wide as they were together.
    pub block: Vec<(u64, usize)>,
    /// The places of the block whose chips have said how wide they were.
    pub measured: Vec<usize>,
    /// The place in the row of the chip that the pointer is over: a drop on it puts the tab there (`drop_tab_on`).
    pub target: usize,
    /// How many of the OTHER tabs stand before the carried one if it were let go now: the place of the gap among them. It is `target` as
    /// `tabs::block_at` makes it, for a pinned tab stays among the pinned and one that is not among the rest.
    pub at: usize,
    /// Where the gap was before its last change, which of the changes it was, and when it was: the tabs it passed slide from there.
    pub was: usize,
    pub changes: u32,
    pub since: Instant,
    /// The width of the carried chips, in design points, with the space of the row between them; 0 until the chips have said how wide they are.
    pub room: f32,
    /// The carry is over and the tab did not move: the gap goes back to where the tab was, then it is gone.
    pub closing: bool,
    /// Which carry this is (no two have the same), where the pointer was at its last move (in the window's points), when the strip was last scrolled by it, and whether the one timer of
    /// the carry runs (`keep_pulling`): what the scroll at the ends of the strip reads while the pointer rests there and says nothing.
    pub run: u64,
    pub pointer: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    pub pulled: Instant,
    pub timer: bool,
}

/// The number that the next carry is given.
static CARRIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// How many timers of a carry have been started (a window test counts them: one for a carry, however long it is and however much the pointer moves).
#[cfg(test)]
pub(super) static TIMERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How often the strip is scrolled while a tab is carried near one of its ends: the pointer rests there and says nothing, so a timer asks.
pub(super) const PULL_EVERY: std::time::Duration = std::time::Duration::from_millis(16);

/// What one beat of the timer of a carry found.
pub(super) enum Pull {
    /// The carry is over (or another is on): the timer ends.
    Over,
    /// The strip stands where it was, the pointer is not at an end of it, or the end is reached.
    Rest,
    /// The strip was scrolled under the pointer.
    Moved,
}

impl Gap {
    pub(super) fn new(carried: u64, pinned: bool, from: usize, now: Instant) -> Gap {
        let run = CARRIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Gap {
            carried,
            pinned,
            from,
            block: vec![(carried, from)],
            measured: Vec::new(),
            target: from,
            at: from,
            was: from,
            changes: 0,
            since: now,
            room: 0.0,
            closing: false,
            run,
            pointer: None,
            pulled: now,
            timer: false,
        }
    }

    /// The gap of a block: `block` are the tabs carried together with the places they had (the carried tab among them), and the gap begins where the carried one stood among the others.
    pub(super) fn carrying(mut self, block: Vec<(u64, usize)>) -> Gap {
        if block.iter().any(|(id, _)| *id == self.carried) {
            self.block = block;
            self.at = self.home();
            self.was = self.at;
        }
        self
    }

    /// Whether the tab `id` is one of those that are carried.
    pub(super) fn has(&self, id: u64) -> bool {
        self.block.iter().any(|(tab, _)| *tab == id)
    }

    /// Whether the chip at the place `ix` of the row is one that is carried.
    pub(super) fn carries_place(&self, ix: usize) -> bool {
        self.block.iter().any(|(_, at)| *at == ix)
    }

    /// Where the gap stands while the tabs are where they were: how many of the others are before the carried one.
    fn home(&self) -> usize {
        self.among_others(self.from)
    }

    /// The places the block had, in order.
    fn places(&self) -> Vec<usize> {
        self.block.iter().map(|(_, at)| *at).collect()
    }

    /// The carried chip at `ix` of the row says it was `width` design points wide: the gap is as wide as the chips were together, with `space` between them. Whether it was news.
    pub(super) fn measure(&mut self, ix: usize, width: f32, space: f32) -> bool {
        if !self.carries_place(ix) || self.measured.contains(&ix) {
            return false;
        }
        self.room += width + if self.measured.is_empty() { 0.0 } else { space };
        self.measured.push(ix);
        true
    }

    /// The pointer is over the chip at `target` in the row, `flags` saying which tabs are pinned. Whether the gap moved. A tab carried forward stands after the chip it is let go on,
    /// and one carried back before it, as a tab does alone; a block counts the others the same way (`tabs::block_at`).
    pub(super) fn aim(&mut self, target: usize, flags: &[bool], now: Instant) -> bool {
        let at = tabs::block_at(flags, &self.places(), target + usize::from(target > self.from));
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
        let home = self.home();
        if self.at == home {
            return false;
        }
        self.was = self.at;
        self.at = home;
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

    /// The place among the other tabs of the chip at `ix` in the row (the carried tabs are not among them).
    pub(super) fn among_others(&self, ix: usize) -> usize {
        ix - self.block.iter().filter(|(_, at)| *at < ix).count()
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
    /// The pointer moved while a tab is carried and the chip at `ix` of the strip heard it (`event`: the move, the chip's box and the tab carried). Every chip hears every move of a drag,
    /// so the one that holds the pointer says where the gap goes, and the carried chip says how wide the gap is; the pointer's place is kept for the timer that scrolls the strip at its ends.
    pub(super) fn strip_over(&mut self, event: &gpui_kit::DragMoveEvent<DraggedTab>, ix: usize, window: &Window, cx: &mut Context<Self>) {
        let inside = event.bounds.contains(&event.event.position);
        self.aim_gap(event.drag(cx).id, ix, inside, f32::from(event.bounds.size.width), cx);
        self.follow_pointer(event.event.position, window, cx);
    }

    /// The pointer is over the free end of the strip or over the plus with the tab carried (`event` as in `strip_over`): the gap goes to the end.
    pub(super) fn strip_over_end(&mut self, event: &gpui_kit::DragMoveEvent<DraggedTab>, window: &Window, cx: &mut Context<Self>) {
        if event.bounds.contains(&event.event.position) {
            let last = self.tabs.len().saturating_sub(1);
            self.aim_gap(event.drag(cx).id, last, true, 0.0, cx);
        }
        self.follow_pointer(event.event.position, window, cx);
    }

    /// The tab `carried` is carried and the chip at `ix` of the strip (`width` real points wide) heard the pointer; `inside` says whether the pointer is in that chip.
    fn aim_gap(&mut self, carried: u64, ix: usize, inside: bool, width: f32, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == carried) else { return };
        let now = widgets::now();
        let pinned = self.tabs[from].pinned;
        let fresh = !self.tab_gap.as_ref().is_some_and(|gap| gap.carried == carried && !gap.closing);
        if fresh {
            // The chosen tabs go with it as one block (`block_of`): their chips leave the row too, and the gap is as wide as they were together.
            let block: Vec<(u64, usize)> =
                self.block_of(carried).into_iter().filter_map(|id| self.tabs.iter().position(|tab| tab.id == id).map(|at| (id, at))).collect();
            self.tab_gap = Some(Gap::new(carried, pinned, from, now).carrying(block));
            cx.notify();
        }
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let Some(gap) = self.tab_gap.as_mut() else { return };
        if gap.measure(ix, crate::scale::design(width), tabs::GAP) {
            cx.notify();
        }
        if inside && gap.aim(ix.min(self.tabs.len().saturating_sub(1)), &flags, now) {
            cx.notify();
        }
    }

    /// The pointer of a carry is at `position` (in the window's points): the timer reads it, and the carry has its timer from its first move (one timer for a carry, none where motion is
    /// not wanted: a scripted run has no timer in the background, as the history of a terminal has none while a selection is dragged).
    fn follow_pointer(&mut self, position: gpui_kit::Point<gpui_kit::Pixels>, window: &Window, cx: &mut Context<Self>) {
        let Some(gap) = self.tab_gap.as_mut().filter(|gap| !gap.closing) else { return };
        gap.pointer = Some(position);
        if gap.timer || !widgets::moves() {
            return;
        }
        gap.timer = true;
        gap.pulled = widgets::now();
        let run = gap.run;
        self.keep_pulling(run, window, cx);
    }

    /// The one timer of a carry: it beats every `PULL_EVERY` while the tab is carried and scrolls the strip where the pointer is in the last of its end (`pull_strip`). What the strip
    /// has moved under the pointer is told to the chips at the next beat, as a move of the pointer is, so the gap goes to the chip that is under it now. It is told from where the pointer is
    /// at that beat, and not from where it was when the strip moved: a hand that went on has the last word.
    fn keep_pulling(&mut self, run: u64, window: &Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        TIMERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        cx.spawn_in(window, async move |this, cx| {
            let mut moved = false;
            loop {
                cx.background_executor().timer(PULL_EVERY).await;
                if std::mem::take(&mut moved) {
                    let position = this.read_with(cx, |this, _| this.tab_gap.as_ref().filter(|gap| gap.run == run).and_then(|gap| gap.pointer)).ok().flatten();
                    if let Some(position) = position {
                        let _ = cx.update(|window, cx| {
                            if cx.has_active_drag() {
                                let event = gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: window.modifiers() };
                                window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
                            }
                        });
                    }
                }
                match this.update(cx, |this, cx| this.pull_strip(run, cx)) {
                    Ok(Pull::Moved) => moved = true,
                    Ok(Pull::Rest) => {}
                    Ok(Pull::Over) | Err(_) => break,
                }
            }
            let _ = this.update(cx, |this, _| {
                if let Some(gap) = this.tab_gap.as_mut().filter(|gap| gap.run == run) {
                    gap.timer = false;
                }
            });
        })
        .detach();
    }

    /// One beat of the timer of the carry `run`: the strip is scrolled by what the pointer asks (`tabs::edge_pull`: none outside the zone at either end, up to `tabs::EDGE_SPEED` at the
    /// end) for the time since the last beat on the motion clock, and not past either end of it. A pointer that is not in the strip's row asks nothing.
    pub(super) fn pull_strip(&mut self, run: u64, cx: &mut Context<Self>) -> Pull {
        let now = widgets::now();
        if !cx.has_active_drag() {
            return Pull::Over;
        }
        let Some(gap) = self.tab_gap.as_mut().filter(|gap| gap.run == run && !gap.closing) else { return Pull::Over };
        let seconds = now.saturating_duration_since(gap.pulled).as_secs_f32();
        gap.pulled = now;
        let Some(pointer) = gap.pointer else { return Pull::Rest };
        let strip = self.tab_scroll.bounds();
        if pointer.y < strip.origin.y || pointer.y > strip.origin.y + strip.size.height {
            return Pull::Rest;
        }
        let design = |real: gpui_kit::Pixels| crate::scale::design(f32::from(real));
        let speed = tabs::edge_pull(design(pointer.x), design(strip.origin.x), design(strip.origin.x + strip.size.width));
        let offset = self.tab_scroll.offset();
        let (from, most) = (-f32::from(offset.x), f32::from(self.tab_scroll.max_offset().x));
        let to = tabs::pulled_offset(from, speed * crate::scale::factor(), seconds, most);
        if speed == 0.0 || to == from {
            return Pull::Rest;
        }
        self.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(-to), offset.y));
        cx.notify();
        Pull::Moved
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
        let moved = gap.block.iter().any(|(id, at)| self.tabs.iter().position(|tab| tab.id == *id) != Some(*at));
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
