//! The widths that the strip holds after a tab was closed by its x with the mouse. The tabs of a strip that fills (or that is in cells) are all of one width, so the next tab slides into
//! the place of the one that closed and, if it keeps the width that one had, its x is under the pointer where the closed one's was: a row of tabs is closed by pressing in one place. A
//! strip that gave the freed room to the tabs that are left would move every x away from the pointer after each close. The room that the held widths do not fill is an empty gap after the
//! last tab. The hold ends when the pointer goes out of the strip's row, when a tab is added or another is picked than the one that was in front, when a tab goes by another way than the
//! x, or when the strip's room changes; then the tabs take the widths that the strip gives them, as it gives them to any change (`bar::render_bar`).
//!
//! Tabs that are as wide as their names are of different widths, and the next tab then slides into the place of the closed one with a width of its own, so its x would be somewhere else. There
//! the chip that stands in the place of the closed one is held at the width of the closed one (`Slid`) and the tabs after it keep their own: the x that is under the pointer is the next tab's,
//! and the next close is made in the same place, as long as the hold stands. A tab that is closed in the last place has no tab to slide in, and a pinned tab has a chip of its own in another row.

use super::*;

/// How much the room of the strip may differ from what it was when the hold was taken up, in points, before it is said to have changed.
const ROOM_SLACK: f32 = 1.0;

/// What is held: the width and what the strip was when it was taken up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Held {
    /// How wide each tab that is not pinned is drawn, in design points.
    pub width: f32,
    /// How many tabs there were once the close was done, which was in front (its id), and how much room the strip had (design points).
    pub tabs: usize,
    pub front: u64,
    pub room: f32,
}

impl Held {
    /// Whether the hold still stands: the same number of tabs as the close left, the same tab in front and the same room. A tab that was added or closed another way, another picked, a window
    /// made wider or narrower, each ends it.
    pub(super) fn stands(&self, tabs: usize, front: u64, room: f32) -> bool {
        self.tabs == tabs && self.front == front && (self.room - room).abs() <= ROOM_SLACK
    }
}

/// What is held while the tabs are as wide as their names: the place among the strip's chips that the closed tab stood in, how wide it was drawn, and what the strip was when it was taken up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slid {
    pub at: usize,
    pub width: f32,
    pub tabs: usize,
    pub front: u64,
    pub room: f32,
    /// The order of the tabs once the close was done (`order_of`): a tab that is moved ends the hold, for the place would then be another tab's.
    pub order: u64,
}

impl Slid {
    /// Whether the hold still stands: the same tabs in the same order, the same tab in front and the same room.
    pub(super) fn stands(&self, tabs: usize, front: u64, room: f32, order: u64) -> bool {
        self.tabs == tabs && self.front == front && self.order == order && (self.room - room).abs() <= ROOM_SLACK
    }
}

/// A number that is the same for the same tabs in the same order, pinned or not: a tab that is opened, closed, moved, pinned or let go of is another number.
pub(super) fn order_of(tabs: impl Iterator<Item = (u64, bool)>) -> u64 {
    tabs.fold(0xcbf2_9ce4_8422_2325_u64, |hash, (id, pinned)| (hash ^ id.wrapping_mul(2).wrapping_add(u64::from(pinned))).wrapping_mul(0x0100_0000_01b3))
}

/// What the window keeps of the hold, and what the strip drew last. The bar is drawn from `&self`, so what it reads and writes of this is in cells.
#[derive(Default)]
pub(super) struct Hold {
    held: Cell<Option<Held>>,
    /// The width of the place that a closed tab left while the tabs are as wide as their names.
    slid: Cell<Option<Slid>>,
    /// The width the tabs were drawn at in the last frame (none while they hug their names): what a close holds.
    shown: Cell<Option<f32>>,
    /// Where the free space after the tabs ended when it was last drawn, in the window's own points: the strip's row is from the strip's start to there, and the plus (`plus`) is in it too.
    pub right: Rc<Cell<f32>>,
    /// Where the plus stood when it was last drawn, from its left edge to its right, in the window's own points: the last button of the bar's right group (`strip_plus`) is in the strip's row, and the
    /// buttons of the group that stand before it are not.
    pub plus: Rc<Cell<Option<(f32, f32)>>>,
}

impl Hold {
    /// The width that the tabs are drawn at in this frame: the held one while the hold stands, and `natural`, what the strip gives them, otherwise (a hold that no longer stands is let go
    /// of here). What is drawn is kept, for the next close to hold.
    pub(super) fn width(&self, natural: Option<f32>, tabs: usize, front: u64, room: f32) -> Option<f32> {
        let held = self.held.get().filter(|held| held.stands(tabs, front, room));
        if held.is_none() {
            self.held.set(None);
        }
        let width = held.map(|held| held.width).or(natural);
        self.shown.set(width);
        width
    }

