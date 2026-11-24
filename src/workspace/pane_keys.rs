//! Two pairs of keys for the panes of the tab in front (`t1`, as a multiplexer has them; Tern's arrows): `⌃⌘` and an arrow moves a divider
//! of the pane that has the keyboard one step (`layout::RESIZE_SHARE` of the room of its split) the way of the arrow, and `⌥⇧⌘` and an arrow moves the PANE itself
//! against the pane that lies that way (`layout::rearrange`, the one rule that carrying a head and the menu's Move use), keeping the keyboard
//! in it. Where the pane has no neighbour that way, nothing happens: no tab changes, nothing is said. The split buttons of the bar and ⌘D
//! are `bar.rs` and `actions.rs`; this file is only the arrows.

use super::*;
use crate::layout::{Place, Side};

impl Workspace {
    /// `⌃⌘` and an arrow: the divider that lies along the edge of the pane that has the keyboard, on the side the arrow points to, goes one
    /// step that way; a pane with no neighbour on that side (it has the window's edge there) moves the divider of its opposite edge the
    /// way of the arrow, which makes it smaller. The ratio is kept so that neither side is under the least (`layout::ratio_for`), and a
    /// divider that is at its limit stays. The arrangement is read from the last frame (`self.layout`), which is what the person saw.
    pub(super) fn resize_by_key(&mut self, toward: Direction, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some((divider, to_second)) = layout::resize_divider(&self.layout, tab.focused, toward) else { return };
        let middle = match divider.axis {
            Axis::Columns => divider.rect.x + divider.rect.w / 2.0,
            Axis::Rows => divider.rect.y + divider.rect.h / 2.0,
        };
        let room = match divider.axis {
            Axis::Columns => divider.parent.w,
            Axis::Rows => divider.parent.h,
        };
        let gap = pane_gap();
        let step = layout::RESIZE_SHARE * (room - gap).max(1.0);
        let moved = middle + if to_second { step } else { -step };
        let ratio = layout::ratio_for(divider.parent, divider.axis, gap, moved);
        let path = divider.path.clone();
        let root = &mut self.tabs[self.active].root;
        if root.ratio_at(&path).is_none_or(|before| (before - ratio).abs() < 1e-4) {
            return;
        }
        root.set_ratio(&path, ratio);
        self.touch(cx);
        cx.notify();
    }

    /// `⌥⇧⌘` and an arrow: the pane that has the keyboard goes against the pane that lies that way, on the side it came from (so it passes
    /// it: an arrow to the right puts it to the right of its right neighbour). It keeps the keyboard.
    pub(super) fn move_by_key(&mut self, toward: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let moved = tab.focused;
        let Some(target) = layout::neighbour(&self.layout, moved, toward) else { return };
        let side: Side = toward;
        self.move_pane_to(moved, Some(self.active), Place::Beside(target, side), false, window, cx);
    }
}