    /// A tab was closed by its x and `tabs` are left, `front` in front, in a strip of `room`: the width that the tabs were drawn at is held. Nothing is held where they hug their names (their
    /// widths are their own and a close does not change them). A hold that stands keeps the width it had through the closes that follow.
    pub(super) fn take_up(&self, tabs: usize, front: u64, room: f32) {
        if let Some(width) = self.shown.get() {
            self.held.set(Some(Held { width, tabs, front, room }));
        }
    }

    /// A tab was closed by its x while the tabs were as wide as their names: the chip that is in its place from now on is drawn as wide as it was (`slid`). Nothing is held where the tabs
    /// share one width (`take_up` holds that), or where the closed tab had no chip of its own drawn.
    pub(super) fn take_up_slid(&self, closed: Option<(usize, f32)>, tabs: usize, front: u64, room: f32, order: u64) {
        match closed {
            Some((at, width)) if self.shown.get().is_none() => self.slid.set(Some(Slid { at, width, tabs, front, room, order })),
            _ => self.slid.set(None),
        }
    }

    /// The place that is held and how wide the chip in it is drawn in this frame, while the hold stands; one that no longer stands is let go of here.
    pub(super) fn slid(&self, tabs: usize, front: u64, room: f32, order: u64) -> Option<(usize, f32)> {
        let slid = self.slid.get().filter(|slid| slid.stands(tabs, front, room, order));
        if slid.is_none() {
            self.slid.set(None);
        }
        slid.map(|slid| (slid.at, slid.width))
    }

    /// The hold is let go of. Whether there was one.
    pub(super) fn release(&self) -> bool {
        let slid = self.slid.take().is_some();
        self.held.take().is_some() || slid
    }

    /// The place that is held, if any.
    #[cfg(test)]
    pub(super) fn slid_now(&self) -> Option<Slid> {
        self.slid.get()
    }

    /// The width that is held now, if any.
    #[cfg(test)]
    pub(super) fn held(&self) -> Option<Held> {
        self.held.get()
    }
}

impl Workspace {
    /// The x of a tab of the strip was pressed: it closes the tab (or the chosen ones, `close_by_x`), and the tabs that are left keep their width until the pointer leaves the strip.
    pub(super) fn close_by_mouse(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.tabs.len();
        // Where the chip of the tab stands and how wide it is drawn, for the tab that slides into its place (`Slid`). A pinned tab has a chip of its own in another row.
        let closing = self.tabs.get(ix).filter(|tab| !tab.pinned).and_then(|_| self.chip_place(ix));
        self.close_by_x(ix, window, cx);
        if self.tabs.len() < before && !self.tabs.is_empty() {
            let front = self.tabs.get(self.active).map_or(0, |tab| tab.id);
            let room = self.strip_room();
            self.strip_hold.take_up(self.tabs.len(), front, room);
            // One tab went and nothing else did (the chosen ones go together, and the places after them are not the closed one's).
            self.strip_hold.take_up_slid(closing.filter(|_| before == self.tabs.len() + 1), self.tabs.len(), front, room, self.strip_order());
        }
    }

    /// The tabs of the window as `order_of` reads them.
    pub(super) fn strip_order(&self) -> u64 {
        order_of(self.tabs.iter().map(|tab| (tab.id, tab.pinned)))
    }

    /// Whether `at`, a point of the window, is in the row of the strip: from the strip's start to the end of the free space after its tabs, or on the plus that stands after it (the buttons between
    /// the two are not in it), and as high as the strip.
    pub(super) fn in_strip_row(&self, at: gpui_kit::Point<gpui_kit::Pixels>) -> bool {
        let strip = self.tab_scroll.bounds();
        let right = self.strip_hold.right.get().max(f32::from(strip.origin.x + strip.size.width));
        let on_plus = self.strip_hold.plus.get().is_some_and(|(from, to)| (from..=to).contains(&f32::from(at.x)));
        at.y >= strip.origin.y && at.y < strip.origin.y + strip.size.height && ((at.x >= strip.origin.x && f32::from(at.x) <= right) || on_plus)
    }

    /// The strip's hover changed. A pointer that has gone out of the row of the strip (not only out of the strip's own box: the plus and the free space are in the row) ends the hold, and the
    /// tabs settle.
    pub(super) fn strip_hovered(&mut self, hovered: bool, window: &Window, cx: &mut Context<Self>) {
        if !hovered && !self.in_strip_row(window.mouse_position()) && self.strip_hold.release() {
            cx.notify();
        }
    }
}
